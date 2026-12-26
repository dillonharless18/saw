use std::path::{Path, PathBuf};

use saw_core::export::{MIDI_ENDING, TrackExport, track_export, track_named};
use saw_core::{Project, TrackId};
use saw_disk::export::export_bytes;
use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::exporting::say_export_finished;
use crate::files::{known_folder, projects_folder};
use crate::plugin_scan::name_of;
use crate::{AppState, lock, session_taken_now};

const MIDI_FILTER: &str = "MIDI file";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackExported {
    words: String,
    file_name: String,
    in_finder: String,
}

fn file_name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

fn write_where_chosen(chosen: &Path, export: &TrackExport) -> Result<TrackExported, String> {
    let could_not = |why: String| format!("Could not export “{}”: {why}", export.track_name);
    let file_name = file_name_of(chosen);
    let folder = chosen.parent().ok_or_else(|| could_not("the save panel gave no folder".to_string()))?;
    let path = export_bytes(folder, &file_name, &export.bytes).map_err(|error| could_not(error.to_string()))?;
    Ok(TrackExported { words: export.exported_words(&file_name), file_name, in_finder: path.to_string_lossy().into_owned() })
}

fn export_now(state: &AppState, pick: impl FnOnce(&Project) -> Result<TrackId, String>) -> Result<TrackExport, String> {
    let found = lock(&state.scan, "plugin scan")?.found().to_vec();
    let session = session_taken_now(&state.session)?;
    let project = session.project();
    track_export(project, pick(project)?, |id| name_of(&found, id).to_string())
}

pub(crate) struct OneFilePanel<'a> {
    pub(crate) title: String,
    pub(crate) file_name: &'a str,
    pub(crate) filter: &'a str,
    pub(crate) ending: &'a str,
    pub(crate) start_in: Option<PathBuf>,
}

pub(crate) fn ask_for_one_file(app: &AppHandle, window: &tauri::WebviewWindow, asked: OneFilePanel) -> Option<PathBuf> {
    let OneFilePanel { title, file_name, filter, ending, start_in } = asked;
    let mut panel = app.dialog().file().set_parent(window).set_title(title).set_file_name(file_name).add_filter(filter, &[ending]);
    if let Some(start_in) = start_in.filter(|folder| folder.is_dir()) {
        panel = panel.set_directory(start_in);
    }
    panel.blocking_save_file().and_then(|chosen| chosen.into_path().ok())
}

fn ask_where(app: &AppHandle, window: &tauri::WebviewWindow, export: &TrackExport, start_in: Option<PathBuf>) -> Option<PathBuf> {
    ask_for_one_file(app, window, OneFilePanel { title: export.panel_title(), file_name: &export.file_name, filter: MIDI_FILTER, ending: MIDI_ENDING, start_in })
}

fn export_asking(app: &AppHandle, window: &tauri::WebviewWindow, state: &AppState, pick: impl FnOnce(&Project) -> Result<TrackId, String>) -> Result<Option<TrackExported>, String> {
    let export = export_now(state, pick)?;
    let start_in = known_folder(state)?.or_else(|| projects_folder(app));
    let Some(chosen) = ask_where(app, window, &export, start_in) else {
        return Ok(None);
    };
    write_where_chosen(&chosen, &export).map(Some)
}

#[tauri::command(async)]
pub(crate) fn export_track(app: AppHandle, window: tauri::WebviewWindow, state: tauri::State<'_, AppState>, track_id: u32) -> Result<Option<TrackExported>, String> {
    let exported = export_asking(&app, &window, &state, |_| Ok(TrackId(track_id)))?;
    if let Some(exported) = &exported {
        say_export_finished(&app, exported.words.clone(), Path::new(&exported.in_finder));
    }
    Ok(exported)
}

#[tauri::command(async)]
pub(crate) fn export_track_named(app: AppHandle, window: tauri::WebviewWindow, state: tauri::State<'_, AppState>, name: String) -> Result<Option<TrackExported>, String> {
    export_asking(&app, &window, &state, |project| track_named(project, &name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::{Clip, Lyric, Note, TimeSignature, track_midi_file};
    use std::fs;

    fn scratch(test: &str) -> PathBuf {
        let folder = saw_test_folders::scratch(&format!("track-export-{test}"));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn vocal_guide() -> (Project, TrackId) {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let vocal = project.add_track("Vocal Guide");
        let clip = project.add_clip(Clip::midi(960 * 4, vec![Note::new(60, 0, 960, 100).sung(Lyric::new("la").unwrap())]));
        project.place_clip(vocal, clip, 0);
        (project, vocal)
    }

    #[test]
    fn the_track_is_written_where_the_user_chose_under_the_name_they_gave_and_the_words_name_that_file() {
        let folder = scratch("chosen");
        let (project, vocal) = vocal_guide();
        let export = track_export(&project, vocal, str::to_string).unwrap();

        let exported = write_where_chosen(&folder.join("Take 2.mid"), &export).unwrap();

        assert_eq!(fs::read(folder.join("Take 2.mid")).unwrap(), track_midi_file(&project, vocal).unwrap());
        assert_eq!(exported.file_name, "Take 2.mid");
        assert_eq!(exported.in_finder, folder.join("Take 2.mid").to_string_lossy());
        assert_eq!(exported.words, "Exported “Take 2.mid”: the track's notes and words, at the song's tempo and time signature.");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }

    #[test]
    fn a_folder_that_cannot_be_written_says_which_track_was_not_exported() {
        let folder = scratch("unwritable");
        fs::write(folder.join("a file"), b"not a folder").unwrap();
        let (project, vocal) = vocal_guide();
        let export = track_export(&project, vocal, str::to_string).unwrap();

        let failed = write_where_chosen(&folder.join("a file").join("Vocal Guide.mid"), &export);

        assert!(failed.as_ref().is_err_and(|words| words.starts_with("Could not export “Vocal Guide”: ")), "{failed:?}");
    }
}
