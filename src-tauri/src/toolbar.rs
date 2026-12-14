use saw_core::{Project, Session, ToolbarItem};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::menus;
use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};
use crate::{AppState, ProjectView, lock, with_the_switch_of};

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

pub(crate) fn hiding(mut project: Project, hidden: &[ToolbarItem]) -> Project {
    project.set_toolbar_hidden(hidden.to_vec());
    project
}

pub(crate) fn with_the_toolbar_of(last: &Session, project: Project) -> Project {
    hiding(project, last.project().toolbar_hidden())
}

fn kept_on_disk(app: &AppHandle) -> Vec<ToolbarItem> {
    settings_file(app).map_or_else(Vec::new, |file| settings_in(&file).toolbar_hidden)
}

pub(crate) fn start_as_kept(app: &AppHandle, launch: Project) {
    let state = app.state::<AppState>();
    match lock(&state.session, "session") {
        Ok(mut session) => *session = with_the_switch_of(&session, Session::new(hiding(launch, &kept_on_disk(app)))),
        Err(error) => eprintln!("warning: the toolbar last used could not be shown: {error}"),
    }
}

pub(crate) fn toolbar_hidden_set(state: &AppState, hidden: Vec<ToolbarItem>) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.set_toolbar_hidden(hidden);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn set_toolbar_hidden(app: AppHandle, state: tauri::State<'_, AppState>, hidden: Vec<ToolbarItem>) -> Result<ProjectView, String> {
    let view = toolbar_hidden_set(&state, hidden.clone())?;
    keep_as_last_used(&app, hidden);
    Ok(view)
}

pub(crate) fn keep_as_last_used(app: &AppHandle, hidden: Vec<ToolbarItem>) {
    if let Err(error) = keep_setting(app, SettingChange::ToolbarHidden(hidden)) {
        eprintln!("warning: a new project will not start with this toolbar: {error}");
    }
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
