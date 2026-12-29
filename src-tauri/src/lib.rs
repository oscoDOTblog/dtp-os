mod media_rename;

use std::path::{Path, PathBuf};

use chrono_tz::Tz;
use media_rename::{Applied, Batch, History, Plan, Rename, Undone};
use tauri::{Manager, State};

// `async` keeps these off the main thread, so the window stays responsive while
// large folders are read.
#[tauri::command(async)]
fn plan_media_renames(folder: &Path, time_zone: Option<&str>) -> Result<Plan, String> {
    let time_zone = time_zone
        .map(str::parse::<Tz>)
        .transpose()
        .map_err(|error| error.to_string())?;
    media_rename::plan(folder, time_zone).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn apply_media_renames(
    history: State<History>,
    folder: PathBuf,
    renames: Vec<Rename>,
) -> Result<Applied, String> {
    history
        .apply(folder, renames)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn list_media_renames(history: State<History>) -> Result<Vec<Batch>, String> {
    history.batches().map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn undo_media_renames(history: State<History>, id: u64) -> Result<Undone, String> {
    history.undo(id).map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let log = app.path().app_data_dir()?.join("rename-history.json");
            app.manage(History::new(log));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            plan_media_renames,
            apply_media_renames,
            list_media_renames,
            undo_media_renames
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
