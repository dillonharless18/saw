use std::sync::{Mutex, MutexGuard, PoisonError};

use saw_core::Session;
use tauri::menu::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent, Wry};

use crate::AppState;
use crate::where_saved::WhereSaved;

#[cfg(target_os = "macos")]
mod macos;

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
    plugin_windows_settled(app);
    has_unsaved_work(app) && app.emit(QUIT_REQUESTED, ()).is_ok()
}

pub(crate) fn quit_or_ask(app: &AppHandle) {
    if !asked_before_quitting(app) {
        app.exit(0);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MacosQuit {
    #[default]
    NotWaiting,
    Waiting,
}

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnMacosRequest {
    KeepWaiting,
    AskThePage,
}

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToMacos {
    QuitNow,
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    GoAhead,
    CallOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterAnswer {
    ReplyToMacos(bool),
    Exit,
    Nothing,
}

#[cfg(any(target_os = "macos", test))]
fn on_macos_request(state: MacosQuit) -> OnMacosRequest {
    match state {
        MacosQuit::Waiting => OnMacosRequest::KeepWaiting,
        MacosQuit::NotWaiting => OnMacosRequest::AskThePage,
    }
}

#[cfg(any(target_os = "macos", test))]
fn after_asking_the_page(asked: bool) -> (MacosQuit, ToMacos) {
    if asked {
        (MacosQuit::Waiting, ToMacos::Later)
    } else {
        (MacosQuit::NotWaiting, ToMacos::QuitNow)
    }
}

#[cfg(any(target_os = "macos", test))]
fn comes_forward(to_macos: ToMacos) -> bool {
    to_macos == ToMacos::Later
}

fn answered(state: MacosQuit, answer: Answer) -> (MacosQuit, AfterAnswer) {
    let after = match (state, answer) {
        (MacosQuit::Waiting, Answer::GoAhead) => AfterAnswer::ReplyToMacos(true),
        (MacosQuit::Waiting, Answer::CallOff) => AfterAnswer::ReplyToMacos(false),
        (MacosQuit::NotWaiting, Answer::GoAhead) => AfterAnswer::Exit,
        (MacosQuit::NotWaiting, Answer::CallOff) => AfterAnswer::Nothing,
    };
    (MacosQuit::NotWaiting, after)
}

#[derive(Default)]
pub(crate) struct MacosQuitState(Mutex<MacosQuit>);

fn macos_quit(app: &AppHandle) -> MutexGuard<'_, MacosQuit> {
    app.state::<MacosQuitState>().inner().0.lock().unwrap_or_else(PoisonError::into_inner)
}

fn stepped<T>(app: &AppHandle, step: impl FnOnce(MacosQuit) -> (MacosQuit, T)) -> T {
    let mut state = macos_quit(app);
    let (next, out) = step(*state);
    *state = next;
    out
}

#[cfg(target_os = "macos")]
fn macos_asked(app: &AppHandle) -> ToMacos {
    let waiting = *macos_quit(app);
    match on_macos_request(waiting) {
        OnMacosRequest::KeepWaiting => ToMacos::Later,
        OnMacosRequest::AskThePage => {
            let asked = asked_before_quitting(app);
            stepped(app, |_| after_asking_the_page(asked))
        }
    }
}

pub(crate) fn answer_macos_quit_requests(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    macos::answer_quit_requests(app);
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

fn after_answer(app: &AppHandle, answer: Answer) {
    match stepped(app, |state| answered(state, answer)) {
        AfterAnswer::ReplyToMacos(go_ahead) => reply_to_macos(app, go_ahead),
        AfterAnswer::Exit => app.exit(0),
        AfterAnswer::Nothing => {}
    }
}

#[cfg(target_os = "macos")]
use macos::reply as reply_to_macos;

#[cfg(not(target_os = "macos"))]
fn reply_to_macos(_: &AppHandle, _: bool) {}

#[tauri::command]
pub(crate) fn quit(app: AppHandle) {
    after_answer(&app, Answer::GoAhead);
}

#[tauri::command]
pub(crate) fn call_off_quit(app: AppHandle) {
    after_answer(&app, Answer::CallOff);
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event
        && asked_before_quitting(window.app_handle())
    {
        api.prevent_close();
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
    fn macos_asking_to_quit_asks_the_page_when_nothing_is_waiting() {
        assert_eq!(on_macos_request(MacosQuit::NotWaiting), OnMacosRequest::AskThePage);
    }

    #[test]
    fn unsaved_work_the_page_was_asked_about_tells_macos_later_and_waits() {
        assert_eq!(after_asking_the_page(true), (MacosQuit::Waiting, ToMacos::Later));
    }

    #[test]
    fn nothing_unsaved_so_nothing_asked_quits_now() {
        assert_eq!(after_asking_the_page(false), (MacosQuit::NotWaiting, ToMacos::QuitNow));
    }

    #[test]
    fn macos_asking_again_while_it_waits_asks_the_page_nothing_new() {
        assert_eq!(on_macos_request(MacosQuit::Waiting), OnMacosRequest::KeepWaiting);
    }

    #[test]
    fn an_answer_while_macos_waits_is_its_one_reply() {
        assert_eq!(answered(MacosQuit::Waiting, Answer::GoAhead), (MacosQuit::NotWaiting, AfterAnswer::ReplyToMacos(true)));
        assert_eq!(answered(MacosQuit::Waiting, Answer::CallOff), (MacosQuit::NotWaiting, AfterAnswer::ReplyToMacos(false)));
    }

    #[test]
    fn a_second_answer_does_not_reply_to_macos_again() {
        let (state, _) = answered(MacosQuit::Waiting, Answer::CallOff);
        assert_eq!(answered(state, Answer::CallOff), (MacosQuit::NotWaiting, AfterAnswer::Nothing));
        assert_eq!(answered(state, Answer::GoAhead), (MacosQuit::NotWaiting, AfterAnswer::Exit));
    }

    #[test]
    fn with_no_macos_request_waiting_going_ahead_exits_and_calling_off_does_nothing() {
        assert_eq!(answered(MacosQuit::NotWaiting, Answer::GoAhead), (MacosQuit::NotWaiting, AfterAnswer::Exit));
        assert_eq!(answered(MacosQuit::NotWaiting, Answer::CallOff), (MacosQuit::NotWaiting, AfterAnswer::Nothing));
    }

    #[test]
    fn a_quit_that_asks_brings_the_window_forward_and_one_that_asks_nothing_brings_nothing_forward() {
        assert!(comes_forward(ToMacos::Later));
        assert!(!comes_forward(ToMacos::QuitNow));
    }

    #[test]
    fn a_second_log_out_while_the_prompt_is_up_asks_nothing_new_and_the_late_answer_is_the_one_reply() {
        assert_eq!(on_macos_request(MacosQuit::NotWaiting), OnMacosRequest::AskThePage);
        let (waiting, to_macos) = after_asking_the_page(true);
        assert_eq!(to_macos, ToMacos::Later);

        assert_eq!(on_macos_request(waiting), OnMacosRequest::KeepWaiting);
        assert!(comes_forward(ToMacos::Later));

        let (after_save, reply) = answered(waiting, Answer::GoAhead);
        assert_eq!(reply, AfterAnswer::ReplyToMacos(true));
        assert_eq!(answered(after_save, Answer::CallOff), (MacosQuit::NotWaiting, AfterAnswer::Nothing));
        assert_eq!(answered(after_save, Answer::GoAhead), (MacosQuit::NotWaiting, AfterAnswer::Exit));
    }

    #[test]
    fn saw_does_not_let_macos_end_it_at_log_out_without_asking() {
        let info = include_str!("../Info.plist");
        assert!(!info.contains("NSSupportsSuddenTermination"));
        assert!(!info.contains("NSSupportsAutomaticTermination"));
    }

    #[test]
    fn the_quit_item_and_the_event_are_the_ones_the_page_and_the_menu_use() {
        assert_eq!((MENU_ID, QUIT_REQUESTED), ("quit", "quit-requested"));
        assert_eq!((QUIT_TEXT, QUIT_SHORTCUT), ("Quit SAW", "CmdOrCtrl+Q"));
    }
}
