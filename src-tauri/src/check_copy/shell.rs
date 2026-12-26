use std::path::{Path, PathBuf};
use std::sync::Arc;

use saw_engine::EngineHandle;
use saw_engine::output::OutputInfo;
use tauri::{ActivationPolicy, App, AppHandle, Manager};

use super::{CheckFolder, NO_FOLDER, check_folder_given, picture_file};
use crate::plugin_scan::Find;
use crate::window_picture::window_png;

const EXIT_WITH_NO_FOLDER: i32 = 2;
const SILENT_RATE: u32 = 48_000;

pub(crate) fn folder_or_refuse() -> CheckFolder {
    let args: Vec<String> = std::env::args().collect();
    match check_folder_given(&args, Path::is_dir) {
        Ok(folder) => folder,
        Err(refusal) => {
            eprintln!("{refusal}");
            std::process::exit(EXIT_WITH_NO_FOLDER);
        }
    }
}

pub(crate) fn silent_output() -> Result<(EngineHandle, OutputInfo), String> {
    saw_engine::start_silent_clock(SILENT_RATE)
}

pub(crate) fn apples_own_plugins() -> Find {
    Arc::new(saw_plugin_host::audio_unit::apples_own)
}

pub(crate) fn songs_folder(app: &AppHandle) -> Option<PathBuf> {
    app.try_state::<CheckFolder>().map(|folder| folder.songs())
}

pub(crate) fn kept_back(app: &mut App) {
    app.set_activation_policy(ActivationPolicy::Accessory);
}

#[tauri::command]
pub(crate) async fn check_keep_picture(app: AppHandle, name: String) -> Result<(), String> {
    let folder = app.try_state::<CheckFolder>().ok_or(NO_FOLDER)?.inner().clone();
    let file = picture_file(&folder, &name)?;
    let png = window_png(&app).await?;
    std::fs::create_dir_all(folder.pictures()).map_err(|e| format!("the pictures folder could not be made: {e}"))?;
    std::fs::write(&file, png).map_err(|e| format!("{} could not be written: {e}", file.display()))
}

#[tauri::command]
pub(crate) fn check_done(app: AppHandle) {
    app.exit(0);
}
