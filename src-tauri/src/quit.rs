use std::sync::Mutex;

use saw_core::Session;
use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent, Wry};

use crate::AppState;

/// The event that asks the UI to prompt about unsaved changes before the app quits.
const QUIT_REQUESTED: &str = "quit-requested";
/// The id of the app menu's own Quit item.
pub(crate) const MENU_ID: &str = "quit";

/// Whether quitting now would lose work. If the session cannot be read, nothing can be saved anyway.
fn has_unsaved_changes(app: &AppHandle) -> bool {
    has_unsaved_changes_in(&app.state::<AppState>().session)
}

fn has_unsaved_changes_in(session: &Mutex<Session>) -> bool {
    session.lock().is_ok_and(|session| session.has_unsaved_changes())
}

/// If quitting now would lose work, ask the UI to prompt about it (it calls
/// `quit` itself if the user goes ahead) and return true: the app must stay
/// open. False means there is nothing to lose, or no one to ask.
fn asked_before_quitting(app: &AppHandle) -> bool {
    has_unsaved_changes(app) && app.emit(QUIT_REQUESTED, ()).is_ok()
}

/// Quit, unless there are unsaved changes to ask about first.
pub(crate) fn quit_or_ask(app: &AppHandle) {
    if !asked_before_quitting(app) {
        app.exit(0);
    }
}

/// Quit the app at once. The UI calls this after its prompt, or when there was nothing to lose.
#[tauri::command]
pub(crate) fn quit(app: AppHandle) {
    app.exit(0);
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    // Closing the only window quits the app, so it asks first too.
    if let WindowEvent::CloseRequested { api, .. } = event
        && asked_before_quitting(window.app_handle())
    {
        api.prevent_close();
    }
}

/// The stock Quit calls macOS's `terminate:`
/// directly, which nothing can stop, so it would quit past the
/// unsaved-changes prompt.
pub(crate) fn use_own_quit_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    match stock_quit_item(menu)? {
        Some((app_menu, stock_quit)) => {
            app_menu.remove(&stock_quit)?;
            let quit = MenuItem::with_id(app, MENU_ID, QUIT_TEXT, true, Some(QUIT_SHORTCUT))?;
            app_menu.append(&quit)?;
        }
        // A Tauri upgrade changed the stock menu's shape: say so, since it only shows as lost work.
        None => eprintln!("{QUIT_NOT_REPLACED_WARNING}"),
    }
    Ok(())
}

const QUIT_TEXT: &str = "Quit SAW";
const QUIT_SHORTCUT: &str = "CmdOrCtrl+Q";
const QUIT_NOT_REPLACED_WARNING: &str =
    "warning: the Quit menu item was not replaced; ⌘Q will not ask about unsaved changes";

// The app menu is the first, and Quit its last item.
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
    fn the_quit_item_and_the_event_are_the_ones_the_page_and_the_menu_use() {
        assert_eq!((MENU_ID, QUIT_REQUESTED), ("quit", "quit-requested"));
        assert_eq!((QUIT_TEXT, QUIT_SHORTCUT), ("Quit SAW", "CmdOrCtrl+Q"));
    }
}
