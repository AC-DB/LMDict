use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_fs::{FsExt, OpenOptions};

use crate::audio::{AudioInstallProgress, AudioInstallResult, AudioPackSpec};
use crate::ld6_pack::PackReader;

const MIN_FREE_SPACE_BYTES: u64 = 100 * 1024 * 1024;

pub(crate) fn install_audio_pack_blocking(
    app: AppHandle,
    spec: AudioPackSpec,
    packs_dir: PathBuf,
    dictionary_id: String,
    target_slot: Arc<Mutex<Option<Arc<PackReader>>>>,
    install_lock: Arc<Mutex<()>>,
) -> Result<AudioInstallResult, String> {
    let _guard = install_lock
        .try_lock()
        .map_err(|_| "已有音频包正在安装，请稍候".to_string())?;

    let selected = app
        .dialog()
        .file()
        .add_filter("LMDict audio pack", &["ldpack"])
        .blocking_pick_file();
    let Some(selected) = selected else {
        return Ok(AudioInstallResult {
            cancelled: true,
            installed: false,
            pack_type: spec.pack_type.to_string(),
            size: 0,
            sha256: String::new(),
        });
    };

    let available =
        fs2::available_space(&packs_dir).map_err(|error| format!("无法检查剩余空间：{error}"))?;
    let required = spec.expected_size + MIN_FREE_SPACE_BYTES;
    if available < required {
        return Err(format!(
            "存储空间不足，需要至少 {:.1} MB 可用空间",
            required as f64 / 1024.0 / 1024.0
        ));
    }

    let mut options = OpenOptions::new();
    options.read(true);
    let mut source = app
        .fs()
        .open(selected, options)
        .map_err(|error| format!("无法打开选择的文件：{error}"))?;

    let target = packs_dir.join(spec.filename);
    let temporary = packs_dir.join(format!("{}.part", spec.filename));
    if temporary.exists() {
        fs::remove_file(&temporary).map_err(|error| format!("无法清理旧临时文件：{error}"))?;
    }
    let mut destination =
        File::create(&temporary).map_err(|error| format!("无法创建临时文件：{error}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut copied = 0_u64;
    let mut next_progress = 0_u64;

    if let Err(error) = app.emit(
        "ld6-audio-progress",
        AudioInstallProgress {
            pack_type: spec.pack_type.to_string(),
            copied: 0,
            total: spec.expected_size,
            percent: 0,
        },
    ) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("无法发送安装进度：{error}"));
    }

    let copy_result = (|| -> Result<(u64, String), String> {
        loop {
            let read = source
                .read(&mut buffer)
                .map_err(|error| format!("读取音频包失败：{error}"))?;
            if read == 0 {
                break;
            }
            copied = copied
                .checked_add(read as u64)
                .ok_or_else(|| "音频包大小溢出".to_string())?;
            if copied > spec.expected_size {
                return Err("文件大小超过预期，不是正确的音频包".to_string());
            }
            destination
                .write_all(&buffer[..read])
                .map_err(|error| format!("写入临时文件失败：{error}"))?;
            hasher.update(&buffer[..read]);

            if copied >= next_progress {
                let percent = ((copied * 100) / spec.expected_size).min(100) as u8;
                app.emit(
                    "ld6-audio-progress",
                    AudioInstallProgress {
                        pack_type: spec.pack_type.to_string(),
                        copied,
                        total: spec.expected_size,
                        percent,
                    },
                )
                .map_err(|error| format!("无法发送安装进度：{error}"))?;
                next_progress = copied + 8 * 1024 * 1024;
            }
        }
        destination
            .flush()
            .map_err(|error| format!("刷新临时文件失败：{error}"))?;
        destination
            .sync_all()
            .map_err(|error| format!("同步临时文件失败：{error}"))?;
        Ok((copied, format!("{:x}", hasher.finalize())))
    })();

    let (size, actual_sha256) = match copy_result {
        Ok(result) => result,
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
    };
    drop(destination);
    drop(source);

    if size != spec.expected_size {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "文件大小不匹配：实际 {size}，期望 {}",
            spec.expected_size
        ));
    }
    if actual_sha256 != spec.expected_sha256 {
        let _ = fs::remove_file(&temporary);
        return Err("音频包 SHA-256 校验失败，文件损坏或版本不匹配".to_string());
    }

    {
        let reader = match PackReader::open(&temporary) {
            Ok(reader) => reader,
            Err(error) => {
                let _ = fs::remove_file(&temporary);
                return Err(format!("音频包格式校验失败：{error}"));
            }
        };
        if reader.manifest.pack_type != spec.pack_type
            || reader.manifest.dictionary_id != dictionary_id
            || reader.manifest.resource_count != Some(spec.expected_resources)
        {
            let _ = fs::remove_file(&temporary);
            return Err("音频包类型、词典版本或资源数量不匹配".to_string());
        }
    }

    {
        let mut slot = match target_slot.lock() {
            Ok(slot) => slot,
            Err(_) => {
                let _ = fs::remove_file(&temporary);
                return Err("音频包状态锁异常".to_string());
            }
        };
        *slot = None;
    }
    if target.exists()
        && let Err(error) = fs::remove_file(&target)
    {
        let _ = fs::remove_file(&temporary);
        return Err(format!("无法替换旧音频包：{error}"));
    }
    if let Err(error) = fs::rename(&temporary, &target) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("启用音频包失败：{error}"));
    }

    let active_reader = match PackReader::open(&target) {
        Ok(reader) => reader,
        Err(error) => {
            let _ = fs::remove_file(&target);
            return Err(format!("重新打开音频包失败：{error}"));
        }
    };
    {
        let mut slot = match target_slot.lock() {
            Ok(slot) => slot,
            Err(_) => {
                let _ = fs::remove_file(&target);
                return Err("音频包状态锁异常".to_string());
            }
        };
        *slot = Some(Arc::new(active_reader));
    }

    app.emit(
        "ld6-audio-progress",
        AudioInstallProgress {
            pack_type: spec.pack_type.to_string(),
            copied: spec.expected_size,
            total: spec.expected_size,
            percent: 100,
        },
    )
    .map_err(|error| format!("无法发送安装进度：{error}"))?;

    Ok(AudioInstallResult {
        cancelled: false,
        installed: true,
        pack_type: spec.pack_type.to_string(),
        size,
        sha256: actual_sha256,
    })
}
