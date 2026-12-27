#[cfg(target_os = "android")]
use std::fs;
#[cfg(target_os = "android")]
use std::fs::File;
#[cfg(target_os = "android")]
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager, Runtime};
#[cfg(target_os = "android")]
use tauri_plugin_fs::{FsExt, OpenOptions};

use crate::ld6_pack::PackReader;

pub(crate) const BASE_PACK_FILE: &str = "longman6-base.ldpack";
pub(crate) const AUDIO_WORD_FILE: &str = "longman6-audio-word.ldpack";
pub(crate) const AUDIO_EXAMPLE_FILE: &str = "longman6-audio-example.ldpack";
#[cfg(target_os = "android")]
const EXPECTED_BASE_PACK_SIZE: u64 = 199_786_174;
#[cfg(target_os = "android")]
const COPY_BUFFER_SIZE: usize = 1024 * 1024;

#[cfg(target_os = "android")]
fn copy_with_buffer(reader: &mut impl Read, writer: &mut impl Write) -> io::Result<u64> {
    let mut buffer = vec![0_u8; COPY_BUFFER_SIZE];
    let mut copied = 0_u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        writer.write_all(&buffer[..read])?;
        copied = copied
            .checked_add(read as u64)
            .ok_or_else(|| io::Error::other("copy size overflow"))?;
    }
    Ok(copied)
}

pub(crate) struct AppState {
    pub(crate) base: Arc<PackReader>,
    pub(crate) packs_dir: PathBuf,
    pub(crate) audio_word: Arc<Mutex<Option<Arc<PackReader>>>>,
    pub(crate) audio_example: Arc<Mutex<Option<Arc<PackReader>>>>,
    pub(crate) install_lock: Arc<Mutex<()>>,
}

impl AppState {
    pub(crate) fn open(
        base_path: &Path,
        packs_dir: PathBuf,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let base = Arc::new(PackReader::open(base_path)?);
        if base.manifest.pack_type != "base" {
            return Err("longman6-base.ldpack is not a base pack".into());
        }
        let audio_word = load_optional_audio_pack(&packs_dir, AUDIO_WORD_FILE, "audio_word");
        let audio_example =
            load_optional_audio_pack(&packs_dir, AUDIO_EXAMPLE_FILE, "audio_example");
        Ok(Self {
            base,
            packs_dir,
            audio_word: Arc::new(Mutex::new(audio_word)),
            audio_example: Arc::new(Mutex::new(audio_example)),
            install_lock: Arc::new(Mutex::new(())),
        })
    }
}

fn load_optional_audio_pack(
    packs_dir: &Path,
    filename: &str,
    expected_type: &str,
) -> Option<Arc<PackReader>> {
    let path = packs_dir.join(filename);
    if !path.is_file() {
        return None;
    }
    match PackReader::open(&path) {
        Ok(reader) if reader.manifest.pack_type == expected_type => Some(Arc::new(reader)),
        Ok(_) => {
            eprintln!("ignored {filename}: unexpected pack type");
            None
        }
        Err(error) => {
            eprintln!("ignored invalid audio pack {filename}: {error}");
            None
        }
    }
}

pub(crate) fn prepare_base_pack<R: Runtime>(
    app: &AppHandle<R>,
    _packs_dir: &Path,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(target_os = "android")]
    {
        let target = _packs_dir.join(BASE_PACK_FILE);
        if target
            .metadata()
            .map(|metadata| metadata.len() == EXPECTED_BASE_PACK_SIZE)
            .unwrap_or(false)
        {
            return Ok(target);
        }

        let resource = app
            .path()
            .resolve(BASE_PACK_FILE, tauri::path::BaseDirectory::Resource)?;
        let mut options = OpenOptions::new();
        options.read(true);
        let mut source = app.fs().open(resource, options)?;
        let temporary = _packs_dir.join(format!("{BASE_PACK_FILE}.part"));
        let mut destination = File::create(&temporary)?;
        let copied = copy_with_buffer(&mut source, &mut destination)?;
        if copied != EXPECTED_BASE_PACK_SIZE {
            drop(destination);
            drop(source);
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "base pack copy size mismatch: expected {EXPECTED_BASE_PACK_SIZE}, got {copied}"
            )
            .into());
        }
        destination.sync_all()?;
        drop(destination);
        drop(source);
        fs::rename(&temporary, &target)?;
        Ok(target)
    }

    #[cfg(not(target_os = "android"))]
    {
        if cfg!(debug_assertions) {
            let development_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("resources")
                .join(BASE_PACK_FILE);
            if development_path.is_file() {
                return Ok(development_path);
            }
        }

        let resource = app
            .path()
            .resolve(BASE_PACK_FILE, tauri::path::BaseDirectory::Resource)?;
        if resource.is_file() {
            return Ok(resource);
        }

        Err(format!("missing base pack resource: {}", resource.display()).into())
    }
}
