use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter};

use crate::{backups, menus};

const FILE_MENU_CHOSEN: &str = "file-menu";
type FileItem = (&'static str, &'static str, Option<&'static str>);

const FILE_MENU_GROUPS: [&[FileItem]; 3] = [
    &[("new", "New…", Some("CmdOrCtrl+N")), ("open", "Open…", Some("CmdOrCtrl+O"))],
    &[
        ("save", "Save", Some("CmdOrCtrl+S")),
        ("saveAs", "Save As…", Some("CmdOrCtrl+Shift+S")),
        ("keepVersion", "Keep This Version…", None),
        ("keptVersions", "Kept Versions…", None),
        ("exportToLogic", "Export to Logic…", None),
        ("exportSongWav", "Export Song as WAV…", None),
    ],
    &[("importAudio", "Import Audio…", Some("CmdOrCtrl+Shift+I")), ("setTheTone", "Set the Tone…", None)],
];

pub(crate) fn is_a_file_item(id: &str) -> bool {
    file_item_ids().any(|item| item == id)
}

pub(crate) fn file_item_ids() -> impl Iterator<Item = &'static str> {
    FILE_MENU_GROUPS.into_iter().flatten().map(|(id, _, _)| *id)
}

enum FileMenuEntry {
    Item(MenuItem<tauri::Wry>),
    Submenu(Submenu<tauri::Wry>),
    Separator(PredefinedMenuItem<tauri::Wry>),
}

impl FileMenuEntry {
    fn as_menu_item(&self) -> &dyn IsMenuItem<tauri::Wry> {
        match self {
            FileMenuEntry::Item(item) => item,
            FileMenuEntry::Submenu(submenu) => submenu,
            FileMenuEntry::Separator(separator) => separator,
        }
    }
}

pub(crate) fn add_file_items(app: &AppHandle, menu: &Menu<tauri::Wry>) -> tauri::Result<()> {
    let entries = file_menu_entries(app)?;
    let items: Vec<&dyn IsMenuItem<tauri::Wry>> = entries.iter().map(FileMenuEntry::as_menu_item).collect();

    match menus::submenu_titled(menu, FILE_MENU_TITLE)? {
        Some(file) => file.prepend_items(&items),
        None => menus::insert_own_submenu(
            app,
            menu,
            FILE_MENU_TITLE,
            FILE_MENU_POSITION_AFTER_THE_APP_MENU,
            all_but_the_foot_separator(&items),
        ),
    }
}

pub(crate) fn file_item_chosen(app: &AppHandle, id: &str) {
    if let Err(error) = app.emit(FILE_MENU_CHOSEN, id) {
        eprintln!("warning: the File menu's {id} did not reach the window: {error}");
    }
}

fn file_menu_entries(app: &AppHandle) -> tauri::Result<Vec<FileMenuEntry>> {
    let mut entries = Vec::new();
    for group in FILE_MENU_GROUPS {
        for (id, text, shortcut) in group {
            entries.push(FileMenuEntry::Item(MenuItem::with_id(app, *id, *text, true, *shortcut)?));
            if *id == REVERT_TO_COMES_AFTER {
                entries.push(FileMenuEntry::Submenu(backups::revert_submenu(app)?));
            }
        }
        entries.push(FileMenuEntry::Separator(PredefinedMenuItem::separator(app)?));
    }
    Ok(entries)
}

const FILE_MENU_TITLE: &str = "File";
const REVERT_TO_COMES_AFTER: &str = "saveAs";

const FILE_MENU_POSITION_AFTER_THE_APP_MENU: usize = 1;

pub(crate) fn file_submenu_item(app: &AppHandle, id: &str) -> Option<Submenu<tauri::Wry>> {
    let file = menus::submenu_titled(&app.menu()?, FILE_MENU_TITLE).ok()??;
    file.get(id)?.as_submenu().cloned()
}

fn all_but_the_foot_separator<T>(items: &[T]) -> &[T] {
    &items[..items.len() - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_menus_items_are_the_ones_the_page_listens_for() {
        assert_eq!(FILE_MENU_CHOSEN, "file-menu");
        assert_eq!(file_item_ids().collect::<Vec<_>>(), ["new", "open", "save", "saveAs", "keepVersion", "keptVersions", "exportToLogic", "exportSongWav", "importAudio", "setTheTone"]);
    }

    #[test]
    fn the_file_menus_items_read_and_are_reached_as_on_a_mac() {
        assert_eq!(
            FILE_MENU_GROUPS,
            [
                &[("new", "New…", Some("CmdOrCtrl+N")), ("open", "Open…", Some("CmdOrCtrl+O"))][..],
                &[
                    ("save", "Save", Some("CmdOrCtrl+S")),
                    ("saveAs", "Save As…", Some("CmdOrCtrl+Shift+S")),
                    ("keepVersion", "Keep This Version…", None),
                    ("keptVersions", "Kept Versions…", None),
                    ("exportToLogic", "Export to Logic…", None),
                    ("exportSongWav", "Export Song as WAV…", None),
                ][..],
                &[("importAudio", "Import Audio…", Some("CmdOrCtrl+Shift+I")), ("setTheTone", "Set the Tone…", None)][..],
            ]
        );
        assert_eq!((FILE_MENU_TITLE, FILE_MENU_POSITION_AFTER_THE_APP_MENU), ("File", 1));
    }

    #[test]
    fn a_file_menu_of_our_own_has_no_separator_at_its_foot() {
        assert_eq!(all_but_the_foot_separator(&["new", "open", "-", "save", "saveAs", "-"]), ["new", "open", "-", "save", "saveAs"]);
    }
}
