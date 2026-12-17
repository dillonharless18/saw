use tauri::menu::{Menu, MenuItem, MenuItemKind};
use tauri::{AppHandle, Emitter, Wry};

use crate::menus::{app_submenu, APP_MENU_TITLE};

pub(crate) const MENU_ID: &str = "aboutSaw";
const MENU_TEXT: &str = "About SAW";
const OPEN_ABOUT: &str = "open-about";
const POSITION_OF_MACOS_ABOUT: usize = 0;

pub(crate) fn replace_macos_about_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let Some(app_menu) = app_submenu(menu)? else {
        return Ok(());
    };
    let Some(MenuItemKind::Predefined(_)) = app_menu.items()?.into_iter().nth(POSITION_OF_MACOS_ABOUT) else {
        return Ok(());
    };
    app_menu.remove_at(POSITION_OF_MACOS_ABOUT)?;
    app_menu.insert(&MenuItem::with_id(app, MENU_ID, MENU_TEXT, true, None::<&str>)?, POSITION_OF_MACOS_ABOUT)
}

pub(crate) fn about_chosen(app: &AppHandle) {
    if let Err(error) = app.emit(OPEN_ABOUT, ()) {
        eprintln!("warning: {APP_MENU_TITLE} \u{25b8} {MENU_TEXT} did not reach the window: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_about_items_id_text_and_place_are_those_of_the_macos_item_it_replaces() {
        assert_eq!((MENU_ID, MENU_TEXT, POSITION_OF_MACOS_ABOUT), ("aboutSaw", "About SAW", 0));
    }

    #[test]
    fn the_page_hears_about_chosen_under_the_name_it_listens_for() {
        assert_eq!(OPEN_ABOUT, "open-about");
    }
}
