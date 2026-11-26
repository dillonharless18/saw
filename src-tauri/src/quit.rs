//! Quitting, and asking first when quitting would lose work.
//!
//! Every way to quit comes through here: the app menu's Quit, closing the
//! window, and the UI's own `quit` command. The UI shows the prompt; this
//! module decides whether there is one to show.

use tauri::menu::{Menu, MenuItem, MenuItemKind};
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent, Wry};

use crate::AppState;

/// The event that asks the UI to prompt about unsaved changes before the app quits.
const QUIT_REQUESTED: &str = "quit-requested";
/// The id of the app menu's own Quit item.
pub(crate) const MENU_ID: &str = "quit";

/// Whether quitting now would lose work. If the session cannot be read, nothing can be saved anyway.
fn has_unsaved_changes(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .session
        .lock()
        .is_ok_and(|session| session.has_unsaved_changes())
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

/// Closing the window asks first too, since closing the only window quits the app.
pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        if asked_before_quitting(window.app_handle()) {
            api.prevent_close();
        }
    }
}

/// Replace the app menu's stock Quit with our own, so ⌘Q asks first. The stock
/// Quit calls macOS's `terminate:` directly, which nothing can stop, so it
/// would quit past the unsaved-changes prompt.
pub(crate) fn use_own_quit_item(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    // The app menu is the first, and Quit its last item.
    let mut replaced = false;
    if let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() {
        if let Some(MenuItemKind::Predefined(stock_quit)) = app_menu.items()?.into_iter().last() {
            app_menu.remove(&stock_quit)?;
            let quit = MenuItem::with_id(app, MENU_ID, "Quit SAW", true, Some("CmdOrCtrl+Q"))?;
            app_menu.append(&quit)?;
            replaced = true;
        }
    }
    if !replaced {
        // A Tauri upgrade changed the stock menu's shape: say so, since it only shows as lost work.
        eprintln!("warning: the Quit menu item was not replaced; ⌘Q will not ask about unsaved changes");
    }
    Ok(())
}
