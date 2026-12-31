use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use saw_core::Session;
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use crate::safe_answer::SafeAnswerFirst;

use crate::{AppState, ProjectView, held_through_a_panic, plugin_tracks};
use crate::leaving::{GIVE_UP_ON_THE_TAKE_AFTER, Wait, waiting_up_to};
use crate::let_go::LetGo;
use crate::recorder::{HandedOver, emit_handed_over, take_kept};
use crate::where_saved::WhereSaved;

#[cfg(target_os = "macos")]
mod macos;

const QUIT_REQUESTED: &str = "quit-requested";
const PAGE_MUST_SHOW_THE_PROMPT_WITHIN: Duration = Duration::from_secs(5);
const NOT_RESPONDING_TITLE: &str = "SAW\u{2019}s window is not responding";
const NOT_RESPONDING_MESSAGE: &str =
    "SAW asked its window about your unsaved changes, and it has not answered. If you quit now, changes since you last saved will be lost.";
const QUIT_ANYWAY: &str = "Quit Anyway";
const DONT_QUIT: &str = "Don\u{2019}t Quit";
const QUIT_ALERT: SafeAnswerFirst = SafeAnswerFirst { safe: DONT_QUIT, risky: QUIT_ANYWAY };

fn plugin_windows_settled(state: &AppState, tell: impl FnOnce(Option<ProjectView>)) {
    match plugin_tracks::windows_settled(state) {
        Ok(edited) => tell(edited),
        Err(error) => eprintln!("changes made in plugins' windows were not counted before quitting: {error}"),
    }
}

pub(crate) fn unsaved_once_the_take_is_kept(state: &AppState, wait: impl FnMut() -> Wait, show: impl FnMut(HandedOver)) -> bool {
    match take_kept(state, wait) {
        Ok(handed_over) => handed_over.into_iter().for_each(show),
        Err(error) => eprintln!("a take running was not kept before the quit check: {error}"),
    }
    has_unsaved_work_in(&state.session, &state.where_saved)
}

pub(crate) fn has_unsaved_work_in(session: &Mutex<Session>, where_saved: &Mutex<WhereSaved>) -> bool {
    has_unsaved_changes_in(session) || conversation_waiting_in(where_saved)
}

pub(crate) fn unsaved_work_never_let_go(state: &AppState, let_go: &LetGo) -> bool {
    has_unsaved_work_in(&state.session, &state.where_saved) && !let_go.is_all_that_stands_in(state)
}

fn has_unsaved_changes_in(session: &Mutex<Session>) -> bool {
    session.lock().is_ok_and(|session| session.has_unsaved_changes())
}

fn conversation_waiting_in(where_saved: &Mutex<WhereSaved>) -> bool {
    where_saved.lock().is_ok_and(|where_saved| where_saved.conversation_waiting())
}

fn unsaved_work_settled_in(state: &AppState, tell: impl FnOnce(Option<ProjectView>), show: impl FnMut(HandedOver)) -> bool {
    plugin_windows_settled(state, tell);
    unsaved_once_the_take_is_kept(state, waiting_up_to(GIVE_UP_ON_THE_TAKE_AFTER), show)
}

fn unsaved_work_now(app: &AppHandle) -> bool {
    unsaved_work_settled_in(&app.state::<AppState>(), |edited| plugin_tracks::tell_the_page(app, edited), |handed_over| emit_handed_over(app, handed_over))
}

pub(crate) fn quitting_needs_the_page_to_ask(state: &AppState, let_go: &LetGo, tell: impl FnOnce(Option<ProjectView>), show: impl FnMut(HandedOver)) -> bool {
    unsaved_work_settled_in(state, tell, show) && unsaved_work_never_let_go(state, let_go)
}

fn asked_before_quitting(app: &AppHandle) -> bool {
    let tell = |edited| plugin_tracks::tell_the_page(app, edited);
    quitting_needs_the_page_to_ask(&app.state::<AppState>(), &app.state::<LetGo>(), tell, |handed_over| emit_handed_over(app, handed_over)) && asked_the_page(app)
}

fn asked_the_page(app: &AppHandle) -> bool {
    let ask = stepped_in(prompt_state(app), prompt_asked);
    let asked = app.emit(QUIT_REQUESTED, ()).is_ok();
    if asked {
        ask_here_unless_the_prompt_shows(app, ask);
    }
    asked
}

fn ask_here_unless_the_prompt_shows(app: &AppHandle, ask: u64) {
    let app = app.clone();
    thread::spawn(move || {
        after_the_time_limit(|| thread::sleep(PAGE_MUST_SHOW_THE_PROMPT_WITHIN), prompt_state(&app), ask, || ask_whether_to_quit_anyway(&app, ask));
    });
}

fn after_the_time_limit(wait: impl FnOnce(), state: &Mutex<PromptAsked>, ask: u64, ask_here: impl FnOnce()) {
    wait();
    if stepped_in(state, |state| time_up(state, ask)) == WhenTimeIsUp::AskHere {
        ask_here();
    }
}

fn ask_whether_to_quit_anyway(app: &AppHandle, ask: u64) {
    let answering = app.clone();
    app.dialog()
        .message(NOT_RESPONDING_MESSAGE)
        .title(NOT_RESPONDING_TITLE)
        .kind(MessageDialogKind::Warning)
        .buttons(QUIT_ALERT.buttons())
        .show_with_result(move |answer| alert_answered_for(&answering, ask, QUIT_ALERT.risky_chosen(&answer)));
}

fn alert_answered_for(app: &AppHandle, ask: u64, quit_anyway: bool) {
    if let Some(answer) = stepped_in(prompt_state(app), |state| alert_answered(state, ask, quit_anyway)) {
        after_answer(app, answer);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MacosQuit {
    #[default]
    NotWaiting,
    Waiting,
}

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OnMacosRequest {
    KeepWaiting,
    AskThePage,
}

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToMacos {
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
pub(crate) fn on_macos_request(state: MacosQuit) -> OnMacosRequest {
    match state {
        MacosQuit::Waiting => OnMacosRequest::KeepWaiting,
        MacosQuit::NotWaiting => OnMacosRequest::AskThePage,
    }
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn after_asking_the_page(asked: bool) -> (MacosQuit, ToMacos) {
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PromptAsked {
    asked: u64,
    unseen: Option<u64>,
    alerted: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WhenTimeIsUp {
    AskHere,
    Nothing,
}

fn prompt_asked(state: PromptAsked) -> (PromptAsked, u64) {
    let ask = state.asked + 1;
    (PromptAsked { asked: ask, unseen: Some(ask), alerted: None }, ask)
}

fn prompt_shown(state: PromptAsked) -> (PromptAsked, ()) {
    (PromptAsked { unseen: None, ..state }, ())
}

fn page_answered(state: PromptAsked) -> (PromptAsked, ()) {
    (PromptAsked { unseen: None, alerted: None, ..state }, ())
}

fn time_up(state: PromptAsked, ask: u64) -> (PromptAsked, WhenTimeIsUp) {
    if state.unseen == Some(ask) {
        (PromptAsked { unseen: None, alerted: Some(ask), ..state }, WhenTimeIsUp::AskHere)
    } else {
        (state, WhenTimeIsUp::Nothing)
    }
}

fn alert_answered(state: PromptAsked, ask: u64, quit_anyway: bool) -> (PromptAsked, Option<Answer>) {
    if state.alerted != Some(ask) {
        return (state, None);
    }
    let answer = if quit_anyway { Answer::GoAhead } else { Answer::CallOff };
    (PromptAsked { alerted: None, ..state }, Some(answer))
}

#[derive(Default)]
pub(crate) struct MacosQuitState(Mutex<MacosQuit>);

#[derive(Default)]
pub(crate) struct QuitPromptState(Mutex<PromptAsked>);

fn prompt_state(app: &AppHandle) -> &Mutex<PromptAsked> {
    &app.state::<QuitPromptState>().inner().0
}

fn macos_quit(app: &AppHandle) -> MutexGuard<'_, MacosQuit> {
    held_through_a_panic(&app.state::<MacosQuitState>().inner().0)
}

fn stepped_in<S: Copy, T>(state: &Mutex<S>, step: impl FnOnce(S) -> (S, T)) -> T {
    let mut state = held_through_a_panic(state);
    let (next, out) = step(*state);
    *state = next;
    out
}

fn stepped<T>(app: &AppHandle, step: impl FnOnce(MacosQuit) -> (MacosQuit, T)) -> T {
    stepped_in(&app.state::<MacosQuitState>().inner().0, step)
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

fn page_answer(app: &AppHandle, answer: Answer) {
    stepped_in(prompt_state(app), page_answered);
    after_answer(app, answer);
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
    page_answer(&app, Answer::GoAhead);
}

#[tauri::command]
pub(crate) fn quit_if_saved(app: AppHandle) -> bool {
    go_ahead_unless(unsaved_work_now(&app), || page_answer(&app, Answer::GoAhead))
}

fn go_ahead_unless(unsaved: bool, go_ahead: impl FnOnce()) -> bool {
    if !unsaved {
        go_ahead();
    }
    !unsaved
}

#[tauri::command]
pub(crate) fn music_unsaved_now(state: tauri::State<'_, AppState>) -> bool {
    has_unsaved_changes_in(&state.session)
}

#[tauri::command]
pub(crate) fn call_off_quit(app: AppHandle) {
    page_answer(&app, Answer::CallOff);
}

#[tauri::command]
pub(crate) fn quit_prompt_shown(app: AppHandle) {
    stepped_in(prompt_state(&app), prompt_shown);
}

pub(crate) fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event
        && asked_before_quitting(window.app_handle())
    {
        api.prevent_close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri_plugin_dialog::MessageDialogButtons;
    use saw_core::{Command, Project};
    use std::path::PathBuf;
    use std::sync::Arc;

    #[test]
    fn the_not_responding_alert_has_dont_quit_as_the_return_key_and_only_quit_anyway_quits() {
        assert!(matches!(QUIT_ALERT.buttons(), MessageDialogButtons::OkCancelCustom(first, second) if first == "Don\u{2019}t Quit" && second == "Quit Anyway"));
    }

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
    fn a_quit_only_if_saved_goes_ahead_with_nothing_unsaved_and_says_so() {
        let mut went_ahead = 0;
        assert!(go_ahead_unless(false, || went_ahead += 1));
        assert_eq!(went_ahead, 1);
    }

    #[test]
    fn a_quit_only_if_saved_with_work_unsaved_does_not_go_ahead_and_says_so() {
        let mut went_ahead = 0;
        assert!(!go_ahead_unless(true, || went_ahead += 1));
        assert_eq!(went_ahead, 0);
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
    fn a_quit_whose_page_never_shows_its_prompt_is_asked_about_here_after_the_time_limit() {
        let (state, ask) = prompt_asked(PromptAsked::default());
        let state = Mutex::new(state);
        let mut asked_here = 0;
        after_the_time_limit(|| {}, &state, ask, || asked_here += 1);
        assert_eq!(asked_here, 1);
    }

    #[test]
    fn a_quit_whose_page_never_answers_ends_by_the_answer_given_here() {
        let (waiting, _) = after_asking_the_page(true);
        let alerted = |quit_anyway| {
            let (asked, ask) = prompt_asked(PromptAsked::default());
            let (alerted, when) = time_up(asked, ask);
            assert_eq!(when, WhenTimeIsUp::AskHere);
            alert_answered(alerted, ask, quit_anyway).1.map(|answer| answered(waiting, answer).1)
        };
        assert_eq!(alerted(true), Some(AfterAnswer::ReplyToMacos(true)));
        assert_eq!(alerted(false), Some(AfterAnswer::ReplyToMacos(false)));
    }

    #[test]
    fn the_alert_answered_after_the_page_answered_does_nothing() {
        let (asked, ask) = prompt_asked(PromptAsked::default());
        let (alerted, _) = time_up(asked, ask);
        let (page_said, ()) = page_answered(alerted);
        assert_eq!(alert_answered(page_said, ask, true).1, None);
        assert_eq!(alert_answered(page_said, ask, false).1, None);
    }

    #[test]
    fn the_alert_is_answered_once() {
        let (asked, ask) = prompt_asked(PromptAsked::default());
        let (alerted, _) = time_up(asked, ask);
        let (after, answer) = alert_answered(alerted, ask, false);
        assert_eq!(answer, Some(Answer::CallOff));
        assert_eq!(alert_answered(after, ask, true).1, None);
    }

    #[test]
    fn an_earlier_quits_alert_does_not_answer_a_later_quit() {
        let (asked, earlier) = prompt_asked(PromptAsked::default());
        let (alerted, _) = time_up(asked, earlier);
        let (later_asked, later) = prompt_asked(alerted);
        assert_eq!(alert_answered(later_asked, earlier, true).1, None);
        let (later_alerted, _) = time_up(later_asked, later);
        assert_eq!(alert_answered(later_alerted, later, true).1, Some(Answer::GoAhead));
    }

    #[test]
    fn the_page_showing_its_prompt_late_leaves_the_alert_able_to_answer() {
        let (asked, ask) = prompt_asked(PromptAsked::default());
        let (alerted, _) = time_up(asked, ask);
        let (shown, ()) = prompt_shown(alerted);
        assert_eq!(alert_answered(shown, ask, true).1, Some(Answer::GoAhead));
    }

    #[test]
    fn a_page_that_shows_its_prompt_in_time_is_left_to_answer_with_nothing_asked_here() {
        let (asked, ask) = prompt_asked(PromptAsked::default());
        let (shown, ()) = prompt_shown(asked);
        let state = Mutex::new(shown);
        let mut asked_here = 0;
        after_the_time_limit(|| {}, &state, ask, || asked_here += 1);
        assert_eq!(asked_here, 0);
    }

    #[test]
    fn the_time_limit_asks_here_once_for_its_ask() {
        let (asked, ask) = prompt_asked(PromptAsked::default());
        let (after, when) = time_up(asked, ask);
        assert_eq!(when, WhenTimeIsUp::AskHere);
        assert_eq!(time_up(after, ask).1, WhenTimeIsUp::Nothing);
    }

    #[test]
    fn an_earlier_quits_time_limit_asks_nothing_about_a_later_one() {
        let (first, earlier) = prompt_asked(PromptAsked::default());
        let (shown, ()) = prompt_shown(first);
        let (second, later) = prompt_asked(shown);
        assert_ne!(earlier, later);
        let (second, when) = time_up(second, earlier);
        assert_eq!(when, WhenTimeIsUp::Nothing);
        assert_eq!(time_up(second, later).1, WhenTimeIsUp::AskHere);
    }

    #[test]
    fn the_quit_event_is_the_one_the_page_listens_for() {
        assert_eq!(QUIT_REQUESTED, "quit-requested");
    }
}
