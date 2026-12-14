use tauri::menu::{IsMenuItem, Menu, MenuItemKind, Submenu};
use tauri::{AppHandle, Wry};

pub(crate) const VIEW_MENU_TITLE: &str = "View";
pub(crate) const VIEW_MENU_POSITION_AFTER_EDIT: usize = 3;

fn titled(item: &MenuItemKind<Wry>, title: &str) -> bool {
    matches!(item, MenuItemKind::Submenu(submenu) if submenu.text().is_ok_and(|text| text == title))
}

pub(crate) fn submenu_titled(menu: &Menu<Wry>, title: &str) -> tauri::Result<Option<Submenu<Wry>>> {
    Ok(menu.items()?.into_iter().find(|item| titled(item, title)).and_then(|item| item.as_submenu().cloned()))
}

pub(crate) fn position_after(menu: &Menu<Wry>, title: &str, otherwise: usize) -> tauri::Result<usize> {
    Ok(menu.items()?.iter().position(|item| titled(item, title)).map_or(otherwise, |at| at + 1))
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
