use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, PoisonError};

use saw_core::{SavePoint, Session};

use crate::AppState;
use crate::where_saved::WhereSaved;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Work {
    opened: u64,
    music: SavePoint,
    conversation_waiting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    work: Work,
}

impl Standing {
    pub(crate) fn held(opened: u64, session: &Session, where_saved: &WhereSaved) -> Standing {
        Standing { work: Work { opened, music: session.change_point(), conversation_waiting: where_saved.conversation_waiting() } }
    }
}

pub(crate) fn whatever_stands(_: &Standing) -> Result<(), String> {
    Ok(())
}

fn work_as_it_stands(state: &AppState) -> Option<Work> {
    let session = state.session.lock().ok()?;
    let where_saved = state.where_saved.lock().ok()?;
    Some(Standing::held(state.opened.load(Ordering::SeqCst), &session, &where_saved).work)
}

fn let_go_by_the_page(state: &AppState, unsaved_let_go: bool) -> Option<Work> {
    unsaved_let_go.then(|| work_as_it_stands(state)).flatten()
}

fn only_what_was_let_go(let_go: Option<Work>, stands: Option<Work>) -> bool {
    let_go.is_some() && let_go == stands
}

#[derive(Default)]
pub(crate) struct LetGo(Mutex<Option<Work>>);

struct UntilTheOpenEnds<'a>(&'a LetGo);

impl Drop for UntilTheOpenEnds<'_> {
    fn drop(&mut self) {
        *self.0.kept() = None;
    }
}

impl LetGo {
    pub(crate) fn through_an_open<T>(
        &self,
        state: &AppState,
        unsaved_let_go: bool,
        choose: impl FnOnce() -> Option<PathBuf>,
        open: impl FnOnce(&Path) -> T,
    ) -> Option<(PathBuf, T)> {
        let let_go_before_the_panel = let_go_by_the_page(state, unsaved_let_go);
        let folder = choose()?;
        let opened = self.while_opening(let_go_before_the_panel, || open(&folder));
        Some((folder, opened))
    }

    fn while_opening<T>(&self, let_go: Option<Work>, open: impl FnOnce() -> T) -> T {
        *self.kept() = let_go;
        let _until_the_open_ends = UntilTheOpenEnds(self);
        open()
    }

    pub(crate) fn is_all_that_stands_in(&self, state: &AppState) -> bool {
        let let_go = *self.kept();
        only_what_was_let_go(let_go, work_as_it_stands(state))
    }

    fn kept(&self) -> MutexGuard<'_, Option<Work>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use saw_core::{Command, Project};

    use super::*;
    use crate::testing::app_state_on_an_engine;

    const RATE: u32 = 48_000;
    const TEMPO_LET_GO: f64 = 97.0;

    fn an_edited_song() -> AppState {
        let mut session = Session::new(Project::demo());
        session.edit(vec![Command::SetTempo { bpm: TEMPO_LET_GO }]).unwrap();
        app_state_on_an_engine(session, RATE).0
    }

    #[test]
    fn nothing_is_let_go_unless_the_page_says_the_user_chose_dont_save() {
        let state = an_edited_song();
        assert_eq!(let_go_by_the_page(&state, false), None);
        assert!(let_go_by_the_page(&state, true).is_some());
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
        let noted = let_go_by_the_page(&state, true);
        assert!(!let_go.is_all_that_stands_in(&state));

        let during = let_go.while_opening(noted, || let_go.is_all_that_stands_in(&state));

        assert!(during);
        assert!(!let_go.is_all_that_stands_in(&state));
    }

    #[test]
    fn an_open_that_panics_still_stops_holding_what_was_let_go() {
        let state = an_edited_song();
        let let_go = LetGo::default();
        let noted = let_go_by_the_page(&state, true);

        let panicked = catch_unwind(AssertUnwindSafe(|| let_go.while_opening(noted, || panic!("the open panics"))));

        assert!(panicked.is_err());
        assert!(!let_go.is_all_that_stands_in(&state));
    }

    #[test]
    fn a_conversation_that_starts_waiting_after_dont_save_was_not_let_go() {
        let state = an_edited_song();
        let let_go = LetGo::default();
        let noted = let_go_by_the_page(&state, true);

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
        let noted = let_go_by_the_page(&state, true);
        let poisoned = catch_unwind(AssertUnwindSafe(|| {
            let _held = state.session.lock().unwrap();
            panic!("poison the session's lock");
        }));
        assert!(poisoned.is_err());

        assert!(!let_go.while_opening(noted, || let_go.is_all_that_stands_in(&state)));
    }
}
