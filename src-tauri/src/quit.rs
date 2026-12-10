use std::sync::Mutex;

use saw_core::Session;
use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent, Wry};

use crate::AppState;
use crate::where_saved::WhereSaved;

const QUIT_REQUESTED: &str = "quit-requested";
pub(crate) const MENU_ID: &str = "quit";

fn plugin_windows_settled(app: &AppHandle) {
    if let Err(error) = crate::plugin_tracks::settled(app) {
        eprintln!("changes made in plugins' windows were not counted before quitting: {error}");
    }
}

fn has_unsaved_work(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    has_unsaved_work_in(&state.session, &state.where_saved)
}

fn has_unsaved_work_in(session: &Mutex<Session>, where_saved: &Mutex<WhereSaved>) -> bool {
    has_unsaved_changes_in(session) || conversation_waiting_in(where_saved)
}

fn has_unsaved_changes_in(session: &Mutex<Session>) -> bool {
    session.lock().is_ok_and(|session| session.has_unsaved_changes())
}

fn conversation_waiting_in(where_saved: &Mutex<WhereSaved>) -> bool {
    where_saved.lock().is_ok_and(|where_saved| where_saved.conversation_waiting())
}

fn asked_before_quitting(app: &AppHandle) -> bool {
    has_unsaved_work(app) && app.emit(QUIT_REQUESTED, ()).is_ok()
}

pub(crate) fn quit_or_ask(app: &AppHandle) {
    plugin_windows_settled(app);
    if !asked_before_quitting(app) {
        app.exit(0);
    }
}

#[tauri::command]
pub(crate) fn quit(app: AppHandle) {
    app.exit(0);
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        plugin_windows_settled(window.app_handle());
        if asked_before_quitting(window.app_handle()) {
            api.prevent_close();
        }
    }
}

pub(crate) fn use_own_quit_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    match stock_quit_item(menu)? {
        Some((app_menu, stock_quit)) => replace_stock_quit(app, &app_menu, &stock_quit),
        None => {
            eprintln!("{QUIT_NOT_REPLACED_WARNING}");
            Ok(())
        }
    }
}

fn replace_stock_quit(app: &AppHandle, app_menu: &Submenu<Wry>, stock_quit: &PredefinedMenuItem<Wry>) -> tauri::Result<()> {
    app_menu.remove(stock_quit)?;
    let quit = MenuItem::with_id(app, MENU_ID, QUIT_TEXT, true, Some(QUIT_SHORTCUT))?;
    app_menu.append(&quit)?;
    Ok(())
}

const QUIT_TEXT: &str = "Quit SAW";
const QUIT_SHORTCUT: &str = "CmdOrCtrl+Q";
const QUIT_NOT_REPLACED_WARNING: &str =
    "warning: the Quit menu item was not replaced; ⌘Q will not ask about unsaved changes";

fn stock_quit_item(menu: &Menu<Wry>) -> tauri::Result<Option<(Submenu<Wry>, PredefinedMenuItem<Wry>)>> {
    let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() else {
        return Ok(None);
    };
    let Some(MenuItemKind::Predefined(stock_quit)) = app_menu.items()?.into_iter().last() else {
        return Ok(None);
    };
    Ok(Some((app_menu, stock_quit)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::{Command, Project};
    use std::path::PathBuf;
    use std::sync::Arc;

    #[test]
    fn a_session_with_no_edits_has_nothing_to_lose() {
        assert!(!has_unsaved_changes_in(&Mutex::new(Session::new(Project::demo()))));
    }

    #[test]
    fn a_session_with_an_edit_not_saved_has_work_to_lose() {
        let mut session = Session::new(Project::demo());
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        assert!(has_unsaved_changes_in(&Mutex::new(session)));
    }

    #[test]
    fn a_session_that_cannot_be_read_has_nothing_that_could_be_saved_anyway() {
        let mut session = Session::new(Project::demo());
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let session = Arc::new(Mutex::new(session));
        let poisoner = Arc::clone(&session);
        let _ = std::thread::spawn(move || {
            let _held = poisoner.lock().unwrap();
            panic!("poison the session's lock");
        })
        .join();
        assert!(session.is_poisoned());
        assert!(!has_unsaved_changes_in(&session));
    }

    #[test]
    fn a_never_saved_project_with_nothing_said_has_nothing_to_lose() {
        assert!(!conversation_waiting_in(&Mutex::new(WhereSaved::NotYet)));
    }

    #[test]
    fn a_conversation_waiting_for_the_first_save_is_work_to_lose() {
        assert!(conversation_waiting_in(&Mutex::new(WhereSaved::NotYetWithAConversationWaiting)));
    }

    #[test]
    fn where_the_project_is_saved_that_cannot_be_read_has_no_conversation_to_lose() {
        let where_saved = Arc::new(Mutex::new(WhereSaved::NotYetWithAConversationWaiting));
        let poisoner = Arc::clone(&where_saved);
        let _ = std::thread::spawn(move || {
            let _held = poisoner.lock().unwrap();
            panic!("poison the lock on where the project is saved");
        })
        .join();
        assert!(where_saved.is_poisoned());
        assert!(!conversation_waiting_in(&where_saved));
    }

    #[test]
    fn quitting_asks_when_the_music_is_unsaved_or_a_conversation_waits_for_the_first_save() {
        let edited = || {
            let mut session = Session::new(Project::demo());
            session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
            session
        };
        let asks = |session: Session, where_saved: WhereSaved| has_unsaved_work_in(&Mutex::new(session), &Mutex::new(where_saved));
        assert!(!asks(Session::new(Project::demo()), WhereSaved::NotYet));
        assert!(asks(edited(), WhereSaved::NotYet));
        assert!(asks(Session::new(Project::demo()), WhereSaved::NotYetWithAConversationWaiting));
        assert!(asks(edited(), WhereSaved::NotYetWithAConversationWaiting));
        assert!(!asks(Session::new(Project::demo()), WhereSaved::In(PathBuf::from("/Music/SAW/Song.saw"))));
    }

    #[test]
    fn the_quit_item_and_the_event_are_the_ones_the_page_and_the_menu_use() {
        assert_eq!((MENU_ID, QUIT_REQUESTED), ("quit", "quit-requested"));
        assert_eq!((QUIT_TEXT, QUIT_SHORTCUT), ("Quit SAW", "CmdOrCtrl+Q"));
    }
}
