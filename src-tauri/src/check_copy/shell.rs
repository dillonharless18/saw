use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use saw_engine::EngineHandle;
use saw_engine::output::OutputInfo;
use tauri::{ActivationPolicy, App, AppHandle, Manager};

use saw_core::export::SilentTracks;

use super::{CheckFolder, JSON_ENDING, Measured, NO_FOLDER, PictureSize, check_folder_given, export_folder, kept_file, key_read_from, measure, page_file, picture_file, plan_file, png_size, script_given, song_folder, songs_named};
use crate::AppState;
use crate::exporting::{put_stem, run_export, take_export};
use crate::files::{NamedProject, OpenedProject, opened_or_asking_first, save_in};
use crate::let_go::{LetGo, OrAskFirst};
use crate::plugin_scan::Find;
use crate::window_picture::window_png;

const EXIT_WITH_NO_FOLDER: i32 = 2;
const SILENT_RATE: u32 = 48_000;
const WAV_ENDING: &str = "wav";
const UNSAVED_WORK_LET_GO: bool = true;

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

pub(crate) fn app_data_folder(app: &AppHandle) -> Option<PathBuf> {
    app.try_state::<CheckFolder>().map(|folder| folder.app_data())
}

pub(crate) fn kept_back(app: &mut App) {
    app.set_activation_policy(ActivationPolicy::Accessory);
}

#[tauri::command]
pub(crate) async fn check_keep_picture(app: AppHandle, name: String) -> Result<PictureSize, String> {
    let folder = folder_given(&app)?;
    let file = picture_file(&folder, &name)?;
    let png = window_png(&app).await?;
    let size = png_size(&png).ok_or("the window's picture is not a PNG")?;
    std::fs::create_dir_all(folder.pictures()).map_err(|e| format!("the pictures folder could not be made: {e}"))?;
    std::fs::write(&file, png).map_err(|e| format!("{} could not be written: {e}", file.display()))?;
    Ok(size)
}

fn folder_given(app: &AppHandle) -> Result<CheckFolder, String> {
    Ok(app.try_state::<CheckFolder>().ok_or(NO_FOLDER)?.inner().clone())
}

fn made(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{} could not be made: {e}", folder.display()))
}

#[tauri::command]
pub(crate) fn check_script() -> String {
    script_given(&std::env::args().collect::<Vec<_>>())
}

#[tauri::command]
pub(crate) fn check_write_report(app: AppHandle, report: String) -> Result<(), String> {
    let file = folder_given(&app)?.report();
    std::fs::write(&file, report).map_err(|e| format!("{} could not be written: {e}", file.display()))
}

#[tauri::command(async)]
pub(crate) fn check_save(app: AppHandle, state: tauri::State<'_, AppState>, name: String) -> Result<NamedProject, String> {
    let folder = folder_given(&app)?;
    made(&folder.songs())?;
    save_in(&state, song_folder(&folder, &name)?)
}

#[tauri::command(async)]
pub(crate) fn check_open(app: AppHandle, state: tauri::State<'_, AppState>, let_go: tauri::State<'_, LetGo>, name: String) -> Result<Option<OrAskFirst<OpenedProject>>, String> {
    let song = song_folder(&folder_given(&app)?, &name)?;
    opened_or_asking_first(&app, &state, &let_go, UNSAVED_WORK_LET_GO, || Some(song))
}

#[tauri::command]
pub(crate) fn check_songs(app: AppHandle) -> Result<Vec<String>, String> {
    let songs = folder_given(&app)?.songs();
    if !songs.exists() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(&songs).map_err(|e| format!("{} could not be read: {e}", songs.display()))?;
    Ok(songs_named(entries.filter_map(Result::ok).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()))
}

fn measured_in(folder: &Path) -> Result<Vec<Measured>, String> {
    let mut wavs: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(|e| format!("{} could not be read: {e}", folder.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == WAV_ENDING))
        .collect();
    wavs.sort();
    wavs.iter().map(|wav| measured(wav)).collect()
}

fn measured(wav: &Path) -> Result<Measured, String> {
    let file = std::fs::File::open(wav).map_err(|e| format!("{} could not be opened: {e}", wav.display()))?;
    let decoded = saw_engine::wav_frames(std::io::BufReader::new(file)).map_err(|e| format!("{} could not be read: {e:?}", wav.display()))?;
    let name = wav.file_name().unwrap_or_default().to_string_lossy();
    Ok(measure(&name, &decoded.frames))
}

#[tauri::command(async)]
pub(crate) fn check_export(app: AppHandle, state: tauri::State<'_, AppState>, name: String, include_silent: bool) -> Result<Vec<Measured>, String> {
    let folder = export_folder(&folder_given(&app)?, &name)?;
    made(&folder)?;
    let silent = if include_silent { SilentTracks::Include } else { SilentTracks::LeaveOut };
    run_export(take_export(&state, &folder, &name, silent)?, put_stem, |_| {})?;
    measured_in(&folder)
}

#[tauri::command]
pub(crate) fn check_done(app: AppHandle) {
    app.exit(0);
}

#[derive(Default)]
pub(crate) struct KeyHeld(Mutex<Option<Option<String>>>);

#[tauri::command(async)]
pub(crate) fn check_key(app: AppHandle, held: tauri::State<'_, KeyHeld>) -> Result<Option<String>, String> {
    let mut held = held.0.lock().map_err(|_| "the key held for this run could not be reached")?;
    if let Some(key) = held.as_ref() {
        return Ok(key.clone());
    }
    let pipe = folder_given(&app)?.key_pipe();
    let key = if pipe.exists() { key_read_from(std::fs::File::open(&pipe).map_err(|e| format!("the key's pipe could not be opened: {e}"))?)? } else { None };
    *held = Some(key.clone());
    Ok(key)
}

#[tauri::command]
pub(crate) fn check_read(app: AppHandle, name: String) -> Result<Option<String>, String> {
    let file = plan_file(&folder_given(&app)?, &name)?;
    if !file.exists() {
        return Ok(None);
    }
    std::fs::read_to_string(&file).map(Some).map_err(|e| format!("{} could not be read: {e}", file.display()))
}

#[tauri::command]
pub(crate) fn check_keep(app: AppHandle, name: String, text: String) -> Result<(), String> {
    let folder = folder_given(&app)?;
    let file = kept_file(&folder, &name)?;
    made(&folder.kept())?;
    std::fs::write(&file, text).map_err(|e| format!("{} could not be written: {e}", file.display()))
}

#[tauri::command]
pub(crate) fn check_kept(app: AppHandle) -> Result<Vec<String>, String> {
    let kept = folder_given(&app)?.kept();
    if !kept.exists() {
        return Ok(Vec::new());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&kept)
        .map_err(|e| format!("{} could not be read: {e}", kept.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == JSON_ENDING))
        .collect();
    files.sort();
    files.iter().map(|file| std::fs::read_to_string(file).map_err(|e| format!("{} could not be read: {e}", file.display()))).collect()
}

#[tauri::command]
pub(crate) fn check_write_page(app: AppHandle, name: String, page: String) -> Result<(), String> {
    let file = page_file(&folder_given(&app)?, &name)?;
    std::fs::write(&file, page).map_err(|e| format!("{} could not be written: {e}", file.display()))
}
