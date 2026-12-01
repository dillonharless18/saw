use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, Menu, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Wry};

use crate::{files, menus};

const SETTINGS_FILE: &str = "settings.json";
const ASKING_BY_DEFAULT: bool = true;

pub(crate) const MENU_ID: &str = "askBeforeDiscardingAProposal";
const MENU_TEXT: &str = "Ask Before Discarding a Proposal";
const EDIT_MENU_TITLE: &str = "Edit";
const EDIT_MENU_POSITION_AFTER_FILE: usize = 2;
const ASKING_CHANGED: &str = "asking-before-discarding";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppSettings {
    #[serde(default = "asking_by_default")]
    ask_before_discarding_a_proposal: bool,
}

const fn asking_by_default() -> bool {
    ASKING_BY_DEFAULT
}

fn settings_file_in(config: &Path) -> PathBuf {
    config.join(SETTINGS_FILE)
}

fn settings_file(app: &AppHandle) -> Option<PathBuf> {
    files::config_folder(app).map(|config| settings_file_in(&config))
}

fn asking_from(text: &str) -> bool {
    serde_json::from_str::<AppSettings>(text).map_or(ASKING_BY_DEFAULT, |settings| settings.ask_before_discarding_a_proposal)
}

fn asking_in(file: &Path) -> bool {
    fs::read_to_string(file).map_or(ASKING_BY_DEFAULT, |text| asking_from(&text))
}

fn save_asking_to(file: &Path, asking: bool) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let settings = AppSettings { ask_before_discarding_a_proposal: asking };
    fs::write(file, serde_json::to_string(&settings)?)
}

fn asking_on_disk(app: &AppHandle) -> bool {
    settings_file(app).map_or(ASKING_BY_DEFAULT, |file| asking_in(&file))
}

fn save_asking_for_the_next_launch(app: &AppHandle, asking: bool) {
    let Some(file) = settings_file(app) else {
        return;
    };
    if let Err(error) = save_asking_to(&file, asking) {
        eprintln!("warning: whether to ask before discarding a proposal was not kept for the next launch: {error}");
    }
}

pub(crate) fn add_asking_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let item = CheckMenuItem::with_id(app, MENU_ID, MENU_TEXT, true, asking_on_disk(app), None::<&str>)?;
    match menus::submenu_titled(menu, EDIT_MENU_TITLE)? {
        Some(edit) => edit.append_items(&[&PredefinedMenuItem::separator(app)?, &item]),
        None => menus::insert_own_submenu(app, menu, EDIT_MENU_TITLE, EDIT_MENU_POSITION_AFTER_FILE, &[&item]),
    }
}

fn asking_item(app: &AppHandle) -> Option<CheckMenuItem<Wry>> {
    let edit = menus::submenu_titled(&app.menu()?, EDIT_MENU_TITLE).ok()??;
    edit.get(MENU_ID)?.as_check_menuitem().cloned()
}

fn asking_now(app: &AppHandle) -> bool {
    asking_item(app)
        .and_then(|item| item.is_checked().ok())
        .unwrap_or_else(|| asking_on_disk(app))
}

pub(crate) fn asking_item_chosen(app: &AppHandle) {
    let asking = asking_now(app);
    save_asking_for_the_next_launch(app, asking);
    if let Err(error) = app.emit(ASKING_CHANGED, asking) {
        eprintln!("warning: the Edit menu's {MENU_TEXT} did not reach the window: {error}");
    }
}

#[tauri::command]
pub(crate) fn asking_before_discarding(app: AppHandle) -> bool {
    asking_now(&app)
}

#[tauri::command]
pub(crate) fn set_asking_before_discarding(app: AppHandle, asking: bool) -> Result<(), String> {
    save_asking_for_the_next_launch(&app, asking);
    match asking_item(&app) {
        Some(item) => item.set_checked(asking).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-asking-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn the_settings_file_is_settings_json_in_the_app_config_folder() {
        assert_eq!(settings_file_in(Path::new("/config")), PathBuf::from("/config/settings.json"));
    }

    #[test]
    fn asking_reads_as_written_and_as_on_from_anything_else() {
        assert!(!asking_from(r#"{"askBeforeDiscardingAProposal": false}"#));
        assert!(asking_from(r#"{"askBeforeDiscardingAProposal": true}"#));
        assert!(asking_from("{}"), "a file without the setting");
        assert!(asking_from(r#"{"askBeforeDiscardingAProposal": "no"}"#), "a setting of the wrong kind");
        assert!(asking_from("not json"));
        assert!(asking_from(""));
    }

    #[test]
    fn asking_is_on_when_there_is_no_settings_file() {
        assert!(asking_in(&settings_file_in(&scratch("missing"))));
    }

    #[test]
    fn asking_is_on_when_the_settings_file_cannot_be_read() {
        let config = scratch("unreadable");
        let file = settings_file_in(&config);
        fs::create_dir_all(&file).unwrap();
        assert!(asking_in(&file), "a folder where the file should be");

        let config = scratch("not-text");
        let file = settings_file_in(&config);
        fs::create_dir_all(&config).unwrap();
        fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert!(asking_in(&file), "bytes that are not text");
    }

    #[test]
    fn asking_reads_back_what_was_written_making_the_folder_if_need_be() {
        let file = settings_file_in(&scratch("written").join("not yet made"));

        save_asking_to(&file, false).unwrap();
        assert!(!asking_in(&file));
        assert_eq!(fs::read_to_string(&file).unwrap(), r#"{"askBeforeDiscardingAProposal":false}"#);

        save_asking_to(&file, true).unwrap();
        assert!(asking_in(&file));
    }

    #[test]
    fn the_edit_menus_item_and_its_event_are_named_as_the_user_and_the_page_know_them() {
        assert_eq!((MENU_ID, MENU_TEXT), ("askBeforeDiscardingAProposal", "Ask Before Discarding a Proposal"));
        assert_eq!((EDIT_MENU_TITLE, EDIT_MENU_POSITION_AFTER_FILE), ("Edit", 2));
        assert_eq!(ASKING_CHANGED, "asking-before-discarding");
    }
}
