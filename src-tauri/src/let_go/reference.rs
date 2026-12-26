use std::collections::BTreeSet;

pub(crate) type Change = u32;
pub(crate) type Changes = BTreeSet<Change>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Song {
    made: Changes,
    in_session: Changes,
    in_windows: Changes,
    saved: Changes,
    latest: Option<Change>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaving {
    Left,
    AskFirst,
}

impl Song {
    pub(crate) fn changed_in_the_session(mut self, change: Change) -> Song {
        self.made.insert(change);
        self.in_session.insert(change);
        self.latest = Some(change);
        self
    }

    pub(crate) fn knob_turned(mut self, change: Change) -> Song {
        self.made.insert(change);
        self.in_windows.insert(change);
        self
    }

    pub(crate) fn settled(mut self) -> Song {
        self.latest = self.in_windows.last().copied().or(self.latest);
        self.in_session.append(&mut self.in_windows);
        self
    }

    pub(crate) fn latest_in_the_session(&self) -> Option<Change> {
        self.latest
    }

    pub(crate) fn changed_by_an_outside_app(self, change: Change) -> Song {
        self.settled().changed_in_the_session(change)
    }

    pub(crate) fn saved(self) -> Song {
        let mut song = self.settled();
        song.saved.clone_from(&song.in_session);
        song
    }

    pub(crate) fn unsaved(&self) -> Changes {
        self.in_session.difference(&self.saved).copied().collect()
    }

    pub(crate) fn knobs_in_the_windows(&self) -> &Changes {
        &self.in_windows
    }

    pub(crate) fn noted_as_let_go(&self, dont_save: bool) -> Option<Changes> {
        dont_save.then(|| self.unsaved())
    }

    pub(crate) fn asked_in_its_own_alert(&self) -> Option<Changes> {
        Some(self.unsaved()).filter(|unsaved| !unsaved.is_empty())
    }

    pub(crate) fn checked(&self, let_go: Option<&Changes>) -> Leaving {
        let unsaved = self.unsaved();
        if unsaved.is_empty() || let_go == Some(&unsaved) { Leaving::Left } else { Leaving::AskFirst }
    }

    pub(crate) fn swapped(self, let_go: Option<&Changes>) -> (Song, Leaving) {
        let song = self.settled();
        let leaving = song.checked(let_go);
        (song, leaving)
    }

    pub(crate) fn dropped_unasked(&self, let_go: Option<&Changes>) -> Changes {
        let let_go = let_go.cloned().unwrap_or_default();
        self.made.iter().filter(|change| !self.saved.contains(change) && !let_go.contains(change)).copied().collect()
    }
}

mod tests {
    use super::*;

    fn changes(of: &[Change]) -> Changes {
        of.iter().copied().collect()
    }

    #[test]
    fn a_song_saved_as_it_is_is_left_and_drops_nothing() {
        let song = Song::default().changed_in_the_session(1).saved();

        assert_eq!(song.checked(None), Leaving::Left);
        assert!(song.dropped_unasked(None).is_empty());
    }

    #[test]
    fn unsaved_work_is_left_only_when_it_is_exactly_what_was_let_go() {
        let song = Song::default().changed_in_the_session(1);
        let let_go = song.noted_as_let_go(true);
        let later = song.clone().changed_in_the_session(2);

        assert_eq!(song.checked(let_go.as_ref()), Leaving::Left);
        assert_eq!(song.checked(None), Leaving::AskFirst);
        assert_eq!(later.checked(let_go.as_ref()), Leaving::AskFirst);
        assert_eq!(later.dropped_unasked(let_go.as_ref()), changes(&[2]));
    }

    #[test]
    fn a_knob_turned_reaches_the_session_only_once_settled_and_the_swap_settles_first() {
        let song = Song::default().changed_in_the_session(1);
        let let_go = song.noted_as_let_go(true);
        let turned = song.knob_turned(2);

        assert_eq!(turned.checked(let_go.as_ref()), Leaving::Left);
        assert_eq!(turned.knobs_in_the_windows(), &changes(&[2]));
        assert_eq!(turned.clone().swapped(let_go.as_ref()).1, Leaving::AskFirst);
        assert_eq!(turned.dropped_unasked(let_go.as_ref()), changes(&[2]));
    }

    #[test]
    fn an_outside_apps_edit_and_a_save_take_in_what_the_windows_hold() {
        let turned = Song::default().knob_turned(1);

        assert_eq!(turned.clone().changed_by_an_outside_app(2).unsaved(), changes(&[1, 2]));
        assert_eq!(turned.clone().changed_by_an_outside_app(2).latest_in_the_session(), Some(2));
        assert_eq!(turned.clone().latest_in_the_session(), None);
        assert_eq!(turned.clone().settled().latest_in_the_session(), Some(1));
        assert!(turned.saved().unsaved().is_empty());
    }

    #[test]
    fn its_own_alert_lets_go_only_what_it_said_would_be_lost() {
        assert_eq!(Song::default().asked_in_its_own_alert(), None);
        assert_eq!(Song::default().changed_in_the_session(1).asked_in_its_own_alert(), Some(changes(&[1])));
    }

    #[test]
    fn dont_save_lets_go_what_is_unsaved_then_and_nothing_without_it() {
        let song = Song::default().changed_in_the_session(1);

        assert_eq!(song.noted_as_let_go(true), Some(changes(&[1])));
        assert_eq!(song.noted_as_let_go(false), None);
    }
}
