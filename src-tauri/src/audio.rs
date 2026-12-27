use std::fs;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::app_state::{AUDIO_EXAMPLE_FILE, AUDIO_WORD_FILE, AppState};
use crate::audio_install::install_audio_pack_blocking;

#[derive(Clone, Copy)]
pub(crate) struct AudioPackSpec {
    pub(crate) pack_type: &'static str,
    pub(crate) filename: &'static str,
    pub(crate) expected_size: u64,
    pub(crate) expected_sha256: &'static str,
    pub(crate) expected_resources: u32,
}

const AUDIO_WORD_SPEC: AudioPackSpec = AudioPackSpec {
    pack_type: "audio_word",
    filename: AUDIO_WORD_FILE,
    expected_size: 376_904_102,
    expected_sha256: "006b546aed97fba1865bdd32b9e77f3802248d48b035619702bbb790872992d3",
    expected_resources: 94_837,
};

const AUDIO_EXAMPLE_SPEC: AudioPackSpec = AudioPackSpec {
    pack_type: "audio_example",
    filename: AUDIO_EXAMPLE_FILE,
    expected_size: 975_416_877,
    expected_sha256: "2c62de3219007e43b943a527cc7ca2a1e176c6276e97071853c94aa1bd8732da",
    expected_resources: 86_554,
};

fn audio_pack_spec(pack_type: &str) -> Option<AudioPackSpec> {
    match pack_type {
        "audio_word" => Some(AUDIO_WORD_SPEC),
        "audio_example" => Some(AUDIO_EXAMPLE_SPEC),
        _ => None,
    }
}

#[derive(Serialize)]
pub(crate) struct AudioInstallResult {
    pub(crate) cancelled: bool,
    pub(crate) installed: bool,
    pub(crate) pack_type: String,
    pub(crate) size: u64,
    pub(crate) sha256: String,
}

#[derive(Clone, Serialize)]
pub(crate) struct AudioInstallProgress {
    pub(crate) pack_type: String,
    pub(crate) copied: u64,
    pub(crate) total: u64,
    pub(crate) percent: u8,
}

#[derive(Serialize)]
pub(crate) struct AudioRemoveResult {
    removed: bool,
    pack_type: String,
}

#[tauri::command]
pub(crate) async fn ld6_install_audio_pack(
    app: AppHandle,
    pack_type: String,
) -> Result<AudioInstallResult, String> {
    let spec = audio_pack_spec(&pack_type).ok_or_else(|| "未知的音频包类型".to_string())?;
    let (packs_dir, dictionary_id, audio_word, audio_example, install_lock) = {
        let state = app.state::<AppState>();
        (
            state.packs_dir.clone(),
            state.base.manifest.dictionary_id.clone(),
            Arc::clone(&state.audio_word),
            Arc::clone(&state.audio_example),
            Arc::clone(&state.install_lock),
        )
    };
    let target_slot = match spec.pack_type {
        "audio_word" => audio_word,
        "audio_example" => audio_example,
        _ => return Err("未知的音频包类型".to_string()),
    };

    tauri::async_runtime::spawn_blocking(move || {
        install_audio_pack_blocking(
            app,
            spec,
            packs_dir,
            dictionary_id,
            target_slot,
            install_lock,
        )
    })
    .await
    .map_err(|error| format!("安装任务异常终止：{error}"))?
}

#[tauri::command]
pub(crate) fn ld6_remove_audio_pack(
    state: State<'_, AppState>,
    pack_type: String,
) -> Result<AudioRemoveResult, String> {
    let _install_guard = state
        .install_lock
        .try_lock()
        .map_err(|_| "已有音频包正在安装，请稍候".to_string())?;
    let spec = audio_pack_spec(&pack_type).ok_or_else(|| "未知的音频包类型".to_string())?;
    let slot = match spec.pack_type {
        "audio_word" => Arc::clone(&state.audio_word),
        "audio_example" => Arc::clone(&state.audio_example),
        _ => return Err("未知的音频包类型".to_string()),
    };
    let target = state.packs_dir.join(spec.filename);
    let mut guard = slot.lock().map_err(|_| "音频包状态锁异常".to_string())?;
    *guard = None;
    drop(guard);
    if target.exists() {
        fs::remove_file(&target).map_err(|error| format!("删除音频包失败：{error}"))?;
    }
    Ok(AudioRemoveResult {
        removed: true,
        pack_type: spec.pack_type.to_string(),
    })
}
