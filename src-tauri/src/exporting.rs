use std::path::{Path, PathBuf};

use saw_core::export::{export_midi, midi_file_name};
use saw_core::storage::{self, StorageError};
use saw_core::{Project, Session};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::files::{UNTITLED, known_folder, projects_folder};
use crate::{AppState, lock};

const EXPORT_FOLDER_SUFFIX: &str = " Export";
const PANEL_TITLE: &str = "Export to Logic";

#[derive(Debug, PartialEq)]
struct ExportPanel {
    project_name: String,
    folder_name: String,
    start_in: Option<PathBuf>,
}

fn export_panel(known: Option<&Path>, projects: Option<PathBuf>) -> ExportPanel {
    let project_name = known.map(storage::project_name).unwrap_or_else(|| UNTITLED.to_string());
    ExportPanel {
        folder_name: format!("{project_name}{EXPORT_FOLDER_SUFFIX}"),
        start_in: known.and_then(Path::parent).map(Path::to_path_buf).or(projects),
        project_name,
    }
}

fn project_to_export(session: &Session) -> Project {
    session.project().clone()
}

fn exported_words(folder: &Path, project_name: &str) -> String {
    format!(
        "Exported to “{}”: drag “{}” into Logic.",
        folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy(),
        midi_file_name(project_name)
    )
}

fn could_not_export_words(project_name: &str, error: &StorageError) -> String {
    format!("Could not export “{project_name}”: {error}")
}

fn export_into(state: &AppState, folder: &Path, project_name: &str) -> Result<String, String> {
    let project = project_to_export(&*lock(&state.session, "session")?);
    export_midi(folder, &project, project_name).map_err(|e| could_not_export_words(project_name, &e))?;
    Ok(exported_words(folder, project_name))
}

#[tauri::command(async)]
pub(crate) fn export_to_logic(app: AppHandle, window: tauri::WebviewWindow, state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    let panel = export_panel(known_folder(&state)?.as_deref(), projects_folder(&app));
    let Some(folder) = ask_where_to_export(&app, &window, &panel) else {
        return Ok(None);
    };
    export_into(&state, &folder, &panel.project_name).map(Some)
}

fn ask_where_to_export(app: &AppHandle, window: &tauri::WebviewWindow, panel: &ExportPanel) -> Option<PathBuf> {
    let mut dialog = app.dialog().file().set_parent(window).set_title(PANEL_TITLE).set_file_name(&panel.folder_name);
    if let Some(start_in) = panel.start_in.as_ref().filter(|folder| folder.is_dir()) {
        dialog = dialog.set_directory(start_in);
    }
    dialog.blocking_save_file().and_then(|chosen| chosen.into_path().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::{Command, Hearing, midi_file};

    use crate::testing::{app_state_on_an_engine, demo_session, rewrite_bar_1};

    const RATE: u32 = 44_100;

    fn scratch(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-exporting-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder.join("Song Export")
    }

    #[test]
    fn a_saved_project_is_exported_under_its_name_into_a_folder_beside_its_own() {
        assert_eq!(
            export_panel(Some(Path::new("/Music/SAW/Song.saw")), Some(PathBuf::from("/Music/SAW"))),
            ExportPanel { project_name: "Song".to_string(), folder_name: "Song Export".to_string(), start_in: Some(PathBuf::from("/Music/SAW")) }
        );
        assert_eq!(
            export_panel(Some(Path::new("/Desktop/Waltz.saw")), Some(PathBuf::from("/Music/SAW"))).start_in,
            Some(PathBuf::from("/Desktop"))
        );
    }

    #[test]
    fn a_project_never_saved_is_exported_as_untitled_from_the_projects_folder() {
        assert_eq!(
            export_panel(None, Some(PathBuf::from("/Music/SAW"))),
            ExportPanel { project_name: "Untitled".to_string(), folder_name: "Untitled Export".to_string(), start_in: Some(PathBuf::from("/Music/SAW")) }
        );
        assert_eq!(export_panel(None, None).start_in, None);
    }

    #[test]
    fn an_export_names_the_folder_and_the_file_to_drag_or_says_why_it_failed() {
        assert_eq!(exported_words(Path::new("/Music/SAW/Song Export"), "Song"), "Exported to “Song Export”: drag “Song.mid” into Logic.");
        assert_eq!(
            could_not_export_words("Song", &StorageError::NotWritten("the disk is full".to_string())),
            "Could not export “Song”: it could not be written: the disk is full"
        );
    }

    #[test]
    fn exporting_leaves_the_unsaved_state_the_undo_history_and_the_open_proposal_as_they_were() {
        let mut session = demo_session();
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let proposal = rewrite_bar_1(&mut session);
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let as_it_was = |state: &AppState| {
            let session = state.session.lock().unwrap();
            (session.has_unsaved_changes(), session.done_step_ids(), session.redo_step_id(), session.proposal().map(|open| open.id), session.project().clone())
        };
        let before = as_it_was(&state);
        let folder = scratch("untouched");

        let notice = export_into(&state, &folder, "Song").unwrap();

        assert_eq!(notice, "Exported to “Song Export”: drag “Song.mid” into Logic.");
        assert_eq!(as_it_was(&state), before);
        assert_eq!(before.3, Some(proposal));
        assert_eq!(std::fs::read(folder.join("Song.mid")).unwrap(), midi_file(&before.4, "Song"));
    }

    #[test]
    fn the_open_proposals_notes_are_not_in_the_exported_file_even_while_it_is_heard() {
        let mut session = demo_session();
        let proposal = rewrite_bar_1(&mut session);
        session.hear(Hearing::Proposal);
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let folder = scratch("no-proposal");

        export_into(&state, &folder, "Song").unwrap();
        state.session.lock().unwrap().accept(proposal).unwrap();

        let accepted = midi_file(state.session.lock().unwrap().project(), "Song");
        assert_ne!(std::fs::read(folder.join("Song.mid")).unwrap(), accepted);
    }

    #[test]
    fn an_export_that_fails_names_the_project_and_says_why() {
        let (state, _processor) = app_state_on_an_engine(demo_session(), RATE);
        let folder = scratch("refused");
        std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
        std::fs::write(&folder, b"a file").unwrap();

        assert_eq!(
            export_into(&state, &folder, "Song"),
            Err("Could not export “Song”: it could not be written: there is a file of that name, which is not a folder".to_string())
        );
    }
}
