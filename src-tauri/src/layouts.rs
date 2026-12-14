use saw_core::{Layout, LayoutRefused, Project, SavedLayout, Session, layout_named, layout_names, with_layout_saved_as, with_layout_updated, without_layout};
use serde::Serialize;
use tauri::menu::{IsMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::menus;
use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};
use crate::{AppState, ProjectView, lock, with_the_switch_of};

const VIEW_MENU_TITLE: &str = "View";
const VIEW_MENU_POSITION_AFTER_EDIT: usize = 3;
const SUBMENU_ID: &str = "layouts";
const SUBMENU_TEXT: &str = "Layouts";
const SAVE_AS_ID: &str = "layoutSaveAs";
const SAVE_AS_TEXT: &str = "Save Layout As\u{2026}";
const UPDATE_TEXT: &str = "Update Layout";
const DELETE_TEXT: &str = "Delete Layout";
const NONE_SAVED_TEXT: &str = "No Layouts Saved";
const APPLY_PREFIX: &str = "layoutApply:";
const UPDATE_PREFIX: &str = "layoutUpdate:";
const DELETE_PREFIX: &str = "layoutDelete:";
const LAYOUT_CHOSEN: &str = "layout-chosen";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LayoutChoice<'a> {
    Apply(&'a str),
    SaveAs,
    Update(&'a str),
    Delete(&'a str),
}

pub(crate) fn layout_chosen_by(id: &str) -> Option<LayoutChoice<'_>> {
    if id == SAVE_AS_ID {
        return Some(LayoutChoice::SaveAs);
    }
    id.strip_prefix(APPLY_PREFIX)
        .map(LayoutChoice::Apply)
        .or_else(|| id.strip_prefix(UPDATE_PREFIX).map(LayoutChoice::Update))
        .or_else(|| id.strip_prefix(DELETE_PREFIX).map(LayoutChoice::Delete))
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ToThePage {
    Apply { name: String },
    SaveAs,
}

pub(crate) fn laid_out(mut project: Project, layout: Layout) -> Project {
    project.set_layout(layout);
    project
}

pub(crate) fn with_the_layout_of(last: &Session, project: Project) -> Project {
    laid_out(project, last.project().layout())
}

fn last_used_on_disk(app: &AppHandle) -> Layout {
    settings_file(app).map_or(Layout::DEFAULT, |file| settings_in(&file).last_layout)
}

fn saved_on_disk(app: &AppHandle) -> Vec<SavedLayout> {
    settings_file(app).map_or_else(Vec::new, |file| settings_in(&file).layouts)
}

pub(crate) fn start_as_kept(app: &AppHandle, launch: Project) {
    let state = app.state::<AppState>();
    match lock(&state.session, "session") {
        Ok(mut session) => *session = with_the_switch_of(&session, Session::new(laid_out(launch, last_used_on_disk(app)))),
        Err(error) => eprintln!("warning: the layout last used could not be shown: {error}"),
    }
}

pub(crate) fn keep_as_last_used(app: &AppHandle, layout: Layout) {
    if let Err(error) = keep_setting(app, SettingChange::LastLayout(layout)) {
        eprintln!("warning: a new project will not start with this layout: {error}");
    }
}

fn layout_in_the_window(state: &AppState) -> Result<Layout, String> {
    Ok(lock(&state.session, "session")?.project().layout())
}

pub(crate) fn keep_the_window_layout(app: &AppHandle, state: &AppState) {
    match layout_in_the_window(state) {
        Ok(layout) => keep_as_last_used(app, layout),
        Err(error) => eprintln!("warning: a new project will not start with this layout: {error}"),
    }
}

pub(crate) fn kept_as_last_used(app: &AppHandle, state: &AppState, view: Result<ProjectView, String>) -> Result<ProjectView, String> {
    if view.is_ok() {
        keep_the_window_layout(app, state);
    }
    view
}

pub(crate) fn layout_applied(state: &AppState, saved: &[SavedLayout], name: &str) -> Result<ProjectView, String> {
    let layout = layout_named(saved, name).map_err(|refused| nothing_changed(&refused))?.layout.clone();
    let mut session = lock(&state.session, "session")?;
    session.set_layout(layout);
    Ok(ProjectView::of(&session))
}

pub(crate) fn saved_from_the_window(state: &AppState, saved: &[SavedLayout], name: &str) -> Result<Vec<SavedLayout>, String> {
    with_layout_saved_as(saved, name, layout_in_the_window(state)?).map_err(|refused| nothing_changed(&refused))
}

pub(crate) fn updated_from_the_window(state: &AppState, saved: &[SavedLayout], name: &str) -> Result<Vec<SavedLayout>, String> {
    with_layout_updated(saved, name, layout_in_the_window(state)?).map_err(|refused| nothing_changed(&refused))
}

fn nothing_changed(refused: &LayoutRefused) -> String {
    format!("nothing was changed: {refused}.")
}

fn keep_the_list(app: &AppHandle, list: Vec<SavedLayout>) -> Result<(), String> {
    let names = layout_names(&list);
    keep_setting(app, SettingChange::Layouts(list))?;
    if let Err(error) = listed_in_the_menu(app, &names) {
        eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {SUBMENU_TEXT} does not show the layouts saved: {error}");
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn save_layout_as(app: AppHandle, state: tauri::State<'_, AppState>, name: String) -> Result<(), String> {
    let list = saved_from_the_window(&state, &saved_on_disk(&app), &name)?;
    keep_the_list(&app, list)
}

#[tauri::command]
pub(crate) fn apply_layout(app: AppHandle, state: tauri::State<'_, AppState>, name: String) -> Result<ProjectView, String> {
    let view = layout_applied(&state, &saved_on_disk(&app), &name);
    kept_as_last_used(&app, &state, view)
}

#[tauri::command]
pub(crate) fn update_layout(app: AppHandle, state: tauri::State<'_, AppState>, name: String) -> Result<(), String> {
    let list = updated_from_the_window(&state, &saved_on_disk(&app), &name)?;
    keep_the_list(&app, list)
}

#[tauri::command]
pub(crate) fn delete_layout(app: AppHandle, name: String) -> Result<(), String> {
    deleted_from_disk(&app, &name)
}

pub(crate) fn layout_chosen(app: &AppHandle, choice: LayoutChoice) {
    let done = match choice {
        LayoutChoice::Apply(name) => told_the_page(app, ToThePage::Apply { name: name.to_string() }),
        LayoutChoice::SaveAs => told_the_page(app, ToThePage::SaveAs),
        LayoutChoice::Update(name) => updated_from_the_window(&app.state::<AppState>(), &saved_on_disk(app), name).and_then(|list| keep_the_list(app, list)),
        LayoutChoice::Delete(name) => {
            ask_before_deleting(app, name);
            Ok(())
        }
    };
    if let Err(error) = done {
        eprintln!("warning: {VIEW_MENU_TITLE} \u{25b8} {SUBMENU_TEXT} did not do what was chosen: {error}");
    }
}

fn told_the_page(app: &AppHandle, told: ToThePage) -> Result<(), String> {
    app.emit(LAYOUT_CHOSEN, told).map_err(|error| error.to_string())
}

fn delete_question(name: &str) -> String {
    format!("Delete the layout {}? Projects keep the layout they have, but it leaves View \u{25b8} {SUBMENU_TEXT}, and this can\u{2019}t be undone.", saw_core::quoted_name(name))
}

fn ask_before_deleting(app: &AppHandle, name: &str) {
    let answering = app.clone();
    let name = name.to_string();
    app.dialog()
        .message(delete_question(&name))
        .title(DELETE_TEXT)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom("Delete".to_string(), "Cancel".to_string()))
        .show(move |delete| {
            if delete && let Err(error) = deleted_from_disk(&answering, &name) {
                eprintln!("warning: the layout was not deleted: {error}");
            }
        });
}

fn deleted_from_disk(app: &AppHandle, name: &str) -> Result<(), String> {
    let list = without_layout(&saved_on_disk(app), name).map_err(|refused| nothing_changed(&refused))?;
    keep_the_list(app, list)
}

type MenuItems = Vec<Box<dyn IsMenuItem<Wry>>>;

fn as_refs(items: &MenuItems) -> Vec<&dyn IsMenuItem<Wry>> {
    items.iter().map(|item| item.as_ref()).collect()
}

fn named_items(app: &AppHandle, names: &[String], prefix: &str) -> tauri::Result<MenuItems> {
    names
        .iter()
        .map(|name| Ok(Box::new(MenuItem::with_id(app, format!("{prefix}{name}"), name, true, None::<&str>)?) as Box<dyn IsMenuItem<Wry>>))
        .collect()
}

fn submenu_of(app: &AppHandle, text: &str, items: &MenuItems) -> tauri::Result<Submenu<Wry>> {
    Submenu::with_items(app, text, !items.is_empty(), &as_refs(items))
}

fn layout_items(app: &AppHandle, names: &[String]) -> tauri::Result<MenuItems> {
    let mut items = named_items(app, names, APPLY_PREFIX)?;
    if items.is_empty() {
        items.push(Box::new(MenuItem::new(app, NONE_SAVED_TEXT, false, None::<&str>)?));
    }
    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(MenuItem::with_id(app, SAVE_AS_ID, SAVE_AS_TEXT, true, None::<&str>)?));
    items.push(Box::new(submenu_of(app, UPDATE_TEXT, &named_items(app, names, UPDATE_PREFIX)?)?));
    items.push(Box::new(submenu_of(app, DELETE_TEXT, &named_items(app, names, DELETE_PREFIX)?)?));
    Ok(items)
}

pub(crate) fn add_layouts_menu(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let items = layout_items(app, &layout_names(&saved_on_disk(app)))?;
    let layouts = Submenu::with_id_and_items(app, SUBMENU_ID, SUBMENU_TEXT, true, &as_refs(&items))?;
    match menus::submenu_titled(menu, VIEW_MENU_TITLE)? {
        Some(view) => view.append_items(&[&PredefinedMenuItem::separator(app)?, &layouts]),
        None => menus::insert_own_submenu(app, menu, VIEW_MENU_TITLE, VIEW_MENU_POSITION_AFTER_EDIT, &[&layouts]),
    }
}

fn layouts_submenu(app: &AppHandle) -> Option<Submenu<Wry>> {
    let view = menus::submenu_titled(&app.menu()?, VIEW_MENU_TITLE).ok()??;
    view.get(SUBMENU_ID)?.as_submenu().cloned()
}

fn listed_in_the_menu(app: &AppHandle, names: &[String]) -> Result<(), String> {
    let layouts = layouts_submenu(app).ok_or("the submenu is not there")?;
    let fresh = layout_items(app, names).map_err(|error| error.to_string())?;
    for item in layouts.items().map_err(|error| error.to_string())? {
        let removed = match &item {
            MenuItemKind::MenuItem(each) => layouts.remove(each),
            MenuItemKind::Submenu(each) => layouts.remove(each),
            MenuItemKind::Predefined(each) => layouts.remove(each),
            MenuItemKind::Check(each) => layouts.remove(each),
            MenuItemKind::Icon(each) => layouts.remove(each),
        };
        removed.map_err(|error| error.to_string())?;
    }
    layouts.append_items(&as_refs(&fresh)).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_is_view_layouts_with_save_update_and_delete() {
        assert_eq!((VIEW_MENU_TITLE, SUBMENU_TEXT), ("View", "Layouts"));
        assert_eq!((SAVE_AS_TEXT, UPDATE_TEXT, DELETE_TEXT), ("Save Layout As\u{2026}", "Update Layout", "Delete Layout"));
    }

    #[test]
    fn each_items_id_says_what_to_do_with_which_layout_and_no_other_id_does() {
        assert_eq!(layout_chosen_by("layoutApply:Mix"), Some(LayoutChoice::Apply("Mix")));
        assert_eq!(layout_chosen_by("layoutUpdate:My: mix"), Some(LayoutChoice::Update("My: mix")));
        assert_eq!(layout_chosen_by("layoutDelete:Write"), Some(LayoutChoice::Delete("Write")));
        assert_eq!(layout_chosen_by(SAVE_AS_ID), Some(LayoutChoice::SaveAs));
        assert_eq!(layout_chosen_by("settings"), None);
        assert_eq!(layout_chosen_by(SUBMENU_ID), None);
    }

    #[test]
    fn the_page_hears_a_choice_under_the_name_and_words_it_listens_for() {
        assert_eq!(LAYOUT_CHOSEN, "layout-chosen");
        assert_eq!(serde_json::to_value(ToThePage::Apply { name: "Mix".to_string() }).unwrap(), serde_json::json!({ "type": "apply", "name": "Mix" }));
        assert_eq!(serde_json::to_value(ToThePage::SaveAs).unwrap(), serde_json::json!({ "type": "saveAs" }));
    }

    #[test]
    fn deleting_asks_first_and_says_it_cannot_be_undone() {
        assert_eq!(
            delete_question("Mix"),
            "Delete the layout \"Mix\"? Projects keep the layout they have, but it leaves View \u{25b8} Layouts, and this can\u{2019}t be undone."
        );
    }
}
