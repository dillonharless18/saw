use tauri::menu::{IsMenuItem, Menu, MenuItemKind, Submenu};
use tauri::{AppHandle, Wry};

pub(crate) const VIEW_MENU_TITLE: &str = "View";
pub(crate) const VIEW_MENU_POSITION_AFTER_EDIT: usize = 3;

pub(crate) fn submenu_titled(menu: &Menu<Wry>, title: &str) -> tauri::Result<Option<Submenu<Wry>>> {
    Ok(menu.items()?.into_iter().find_map(|item| match item {
        MenuItemKind::Submenu(submenu) if submenu.text().is_ok_and(|text| text == title) => Some(submenu),
        _ => None,
    }))
}

pub(crate) fn insert_own_submenu(
    app: &AppHandle,
    menu: &Menu<Wry>,
    title: &str,
    position: usize,
    items: &[&dyn IsMenuItem<Wry>],
) -> tauri::Result<()> {
    menu.insert(&Submenu::with_items(app, title, true, items)?, position)
}
