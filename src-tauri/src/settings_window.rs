use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Wry};

pub(crate) const MENU_ID: &str = "settings";
const MENU_TEXT: &str = "Settings\u{2026}";
const ACCELERATOR: &str = "CmdOrCtrl+,";
const OPEN_SETTINGS: &str = "open-settings";
const APP_MENU_TITLE: &str = "SAW";
const AI_APPS_PANE: &str = "AI Apps";
const POSITION_AFTER_ABOUT_AND_ITS_SEPARATOR: usize = 2;

pub(crate) fn where_ai_apps_are_let_in() -> String {
    format!("{APP_MENU_TITLE} \u{25b8} {MENU_TEXT} \u{25b8} {AI_APPS_PANE}")
}

pub(crate) fn add_settings_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() else {
        return Ok(());
    };
    let item = MenuItem::with_id(app, MENU_ID, MENU_TEXT, true, Some(ACCELERATOR))?;
    app_menu.insert_items(&[&item, &PredefinedMenuItem::separator(app)?], POSITION_AFTER_ABOUT_AND_ITS_SEPARATOR)
}

pub(crate) fn settings_chosen(app: &AppHandle) {
    if let Err(error) = app.emit(OPEN_SETTINGS, ()) {
        eprintln!("warning: {APP_MENU_TITLE} \u{25b8} {MENU_TEXT} did not reach the window: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_items_id_text_shortcut_and_place_after_about_are_as_named() {
        assert_eq!((MENU_ID, MENU_TEXT, ACCELERATOR, POSITION_AFTER_ABOUT_AND_ITS_SEPARATOR), ("settings", "Settings\u{2026}", "CmdOrCtrl+,", 2));
    }

    #[test]
    fn the_app_menu_is_titled_with_the_apps_name() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();

        assert_eq!(config["productName"], serde_json::json!(APP_MENU_TITLE));
    }

    #[test]
    fn the_page_hears_settings_chosen_under_the_name_it_listens_for() {
        assert_eq!(OPEN_SETTINGS, "open-settings");
    }

    #[test]
    fn outside_apps_are_told_where_the_switch_is() {
        assert_eq!(where_ai_apps_are_let_in(), "SAW \u{25b8} Settings\u{2026} \u{25b8} AI Apps");
        assert!(saw_channel::UNREACHABLE.contains(&format!("\"Let AI Apps Connect\" is off in {}.", where_ai_apps_are_let_in())));
    }
}
