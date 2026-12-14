use saw_core::ToolbarItem;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Wry};

use crate::layouts::kept_as_last_used;
use crate::{AppState, ProjectView, lock, menus};

pub(crate) const MENU_ID: &str = "customizeToolbar";
const MENU_TEXT: &str = "Customize Toolbar\u{2026}";
const VIEW_MENU_TITLE: &str = "View";
const VIEW_MENU_POSITION_AFTER_EDIT: usize = 3;
const OPEN_CUSTOMIZE_TOOLBAR: &str = "open-customize-toolbar";

pub(crate) fn add_customize_toolbar_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let item = MenuItem::with_id(app, MENU_ID, MENU_TEXT, true, None::<&str>)?;
    match menus::submenu_titled(menu, VIEW_MENU_TITLE)? {
        Some(view) => view.append_items(&[&PredefinedMenuItem::separator(app)?, &item]),
        None => menus::insert_own_submenu(app, menu, VIEW_MENU_TITLE, VIEW_MENU_POSITION_AFTER_EDIT, &[&item]),
    }
}

pub(crate) fn customize_toolbar_chosen(app: &AppHandle) {
    if let Err(error) = app.emit(OPEN_CUSTOMIZE_TOOLBAR, ()) {
        eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {MENU_TEXT} did not reach the window: {error}");
    }
}

pub(crate) fn toolbar_hidden_set(state: &AppState, hidden: Vec<ToolbarItem>) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_toolbar_hidden(hidden);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn set_toolbar_hidden(app: AppHandle, state: tauri::State<'_, AppState>, hidden: Vec<ToolbarItem>) -> Result<ProjectView, String> {
    kept_as_last_used(&app, &state, toolbar_hidden_set(&state, hidden))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_is_view_customize_toolbar_and_the_page_hears_it_under_the_name_it_listens_for() {
        assert_eq!((VIEW_MENU_TITLE, MENU_TEXT, MENU_ID), ("View", "Customize Toolbar\u{2026}", "customizeToolbar"));
        assert_eq!(OPEN_CUSTOMIZE_TOOLBAR, "open-customize-toolbar");
    }
}
