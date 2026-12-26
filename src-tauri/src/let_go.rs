use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, PoisonError};

use saw_core::{SavePoint, Session};
use serde::Serialize;

use crate::leaving::settled_to_leave_showing;
use crate::recorder::HandedOver;
use crate::where_saved::WhereSaved;
use crate::{AppState, ProjectView, lock, session_taken_now};

#[cfg(test)]
pub(crate) mod reference;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Work {
    opened: u64,
    music: SavePoint,
    conversation_waiting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    work: Work,
    unsaved: bool,
}

impl Standing {
    pub(crate) fn held(opened: u64, session: &Session, where_saved: &WhereSaved) -> Standing {
        let conversation_waiting = where_saved.conversation_waiting();
        Standing {
            work: Work { opened, music: session.change_point(), conversation_waiting },
            unsaved: session.has_unsaved_changes() || conversation_waiting,
        }
    }

    fn held_now(state: &AppState) -> Result<Standing, String> {
        let session = lock(&state.session, "session")?;
        let where_saved = lock(&state.where_saved, "where saved")?;
        Ok(Standing::held(state.opened.load(Ordering::SeqCst), &session, &where_saved))
    }
}

pub(crate) fn whatever_stands(_: &Standing) -> Result<(), String> {
    Ok(())
}

#[derive(Debug, PartialEq)]
pub(crate) enum NotLeft {
    AskFirst,
    Because(String),
}

impl From<String> for NotLeft {
    fn from(why: String) -> Self {
        NotLeft::Because(why)
    }
}

#[derive(Serialize)]
#[serde(untagged)]
#[expect(clippy::large_enum_variant, reason = "made once per open or new project and dropped once returned to the page, so boxing the project view would only add an allocation")]
pub(crate) enum OrAskFirst<T> {
    Left(T),
    AskFirst {
        #[serde(rename = "askFirst")]
        about: ProjectView,
    },
}

pub(crate) fn left_or_asking_first<T>(state: &AppState, left: Result<T, NotLeft>) -> Result<OrAskFirst<T>, String> {
    match left {
        Ok(left) => Ok(OrAskFirst::Left(left)),
        Err(NotLeft::AskFirst) => Ok(OrAskFirst::AskFirst { about: ProjectView::of(&*session_taken_now(&state.session)?) }),
        Err(NotLeft::Because(why)) => Err(why),
    }
}

fn drops_only_what_was_let_go(let_go: Option<Work>, standing: &Standing) -> bool {
    !standing.unsaved || let_go == Some(standing.work)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LetGoByThePage(Option<Work>);

impl LetGoByThePage {
    fn noted(state: &AppState, unsaved_let_go: bool) -> LetGoByThePage {
        LetGoByThePage(unsaved_let_go.then(|| work_as_it_stands(state)).flatten())
    }

    pub(crate) fn or_ask_first(self, standing: &Standing) -> Result<(), NotLeft> {
        if drops_only_what_was_let_go(self.0, standing) { Ok(()) } else { Err(NotLeft::AskFirst) }
    }

    fn once_settled<T>(self, state: &AppState, settle: impl FnOnce() -> Result<(), String>, leave: impl FnOnce(LetGoByThePage) -> Result<T, NotLeft>) -> Result<T, NotLeft> {
        settle()?;
        self.or_ask_first(&Standing::held_now(state)?)?;
        leave(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AskedInItsOwnAlert(Standing);

impl AskedInItsOwnAlert {
    pub(crate) fn noted(state: &AppState) -> Result<AskedInItsOwnAlert, String> {
        Standing::held_now(state).map(AskedInItsOwnAlert)
    }

    pub(crate) fn unsaved(self) -> bool {
        self.0.unsaved
    }

    pub(crate) fn or_ask_again(self, standing: &Standing) -> Result<(), NotLeft> {
        LetGoByThePage(self.0.unsaved.then_some(self.0.work)).or_ask_first(standing)
    }
}

fn work_as_it_stands(state: &AppState) -> Option<Work> {
    Standing::held_now(state).ok().map(|standing| standing.work)
}

fn only_what_was_let_go(let_go: Option<Work>, stands: Option<Work>) -> bool {
    let_go.is_some() && let_go == stands
}

pub(crate) type Leave<'a> = &'a dyn Fn(&Standing) -> Result<(), NotLeft>;

#[derive(Default)]
pub(crate) struct LetGo {
    while_opening: Mutex<Option<Work>>,
    before_the_new_dialog: Mutex<Option<Work>>,
    folder_asked_about: Mutex<Option<PathBuf>>,
}

struct UntilTheOpenEnds<'a>(&'a LetGo);

impl Drop for UntilTheOpenEnds<'_> {
    fn drop(&mut self) {
        *kept(&self.0.while_opening) = None;
    }
}

fn kept<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl LetGo {
    pub(crate) fn through_an_open<T>(
        &self,
        state: &AppState,
        unsaved_let_go: bool,
        choose: impl FnOnce() -> Option<PathBuf>,
        settle: impl FnOnce() -> Result<(), String>,
        open: impl FnOnce(&Path, LetGoByThePage) -> Result<T, NotLeft>,
    ) -> Option<(PathBuf, Result<T, NotLeft>)> {
        let before_the_panel = LetGoByThePage::noted(state, unsaved_let_go);
        let folder = choose()?;
        let opened = self.while_opening(before_the_panel.0, || before_the_panel.once_settled(state, settle, |let_go| open(&folder, let_go)));
        if matches!(opened, Err(NotLeft::AskFirst)) {
            *kept(&self.folder_asked_about) = Some(folder.clone());
        }
        Some((folder, opened))
    }

    pub(crate) fn opening_once_settled<T>(
        &self,
        state: &AppState,
        unsaved_let_go: bool,
        choose: impl FnOnce() -> Option<PathBuf>,
        show: impl FnMut(HandedOver),
        open: impl FnOnce(&Path, Leave<'_>) -> Result<T, NotLeft>,
    ) -> Option<(PathBuf, Result<T, NotLeft>)> {
        let settle = || settled_to_leave_showing(state, show);
        self.through_an_open(state, unsaved_let_go, choose, settle, |folder, let_go_by_the_page| open(folder, &|standing| let_go_by_the_page.or_ask_first(standing)))
    }

    fn while_opening<T>(&self, let_go: Option<Work>, open: impl FnOnce() -> T) -> T {
        *kept(&self.while_opening) = let_go;
        let _until_the_open_ends = UntilTheOpenEnds(self);
        open()
    }

    pub(crate) fn is_all_that_stands_in(&self, state: &AppState) -> bool {
        let let_go = *kept(&self.while_opening);
        only_what_was_let_go(let_go, work_as_it_stands(state))
    }

    pub(crate) fn take_the_folder_asked_about(&self) -> Option<PathBuf> {
        kept(&self.folder_asked_about).take()
    }

    pub(crate) fn note_before_the_new_dialog(&self, state: &AppState, unsaved_let_go: bool) {
        *kept(&self.before_the_new_dialog) = LetGoByThePage::noted(state, unsaved_let_go).0;
    }

    pub(crate) fn through_a_new<T>(&self, state: &AppState, settle: impl FnOnce() -> Result<(), String>, make: impl FnOnce(LetGoByThePage) -> Result<T, NotLeft>) -> Result<T, NotLeft> {
        let before_the_dialog = LetGoByThePage(*kept(&self.before_the_new_dialog));
        before_the_dialog.once_settled(state, settle, make)
    }

    pub(crate) fn making_new_once_settled<T>(&self, state: &AppState, show: impl FnMut(HandedOver), make: impl FnOnce(Leave<'_>) -> Result<T, NotLeft>) -> Result<T, NotLeft> {
        self.through_a_new(state, || settled_to_leave_showing(state, show), |let_go_by_the_page| make(&|standing| let_go_by_the_page.or_ask_first(standing)))
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use saw_core::{Command, Project};

    use super::*;
    use crate::testing::{app_state_on_an_engine, page_json};

    const RATE: u32 = 48_000;
    const TEMPO_LET_GO: f64 = 97.0;

    fn an_edited_song() -> AppState {
        let mut session = Session::new(Project::demo());
        session.edit(vec![Command::SetTempo { bpm: TEMPO_LET_GO }]).unwrap();
        app_state_on_an_engine(session, RATE).0
    }

    fn a_song_saved_as_it_is() -> AppState {
        app_state_on_an_engine(Session::new(Project::demo()), RATE).0
    }

    fn stands(state: &AppState) -> Standing {
        Standing::held_now(state).unwrap()
    }

    #[test]
    fn a_song_with_nothing_unsaved_is_left_whatever_the_page_let_go() {
        let saved = a_song_saved_as_it_is();
        let let_go_elsewhere = LetGoByThePage::noted(&an_edited_song(), true);

        assert_eq!(LetGoByThePage::noted(&saved, false).or_ask_first(&stands(&saved)), Ok(()));
        assert_eq!(let_go_elsewhere.or_ask_first(&stands(&saved)), Ok(()));
    }

    #[test]
    fn unsaved_work_is_left_only_when_it_is_exactly_what_the_page_let_go() {
        let state = an_edited_song();
        let let_go = LetGoByThePage::noted(&state, true);
        let never_asked = LetGoByThePage::noted(&state, false);

        assert_eq!(let_go.or_ask_first(&stands(&state)), Ok(()));
        assert_eq!(never_asked.or_ask_first(&stands(&state)), Err(NotLeft::AskFirst));

        state.session.lock().unwrap().edit(vec![Command::SetTempo { bpm: TEMPO_LET_GO + 1.0 }]).unwrap();

        assert_eq!(let_go.or_ask_first(&stands(&state)), Err(NotLeft::AskFirst));
    }

    #[test]
    fn a_conversation_that_starts_waiting_after_dont_save_is_asked_about() {
        let state = an_edited_song();
        let let_go = LetGoByThePage::noted(&state, true);

        *state.where_saved.lock().unwrap() = WhereSaved::NotYetWithAConversationWaiting;

        assert_eq!(let_go.or_ask_first(&stands(&state)), Err(NotLeft::AskFirst));
    }

    #[test]
    fn a_conversation_waiting_in_a_song_never_edited_is_unsaved_work_to_ask_about() {
        let state = a_song_saved_as_it_is();
        *state.where_saved.lock().unwrap() = WhereSaved::NotYetWithAConversationWaiting;

        assert_eq!(LetGoByThePage::noted(&state, false).or_ask_first(&stands(&state)), Err(NotLeft::AskFirst));
        assert_eq!(LetGoByThePage::noted(&state, true).or_ask_first(&stands(&state)), Ok(()));
    }

    #[test]
    fn what_stands_as_its_alert_asked_is_left_by_revert() {
        let saved = a_song_saved_as_it_is();
        let edited = an_edited_song();

        assert_eq!(AskedInItsOwnAlert::noted(&saved).unwrap().or_ask_again(&stands(&saved)), Ok(()));
        assert_eq!(AskedInItsOwnAlert::noted(&edited).unwrap().or_ask_again(&stands(&edited)), Ok(()));
    }

    #[test]
    fn a_change_after_reverts_alert_asked_is_asked_about_again() {
        let saved = a_song_saved_as_it_is();
        let edited = an_edited_song();
        let asked_with_nothing_unsaved = AskedInItsOwnAlert::noted(&saved).unwrap();
        let asked_with_unsaved_work = AskedInItsOwnAlert::noted(&edited).unwrap();

        saved.session.lock().unwrap().edit(vec![Command::SetTempo { bpm: TEMPO_LET_GO }]).unwrap();
        edited.session.lock().unwrap().edit(vec![Command::SetTempo { bpm: TEMPO_LET_GO + 1.0 }]).unwrap();

        assert_eq!(asked_with_nothing_unsaved.or_ask_again(&stands(&saved)), Err(NotLeft::AskFirst));
        assert_eq!(asked_with_unsaved_work.or_ask_again(&stands(&edited)), Err(NotLeft::AskFirst));
    }

    #[test]
    fn work_changed_then_saved_while_reverts_alert_is_up_is_left() {
        let state = an_edited_song();
        let asked = AskedInItsOwnAlert::noted(&state).unwrap();

        let mut session = state.session.lock().unwrap();
        session.edit(vec![Command::SetTempo { bpm: TEMPO_LET_GO + 1.0 }]).unwrap();
        let saved_now = session.change_point();
        session.mark_saved(saved_now);
        drop(session);

        assert_eq!(asked.or_ask_again(&stands(&state)), Ok(()));
    }

    #[test]
    fn a_conversation_that_starts_waiting_while_reverts_alert_is_up_is_asked_about_again() {
        let saved = a_song_saved_as_it_is();
        let edited = an_edited_song();
        let asked_with_nothing_unsaved = AskedInItsOwnAlert::noted(&saved).unwrap();
        let asked_with_unsaved_work = AskedInItsOwnAlert::noted(&edited).unwrap();

        *saved.where_saved.lock().unwrap() = WhereSaved::NotYetWithAConversationWaiting;
        *edited.where_saved.lock().unwrap() = WhereSaved::NotYetWithAConversationWaiting;

        assert_eq!(asked_with_nothing_unsaved.or_ask_again(&stands(&saved)), Err(NotLeft::AskFirst));
        assert_eq!(asked_with_unsaved_work.or_ask_again(&stands(&edited)), Err(NotLeft::AskFirst));
    }

    #[test]
    fn reverts_alert_says_whether_unsaved_work_would_be_lost() {
        assert!(!AskedInItsOwnAlert::noted(&a_song_saved_as_it_is()).unwrap().unsaved());
        assert!(AskedInItsOwnAlert::noted(&an_edited_song()).unwrap().unsaved());
    }

    #[test]
    fn the_page_is_answered_with_what_was_left_for_or_with_the_song_to_ask_about() {
        let state = an_edited_song();

        let left = page_json(left_or_asking_first(&state, Ok("the song opened")).unwrap());
        let ask_first = page_json(left_or_asking_first::<&str>(&state, Err(NotLeft::AskFirst)).unwrap());
        let failed = left_or_asking_first::<&str>(&state, Err(NotLeft::Because("it broke".to_string()))).map(|_| ());

        assert_eq!(left, "the song opened");
        assert_eq!(ask_first["askFirst"]["tempoBpm"], TEMPO_LET_GO);
        assert_eq!(ask_first["askFirst"]["unsaved"], true);
        assert_eq!(ask_first.as_object().unwrap().len(), 1);
        assert_eq!(failed, Err("it broke".to_string()));
    }

    #[test]
    fn nothing_is_let_go_unless_the_page_says_the_user_chose_dont_save() {
        let state = an_edited_song();
        assert_eq!(LetGoByThePage::noted(&state, false).0, None);
        assert!(LetGoByThePage::noted(&state, true).0.is_some());
    }

    #[test]
    fn with_nothing_let_go_nothing_that_stands_was_let_go() {
        let stands = work_as_it_stands(&an_edited_song());
        assert!(stands.is_some());
        assert!(!only_what_was_let_go(None, stands));
        assert!(!only_what_was_let_go(None, None));
    }

    #[test]
    fn what_was_let_go_is_all_that_stands_only_while_an_open_holds_it() {
        let state = an_edited_song();
        let let_go = LetGo::default();
        let noted = LetGoByThePage::noted(&state, true).0;
        assert!(!let_go.is_all_that_stands_in(&state));

        let during = let_go.while_opening(noted, || let_go.is_all_that_stands_in(&state));

        assert!(during);
        assert!(!let_go.is_all_that_stands_in(&state));
    }

    #[test]
    fn an_open_that_panics_still_stops_holding_what_was_let_go() {
        let state = an_edited_song();
        let let_go = LetGo::default();
        let noted = LetGoByThePage::noted(&state, true).0;

        let panicked = catch_unwind(AssertUnwindSafe(|| let_go.while_opening(noted, || panic!("the open panics"))));

        assert!(panicked.is_err());
        assert!(!let_go.is_all_that_stands_in(&state));
    }

    #[test]
    fn a_conversation_that_starts_waiting_after_dont_save_was_not_let_go() {
        let state = an_edited_song();
        let let_go = LetGo::default();
        let noted = LetGoByThePage::noted(&state, true).0;

        let during = let_go.while_opening(noted, || {
            *state.where_saved.lock().unwrap() = WhereSaved::NotYetWithAConversationWaiting;
            let_go.is_all_that_stands_in(&state)
        });

        assert!(!during);
    }

    #[test]
    fn a_song_whose_lock_is_poisoned_has_nothing_let_go() {
        let state = an_edited_song();
        let let_go = LetGo::default();
        let noted = LetGoByThePage::noted(&state, true).0;
        let poisoned = catch_unwind(AssertUnwindSafe(|| {
            let _held = state.session.lock().unwrap();
            panic!("poison the session's lock");
        }));
        assert!(poisoned.is_err());

        assert!(!let_go.while_opening(noted, || let_go.is_all_that_stands_in(&state)));
    }
}
