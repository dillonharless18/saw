use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Emitter, Wry};

use crate::menus::{self, VIEW_MENU_TITLE};

pub(crate) const WINDOW_NAME: &str = "Teach Your Sounds";
pub(crate) const MENU_ID: &str = "teachSounds";
const MENU_TEXT: &str = "Teach Your Sounds\u{2026}";
const OPEN_TEACH_SOUNDS: &str = "open-teach-sounds";

pub(crate) fn add_teach_sounds_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let item = MenuItem::with_id(app, MENU_ID, MENU_TEXT, true, None::<&str>)?;
    menus::append_to_view_menu(app, menu, &item)
}

pub(crate) fn teach_sounds_chosen(app: &AppHandle) {
    if let Err(error) = app.emit(OPEN_TEACH_SOUNDS, ()) {
        eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {MENU_TEXT} did not reach the window: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_is_view_teach_your_sounds_and_the_page_hears_it_under_the_name_it_listens_for() {
        assert_eq!((VIEW_MENU_TITLE, MENU_TEXT, MENU_ID), ("View", "Teach Your Sounds\u{2026}", "teachSounds"));
        assert_eq!(OPEN_TEACH_SOUNDS, "open-teach-sounds");
    }

    #[test]
    fn the_item_is_named_after_the_window_it_opens() {
        assert_eq!(MENU_TEXT, format!("{WINDOW_NAME}\u{2026}"));
    }
}
