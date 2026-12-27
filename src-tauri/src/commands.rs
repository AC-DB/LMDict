use serde::Serialize;
use tauri::State;

use crate::app_state::AppState;
use crate::ld6_pack::SearchResult;

#[derive(Serialize)]
pub(crate) struct LookupResponse {
    exact: Vec<SearchResult>,
    prefix: Vec<SearchResult>,
}

#[derive(Serialize)]
pub(crate) struct PackStatus {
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
pub(crate) fn ld6_lookup(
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
pub(crate) fn ld6_pack_status(state: State<'_, AppState>) -> Result<PackStatus, String> {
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
