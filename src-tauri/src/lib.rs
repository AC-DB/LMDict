pub mod ld6_pack;

use std::fs;
#[cfg(target_os = "android")]
use std::fs::File;
#[cfg(target_os = "android")]
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ld6_pack::{PackReader, SearchResult};
use percent_encoding::percent_decode_str;
use serde::Serialize;
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Method, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, Runtime, State, UriSchemeContext};

const BASE_PACK_FILE: &str = "longman6-base.ldpack";
const AUDIO_WORD_FILE: &str = "longman6-audio-word.ldpack";
const AUDIO_EXAMPLE_FILE: &str = "longman6-audio-example.ldpack";
const LOCAL_ORIGIN: &str = "https://dict.localhost";

#[cfg(target_os = "android")]
const EXPECTED_BASE_PACK_SIZE: u64 = 199_786_174;

const AUDIO_CLICK_SCRIPT: &str = r#"<script>
document.addEventListener('click', function (event) {
  var link = event.target && event.target.closest ? event.target.closest('a[href*="/audio/"]') : null;
  if (!link) return;
  event.preventDefault();
  var audio = new Audio(link.href);
  audio.play().catch(function () {
    if (window.parent) {
      window.parent.postMessage({ type: 'dict-audio-error', url: link.href }, '*');
    }
  });
});
</script>"#;

struct AppState {
    base: Arc<PackReader>,
    packs_dir: PathBuf,
    audio_word: Mutex<Option<Arc<PackReader>>>,
    audio_example: Mutex<Option<Arc<PackReader>>>,
}

impl AppState {
    fn open(base_path: &Path, packs_dir: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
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
            audio_word: Mutex::new(audio_word),
            audio_example: Mutex::new(audio_example),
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

#[derive(Serialize)]
struct LookupResponse {
    exact: Vec<SearchResult>,
    prefix: Vec<SearchResult>,
}

#[derive(Serialize)]
struct PackStatus {
    dictionary_id: String,
    entry_count: u32,
    word_count: u32,
    resource_count: u32,
    html_block_count: u32,
    audio_word_installed: bool,
    audio_example_installed: bool,
    packs_dir: String,
}

#[tauri::command]
fn ld6_lookup(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<LookupResponse, String> {
    let limit = limit.unwrap_or(30).clamp(1, 100);
    let exact = state
        .base
        .lookup_exact(query.trim())
        .map_err(|error| error.to_string())?;
    let prefix = state
        .base
        .lookup_prefix(query.trim(), limit)
        .map_err(|error| error.to_string())?;
    Ok(LookupResponse { exact, prefix })
}

#[tauri::command]
fn ld6_pack_status(state: State<'_, AppState>) -> Result<PackStatus, String> {
    let manifest = &state.base.manifest;
    let audio_word_installed = state
        .audio_word
        .lock()
        .map_err(|_| "audio_word lock poisoned".to_string())?
        .is_some();
    let audio_example_installed = state
        .audio_example
        .lock()
        .map_err(|_| "audio_example lock poisoned".to_string())?
        .is_some();
    Ok(PackStatus {
        dictionary_id: manifest.dictionary_id.clone(),
        entry_count: manifest.entry_count.unwrap_or(0),
        word_count: manifest.word_count.unwrap_or(0),
        resource_count: manifest.resource_count.unwrap_or(0),
        html_block_count: manifest.html_block_count.unwrap_or(0),
        audio_word_installed,
        audio_example_installed,
        packs_dir: state.packs_dir.to_string_lossy().into_owned(),
    })
}

fn prepare_base_pack<R: Runtime>(
    app: &AppHandle<R>,
    _packs_dir: &Path,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_fs::{FsExt, OpenOptions};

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
        io::copy(&mut source, &mut destination)?;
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

fn text_response(status: StatusCode, message: impl Into<String>) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .header("X-Content-Type-Options", "nosniff")
        .body(message.into().into_bytes())
        .expect("static text response must be valid")
}

fn bytes_response(
    status: StatusCode,
    content_type: &str,
    body: Vec<u8>,
    cache: bool,
) -> Response<Vec<u8>> {
    let mut builder = Response::builder()
        .status(status)
        .header(CONTENT_TYPE, content_type)
        .header("X-Content-Type-Options", "nosniff");
    if cache {
        builder = builder.header(CACHE_CONTROL, "public, max-age=86400");
    }
    builder
        .body(body)
        .expect("static bytes response must be valid")
}

fn query_value(query: &str, target: &str) -> Option<String> {
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let decoded_key = percent_decode_str(key).decode_utf8_lossy();
        if decoded_key == target {
            return Some(percent_decode_str(value).decode_utf8_lossy().into_owned());
        }
    }
    None
}

fn inject_audio_handler(mut html: String) -> String {
    if let Some(position) = html.rfind("</body>") {
        html.insert_str(position, AUDIO_CLICK_SCRIPT);
    } else {
        html.push_str(AUDIO_CLICK_SCRIPT);
    }
    html
}

fn find_resource(
    state: &AppState,
    path: &str,
    audio_only: bool,
) -> Result<Option<(String, Vec<u8>)>, String> {
    if !audio_only
        && let Some(data) = state
            .base
            .get_resource(path)
            .map_err(|error| error.to_string())?
    {
        let mime = data.mime;
        return Ok(Some((mime, data.bytes.to_vec())));
    }

    for pack_lock in [&state.audio_word, &state.audio_example] {
        let guard = pack_lock
            .lock()
            .map_err(|_| "audio pack lock poisoned".to_string())?;
        if let Some(pack) = guard.as_ref()
            && let Some(data) = pack.get_resource(path).map_err(|error| error.to_string())?
        {
            let mime = data.mime;
            return Ok(Some((mime, data.bytes.to_vec())));
        }
    }
    Ok(None)
}

fn entry_response(state: &AppState, entry_id: u32) -> Response<Vec<u8>> {
    match state.base.get_entry_html(entry_id) {
        Ok(html) => bytes_response(
            StatusCode::OK,
            "text/html; charset=utf-8",
            inject_audio_handler(html).into_bytes(),
            false,
        ),
        Err(error) => text_response(StatusCode::NOT_FOUND, format!("entry not found: {error}")),
    }
}

fn dispatch_protocol<R: Runtime>(
    ctx: &UriSchemeContext<'_, R>,
    request: &Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return text_response(StatusCode::METHOD_NOT_ALLOWED, "method not allowed");
    }
    let state = ctx.app_handle().state::<AppState>();
    let uri = request.uri();
    let path = uri.path();
    let query = uri.query().unwrap_or("");

    let mut response = if let Some(encoded) = path.strip_prefix("/resource/") {
        let resource_path = percent_decode_str(encoded).decode_utf8_lossy();
        match find_resource(&state, &resource_path, false) {
            Ok(Some((mime, bytes))) => bytes_response(StatusCode::OK, &mime, bytes, true),
            Ok(None) => text_response(StatusCode::NOT_FOUND, "resource not found"),
            Err(error) => text_response(StatusCode::INTERNAL_SERVER_ERROR, error),
        }
    } else if let Some(encoded) = path.strip_prefix("/audio/") {
        let resource_path = percent_decode_str(encoded).decode_utf8_lossy();
        match find_resource(&state, &resource_path, true) {
            Ok(Some((mime, bytes))) => bytes_response(StatusCode::OK, &mime, bytes, true),
            Ok(None) => text_response(
                StatusCode::NOT_FOUND,
                "audio pack not installed or resource missing",
            ),
            Err(error) => text_response(StatusCode::INTERNAL_SERVER_ERROR, error),
        }
    } else if let Some(entry_text) = path.strip_prefix("/entry/") {
        match entry_text.parse::<u32>() {
            Ok(entry_id) => entry_response(&state, entry_id),
            Err(_) => text_response(StatusCode::BAD_REQUEST, "invalid entry id"),
        }
    } else if path == "/entry" {
        match query_value(query, "word") {
            Some(word) => match state.base.lookup_exact(word.trim()) {
                Ok(exact) if !exact.is_empty() => entry_response(&state, exact[0].entry_id),
                Ok(_) => match state.base.lookup_prefix(word.trim(), 1) {
                    Ok(prefix) if !prefix.is_empty() => entry_response(&state, prefix[0].entry_id),
                    Ok(_) => text_response(StatusCode::NOT_FOUND, "entry not found"),
                    Err(error) => {
                        text_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
                    }
                },
                Err(error) => text_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
            },
            None => text_response(StatusCode::BAD_REQUEST, "missing word parameter"),
        }
    } else if path == "/" {
        text_response(
            StatusCode::OK,
            format!("LMDict local protocol · {LOCAL_ORIGIN}"),
        )
    } else {
        text_response(StatusCode::NOT_FOUND, "route not found")
    };

    if request.method() == Method::HEAD {
        response.body_mut().clear();
    }
    response
}

fn handle_dict_protocol<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    dispatch_protocol(&ctx, &request)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .register_uri_scheme_protocol("dict", handle_dict_protocol)
        .setup(|app| {
            let packs_dir = app.path().app_local_data_dir()?.join("packs");
            fs::create_dir_all(&packs_dir)?;
            let base_path = prepare_base_pack(app.handle(), &packs_dir)?;
            let state = AppState::open(&base_path, packs_dir)?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![ld6_lookup, ld6_pack_status])
        .run(tauri::generate_context!())
        .expect("error while running LMDict");
}
