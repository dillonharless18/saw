use std::path::Path;

use tauri::menu::{CheckMenuItem, Menu};
use tauri::{AppHandle, Manager, Wry};

use crate::menus::{self, EDIT_MENU_TITLE};
use crate::settings::{AppSettings, change_settings_in, settings_file, settings_in};
use crate::{AppState, lock};

pub(crate) const MENU_ID: &str = "undoClaudesMixChanges";
const MENU_TEXT: &str = "Undo Claude's Mix Changes";

fn undoable_in(file: &Path) -> bool {
    settings_in(file).undo_claudes_mix_changes
}

fn save_undoable_to(file: &Path, undoable: bool) -> std::io::Result<()> {
    change_settings_in(file, |settings| settings.undo_claudes_mix_changes = undoable)
}

fn undoable_on_disk(app: &AppHandle) -> bool {
    settings_file(app).map_or(AppSettings::default().undo_claudes_mix_changes, |file| undoable_in(&file))
}

fn save_for_the_next_launch(app: &AppHandle, undoable: bool) {
    let Some(file) = settings_file(app) else {
        return;
    };
    if let Err(error) = save_undoable_to(&file, undoable) {
        eprintln!("warning: whether Claude's mix changes are undo steps was not kept for the next launch: {error}");
    }
}

pub(crate) fn add_switch(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let item = CheckMenuItem::with_id(app, MENU_ID, MENU_TEXT, true, undoable_on_disk(app), None::<&str>)?;
    if let Some(edit) = menus::submenu_titled(menu, EDIT_MENU_TITLE)? {
        edit.append(&item)?;
    }
    Ok(())
}

fn set_on_the_session(app: &AppHandle, undoable: bool) {
    let state = app.state::<AppState>();
    match lock(&state.session, "session") {
        Ok(mut session) => session.set_mix_changes_undoable(undoable),
        Err(error) => eprintln!("warning: the Edit menu's {MENU_TEXT} did not reach the project: {error}"),
    }
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    set_on_the_session(app, undoable_on_disk(app));
}

pub(crate) fn switch_chosen(app: &AppHandle) {
    let undoable = menus::edit_check_item(app, MENU_ID)
        .and_then(|item| item.is_checked().ok())
        .unwrap_or_else(|| undoable_on_disk(app));
    save_for_the_next_launch(app, undoable);
    set_on_the_session(app, undoable);
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::settings::{settings_file_in, settings_from};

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
        change_settings_in(&file, |settings| settings.ask_before_discarding_a_proposal = false).unwrap();

        save_undoable_to(&file, true).unwrap();
        assert!(undoable_in(&file));
        assert!(!settings_in(&file).ask_before_discarding_a_proposal);

        save_undoable_to(&file, false).unwrap();
        assert!(!undoable_in(&file));
    }

    #[test]
    fn the_edit_menus_item_is_named_as_the_user_knows_it() {
        assert_eq!((MENU_ID, MENU_TEXT), ("undoClaudesMixChanges", "Undo Claude's Mix Changes"));
    }
}
