mod app_state;
mod audio;
mod audio_install;
mod commands;
pub mod ld6_pack;
mod protocol;

use std::fs;

use tauri::Manager;

use app_state::{AppState, prepare_base_pack};
use audio::{ld6_install_audio_pack, ld6_remove_audio_pack};
use commands::{ld6_lookup, ld6_pack_status};
use protocol::handle_dict_protocol;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("dict", handle_dict_protocol)
        .setup(|app| {
            let packs_dir = app.path().app_local_data_dir()?.join("packs");
            fs::create_dir_all(&packs_dir)?;
            let base_path = prepare_base_pack(app.handle(), &packs_dir)?;
            let state = AppState::open(&base_path, packs_dir)?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ld6_lookup,
            ld6_pack_status,
            ld6_install_audio_pack,
            ld6_remove_audio_pack
        ])
        .run(tauri::generate_context!())
        .expect("error while running LMDict");
}
