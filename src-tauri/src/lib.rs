mod media_rename;

use std::path::Path;

use media_rename::{Failure, Plan, Rename};

// `async` keeps these off the main thread, so the window stays responsive while
// large folders are read.
#[tauri::command(async)]
fn plan_media_renames(folder: &Path) -> Result<Plan, String> {
    media_rename::plan(folder).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn apply_media_renames(folder: &Path, renames: Vec<Rename>) -> Vec<Failure> {
    media_rename::apply(folder, renames)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            plan_media_renames,
            apply_media_renames
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
