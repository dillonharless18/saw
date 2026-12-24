use saw_core::ToolbarItem;
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Emitter, Wry};

use crate::layouts::kept_as_last_used;
use crate::menus::{self, VIEW_MENU_TITLE};
use crate::{AppState, ProjectView, session_taken_now};

pub(crate) const MENU_ID: &str = "customizeToolbar";
const MENU_TEXT: &str = "Customize Toolbar\u{2026}";
const OPEN_CUSTOMIZE_TOOLBAR: &str = "open-customize-toolbar";

pub(crate) fn add_customize_toolbar_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let toolbar = MenuItem::with_id(app, MENU_ID, MENU_TEXT, true, None::<&str>)?;
    let strip = crate::strip::customize_strip_item(app)?;
    menus::append_group_to_view_menu(app, menu, &[&toolbar, &strip])
}

pub(crate) fn customize_toolbar_chosen(app: &AppHandle) {
    if let Err(error) = app.emit(OPEN_CUSTOMIZE_TOOLBAR, ()) {
        eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {MENU_TEXT} did not reach the window: {error}");
    }
}

pub(crate) fn toolbar_hidden_set(state: &AppState, hidden: Vec<ToolbarItem>) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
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
