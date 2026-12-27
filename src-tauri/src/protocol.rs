use percent_encoding::percent_decode_str;
use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use tauri::http::{Method, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext};

use crate::app_state::AppState;

const LOCAL_ORIGIN: &str = "https://dict.localhost";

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

pub(crate) fn handle_dict_protocol<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    dispatch_protocol(&ctx, &request)
}
