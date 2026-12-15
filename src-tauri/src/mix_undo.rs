use std::path::Path;

use tauri::{AppHandle, Manager};

use crate::settings::{AppSettings, SettingChange, keep_setting, settings_file, settings_in};
use crate::{AppState, session_taken_now};

fn undoable_in(file: &Path) -> bool {
    settings_in(file).undo_claudes_mix_changes
}

fn undoable_on_disk(app: &AppHandle) -> bool {
    settings_file(app).map_or(AppSettings::default().undo_claudes_mix_changes, |file| undoable_in(&file))
}

fn set_on_the_session(app: &AppHandle, undoable: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut session = session_taken_now(&state.session)?;
    session.set_mix_changes_undoable(undoable);
    Ok(())
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    if let Err(error) = set_on_the_session(app, undoable_on_disk(app)) {
        eprintln!("warning: whether Claude's mix changes are undo steps did not reach the project: {error}");
    }
}

#[tauri::command]
pub(crate) fn undoing_claudes_mix_changes(app: AppHandle) -> bool {
    undoable_on_disk(&app)
}

#[tauri::command]
pub(crate) fn set_undoing_claudes_mix_changes(app: AppHandle, undoable: bool) -> Result<(), String> {
    keep_setting(&app, SettingChange::UndoClaudesMixChanges(undoable))?;
    set_on_the_session(&app, undoable)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::settings::{change_settings_in, settings_file_in, settings_from};

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-mix-undo-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_switch_starts_off_with_no_settings_file_and_with_one_from_before_it() {
        assert!(!undoable_in(&settings_file_in(&scratch("missing"))));
        assert!(!settings_from(r#"{"askBeforeDiscardingAProposal": true, "letAiAppsConnect": true}"#).undo_claudes_mix_changes);
        assert!(!settings_from("not json").undo_claudes_mix_changes);
    }

    #[test]
    fn the_switch_is_kept_between_launches_and_leaves_the_other_settings_alone() {
        let file = settings_file_in(&scratch("kept").join("not yet made"));
        change_settings_in(&file, SettingChange::AskBeforeDiscardingAProposal(false)).unwrap();

        change_settings_in(&file, SettingChange::UndoClaudesMixChanges(true)).unwrap();
        assert!(undoable_in(&file));
        assert!(!settings_in(&file).ask_before_discarding_a_proposal);

        change_settings_in(&file, SettingChange::UndoClaudesMixChanges(false)).unwrap();
        assert!(!undoable_in(&file));
    }
}
