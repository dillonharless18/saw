use tauri::menu::{IsMenuItem, Menu, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Wry};

pub(crate) const APP_MENU_TITLE: &str = "SAW";
pub(crate) const VIEW_MENU_TITLE: &str = "View";
pub(crate) const VIEW_MENU_POSITION_AFTER_EDIT: usize = 3;

fn titled(item: &MenuItemKind<Wry>, title: &str) -> bool {
    matches!(item, MenuItemKind::Submenu(submenu) if submenu.text().is_ok_and(|text| text == title))
}

pub(crate) fn submenu_titled(menu: &Menu<Wry>, title: &str) -> tauri::Result<Option<Submenu<Wry>>> {
    Ok(menu.items()?.into_iter().find(|item| titled(item, title)).and_then(|item| item.as_submenu().cloned()))
}

pub(crate) fn app_submenu(menu: &Menu<Wry>) -> tauri::Result<Option<Submenu<Wry>>> {
    Ok(menu.items()?.into_iter().next().and_then(|item| item.as_submenu().cloned()))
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

fn add_to_view_menu(
    app: &AppHandle,
    menu: &Menu<Wry>,
    item: &dyn IsMenuItem<Wry>,
    into_view: impl FnOnce(&Submenu<Wry>) -> tauri::Result<()>,
) -> tauri::Result<()> {
    match submenu_titled(menu, VIEW_MENU_TITLE)? {
        Some(view) => into_view(&view),
        None => insert_own_submenu(app, menu, VIEW_MENU_TITLE, VIEW_MENU_POSITION_AFTER_EDIT, &[item]),
    }
}

pub(crate) fn append_to_view_menu(app: &AppHandle, menu: &Menu<Wry>, item: &dyn IsMenuItem<Wry>) -> tauri::Result<()> {
    append_group_to_view_menu(app, menu, &[item])
}

pub(crate) fn append_group_to_view_menu(app: &AppHandle, menu: &Menu<Wry>, items: &[&dyn IsMenuItem<Wry>]) -> tauri::Result<()> {
    match submenu_titled(menu, VIEW_MENU_TITLE)? {
        Some(view) => {
            view.append(&PredefinedMenuItem::separator(app)?)?;
            view.append_items(items)
        }
        None => insert_own_submenu(app, menu, VIEW_MENU_TITLE, VIEW_MENU_POSITION_AFTER_EDIT, items),
    }
}

pub(crate) fn prepend_to_view_menu(app: &AppHandle, menu: &Menu<Wry>, item: &dyn IsMenuItem<Wry>) -> tauri::Result<()> {
    add_to_view_menu(app, menu, item, |view| view.prepend_items(&[item, &PredefinedMenuItem::separator(app)?]))
}

pub(crate) fn emptied(submenu: &Submenu<Wry>) -> tauri::Result<()> {
    for item in submenu.items()? {
        match &item {
            MenuItemKind::MenuItem(each) => submenu.remove(each),
            MenuItemKind::Submenu(each) => submenu.remove(each),
            MenuItemKind::Predefined(each) => submenu.remove(each),
            MenuItemKind::Check(each) => submenu.remove(each),
            MenuItemKind::Icon(each) => submenu.remove(each),
        }?;
    }
    Ok(())
}

pub(crate) fn view_menu(app: &AppHandle) -> Option<Submenu<Wry>> {
    submenu_titled(&app.menu()?, VIEW_MENU_TITLE).ok()?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_menu_is_titled_with_the_apps_name() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();

        assert_eq!(config["productName"], serde_json::json!(APP_MENU_TITLE));
    }
}
