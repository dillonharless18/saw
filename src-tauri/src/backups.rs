use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use saw_core::Project;
use saw_core::storage::{LocalTime, backup_label};
use saw_disk::{self as disk, BackupStarted};
use tauri::menu::{IsMenuItem, MenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::{AppState, file_menu, files, menus};

pub(crate) const SUBMENU_ID: &str = "revertTo";
const SUBMENU_TEXT: &str = "Revert to";
const ITEM_PREFIX: &str = "revertTo:";
const REVERT_TO_CHOSEN: &str = "revert-to";
const REVERT: &str = "Revert";
const OPEN: &str = "Open";
const CANCEL: &str = "Cancel";

pub(crate) fn local_time_of(at: SystemTime) -> LocalTime {
    let seconds = match at.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs() as i64,
        Err(before) => -(before.duration().as_secs() as i64),
    };
    LocalTime::at(seconds, offset_from_utc_at(seconds))
}

#[cfg(target_os = "macos")]
fn offset_from_utc_at(seconds: i64) -> i64 {
    use objc2_foundation::{NSDate, NSTimeZone};
    let date = NSDate::dateWithTimeIntervalSince1970(seconds as f64);
    NSTimeZone::localTimeZone().secondsFromGMTForDate(&date) as i64
}

#[cfg(not(target_os = "macos"))]
fn offset_from_utc_at(_seconds: i64) -> i64 {
    0
}

const NO_BACKUP: &str = "warning: the song was saved without a backup of the version it replaced";

pub(crate) fn start_keeping_the_version_replaced(folder: &Path, project: &Project) -> Option<BackupStarted> {
    disk::start_a_backup(folder, project, local_time_of).unwrap_or_else(|error| {
        eprintln!("{NO_BACKUP}: {error}");
        None
    })
}

pub(crate) fn kept_once_saved(started: Option<BackupStarted>, saved: bool) {
    match started {
        Some(started) if saved => {
            if let Err(error) = started.finish() {
                eprintln!("{NO_BACKUP}: {error}");
            }
        }
        Some(started) => started.give_up(),
        None => {}
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RevertItem {
    pub(crate) id: String,
    pub(crate) label: String,
}

pub(crate) fn revert_items(backups: &[String]) -> Vec<RevertItem> {
    backups
        .iter()
        .map(|name| RevertItem { id: format!("{ITEM_PREFIX}{name}"), label: backup_label(name).unwrap_or_else(|| name.clone()) })
        .collect()
}

pub(crate) fn backup_chosen_by(id: &str) -> Option<&str> {
    id.strip_prefix(ITEM_PREFIX)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reverting {
    ToBackup { label: String },
    ToVersion { name: String, label: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RevertAsked {
    pub(crate) to: Reverting,
    pub(crate) unsaved: bool,
}

impl RevertAsked {
    pub(crate) fn title(&self) -> String {
        match &self.to {
            Reverting::ToBackup { label } => format!("Revert to the version saved {label}?"),
            Reverting::ToVersion { name, .. } => format!("Open the kept version \u{201c}{name}\u{201d}?"),
        }
    }

    pub(crate) fn words(&self) -> String {
        let back = "The song as you last saved it stays as it is until you save, so Don\u{2019}t Save takes you back to it.";
        let kept = match &self.to {
            Reverting::ToBackup { .. } => format!("The song opens as it was then, marked unsaved. {back}"),
            Reverting::ToVersion { label, .. } => format!("The song opens as it was when you kept this version, {label}, marked unsaved. {back}"),
        };
        match self.unsaved {
            true => format!("{kept} Changes you have not saved yet will be lost."),
            false => kept,
        }
    }

    fn button(&self) -> &'static str {
        match self.to {
            Reverting::ToBackup { .. } => REVERT,
            Reverting::ToVersion { .. } => OPEN,
        }
    }
}

pub(crate) fn asked_with_an_alert(app: &AppHandle) -> impl FnMut(&RevertAsked) -> bool + '_ {
    move |asked| {
        app.dialog()
            .message(asked.words())
            .title(asked.title())
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(asked.button().to_string(), CANCEL.to_string()))
            .blocking_show()
    }
}

pub(crate) fn backup_chosen(app: &AppHandle, backup: &str) {
    if let Err(error) = app.emit(REVERT_TO_CHOSEN, backup) {
        eprintln!("warning: File \u{25b8} {SUBMENU_TEXT} did not reach the window: {error}");
    }
}

pub(crate) fn revert_submenu(app: &AppHandle) -> tauri::Result<Submenu<Wry>> {
    Submenu::with_id(app, SUBMENU_ID, SUBMENU_TEXT, false)
}

fn backups_of_the_song(state: &AppState) -> Vec<String> {
    match files::known_folder(state) {
        Ok(Some(folder)) => disk::backups(&folder),
        _ => Vec::new(),
    }
}

pub(crate) fn show_in_the_menu(app: &AppHandle) {
    let backups = backups_of_the_song(&app.state::<AppState>());
    if let Err(error) = listed_in_the_menu(app, &revert_items(&backups)) {
        eprintln!("warning: File \u{25b8} {SUBMENU_TEXT} does not show the song's backups: {error}");
    }
}

fn listed_in_the_menu(app: &AppHandle, items: &[RevertItem]) -> Result<(), String> {
    let submenu = file_menu::file_submenu_item(app, SUBMENU_ID).ok_or("the submenu is not there")?;
    let fresh: Vec<MenuItem<Wry>> = items
        .iter()
        .map(|item| MenuItem::with_id(app, &item.id, &item.label, true, None::<&str>))
        .collect::<tauri::Result<_>>()
        .map_err(|error| error.to_string())?;
    menus::emptied(&submenu).map_err(|error| error.to_string())?;
    let refs: Vec<&dyn IsMenuItem<Wry>> = fresh.iter().map(|item| item as &dyn IsMenuItem<Wry>).collect();
    submenu.append_items(&refs).map_err(|error| error.to_string())?;
    submenu.set_enabled(!items.is_empty()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_lists_each_backup_by_its_date_and_time_and_hears_which_was_chosen() {
        let items = revert_items(&["2026-12-17 14.03.22".to_string(), "2026-12-17 09.00.05 2".to_string()]);

        assert_eq!(
            items,
            [
                RevertItem { id: "revertTo:2026-12-17 14.03.22".to_string(), label: "Dec 17, 2026 at 2:03:22 PM".to_string() },
                RevertItem { id: "revertTo:2026-12-17 09.00.05 2".to_string(), label: "Dec 17, 2026 at 9:00:05 AM (2)".to_string() },
            ]
        );
        assert_eq!(items.iter().map(|item| backup_chosen_by(&item.id)).collect::<Vec<_>>(), [Some("2026-12-17 14.03.22"), Some("2026-12-17 09.00.05 2")]);
        assert_eq!(backup_chosen_by(SUBMENU_ID), None);
        assert_eq!(backup_chosen_by("save"), None);
    }

    #[test]
    fn the_page_hears_a_backup_chosen_under_file_revert_to() {
        assert_eq!((REVERT_TO_CHOSEN, SUBMENU_TEXT), ("revert-to", "Revert to"));
    }

    #[test]
    fn reverting_asks_first_and_says_unsaved_changes_are_lost_only_when_there_are_some() {
        let asked = RevertAsked { to: Reverting::ToBackup { label: "Dec 17, 2026 at 2:03:22 PM".to_string() }, unsaved: false };
        assert_eq!(asked.title(), "Revert to the version saved Dec 17, 2026 at 2:03:22 PM?");
        assert_eq!(
            asked.words(),
            "The song opens as it was then, marked unsaved. The song as you last saved it stays as it is until you save, so Don\u{2019}t Save takes you back to it."
        );
        assert!(RevertAsked { unsaved: true, ..asked.clone() }.words().ends_with(" Changes you have not saved yet will be lost."));
        assert_eq!((asked.button(), CANCEL), ("Revert", "Cancel"));
    }

    #[test]
    fn opening_a_kept_version_asks_first_by_its_name_and_when_it_was_kept() {
        let asked = RevertAsked { to: Reverting::ToVersion { name: "before the chorus".to_string(), label: "Dec 17, 2026 at 2:03:22 PM".to_string() }, unsaved: false };
        assert_eq!(asked.title(), "Open the kept version \u{201c}before the chorus\u{201d}?");
        assert_eq!(
            asked.words(),
            "The song opens as it was when you kept this version, Dec 17, 2026 at 2:03:22 PM, marked unsaved. The song as you last saved it stays as it is until you save, so Don\u{2019}t Save takes you back to it."
        );
        assert!(RevertAsked { unsaved: true, ..asked.clone() }.words().ends_with(" Changes you have not saved yet will be lost."));
        assert_eq!(asked.button(), "Open");
    }

    #[test]
    fn a_saves_time_is_read_in_the_macs_own_time_zone() {
        let at = UNIX_EPOCH + std::time::Duration::from_secs(1_797_516_202);
        let offset = offset_from_utc_at(1_797_516_202);
        assert_eq!(local_time_of(at), LocalTime::at(1_797_516_202, offset));
        assert!(offset.abs() <= 14 * 3_600);
    }
}
