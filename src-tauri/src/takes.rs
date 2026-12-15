use saw_core::TrackId;
use saw_engine::PlayNumber;

use crate::humming::TakeByVoice;

pub(crate) struct Takes<V = TakeByVoice> {
    current: Option<PlayNumber>,
    set_aside: Vec<SetAside<V>>,
}

impl<V> Default for Takes<V> {
    fn default() -> Self {
        Self { current: None, set_aside: Vec::new() }
    }
}

struct SetAside<V> {
    take: PlayNumber,
    track: TrackId,
    by_voice: Option<Box<V>>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TakeEnded<V = TakeByVoice> {
    Current,
    SetAside { track: TrackId, by_voice: Option<Box<V>> },
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PassJoins {
    Current,
    Onto(TrackId),
    Nowhere,
}

impl<V> Takes<V> {
    pub(crate) fn current(&self) -> Option<PlayNumber> {
        self.current
    }

    pub(crate) fn none_waiting(&self) -> bool {
        self.current.is_none() && self.set_aside.is_empty()
    }

    pub(crate) fn began(&mut self, take: PlayNumber) {
        self.current = Some(take);
    }

    pub(crate) fn set_aside(&mut self, track: TrackId, by_voice: Option<V>) {
        if let Some(take) = self.current.take() {
            self.set_aside.push(SetAside { take, track, by_voice: by_voice.map(Box::new) });
        }
    }

    pub(crate) fn ended(&mut self, take: PlayNumber) -> TakeEnded<V> {
        self.set_aside.retain(|older| older.take >= take);
        if self.current == Some(take) {
            self.current = None;
            return TakeEnded::Current;
        }
        match self.set_aside.iter().position(|aside| aside.take == take) {
            Some(index) => {
                let SetAside { track, by_voice, .. } = self.set_aside.remove(index);
                TakeEnded::SetAside { track, by_voice }
            }
            None => TakeEnded::Unknown,
        }
    }

    pub(crate) fn pass_joins(&self, take: PlayNumber) -> PassJoins {
        if self.current == Some(take) {
            return PassJoins::Current;
        }
        match self.set_aside.iter().find(|aside| aside.take == take) {
            Some(SetAside { track, by_voice: None, .. }) => PassJoins::Onto(*track),
            Some(SetAside { by_voice: Some(_), .. }) | None => PassJoins::Nowhere,
        }
    }
}

#[cfg(test)]
mod tests {
    use saw_engine::create_engine;

    use super::*;

    const KEYS: TrackId = TrackId(1);
    const VOICE: TrackId = TrackId(2);
    const SUNG: &str = "a hum";

    fn three_takes() -> [PlayNumber; 3] {
        let (mut handle, _processor) = create_engine(48_000);
        [handle.record(KEYS), handle.record(KEYS), handle.record(KEYS)]
    }

    #[test]
    fn nothing_waits_once_the_current_take_and_every_take_set_aside_have_ended() {
        let [first, second, _] = three_takes();
        let mut takes = Takes::<&str>::default();
        assert!(takes.none_waiting());
        takes.began(first);
        assert!(!takes.none_waiting());
        takes.set_aside(KEYS, None);
        assert!(!takes.none_waiting(), "the take set aside has not joined yet");
        takes.began(second);
        takes.ended(first);
        assert!(!takes.none_waiting());
        takes.ended(second);
        assert!(takes.none_waiting());
    }

    #[test]
    fn the_current_take_ends_at_its_own_marker_and_no_other() {
        let [first, second, _] = three_takes();
        let mut takes = Takes::<&str>::default();
        takes.began(second);

        assert_eq!(takes.ended(first), TakeEnded::Unknown, "a marker of a take dropped by New");
        assert_eq!(takes.current(), Some(second));
        assert_eq!(takes.ended(second), TakeEnded::Current);
        assert_eq!(takes.current(), None);
    }

    #[test]
    fn a_take_set_aside_ends_onto_its_own_track_with_its_hum_while_the_next_goes_on() {
        let [first, second, third] = three_takes();
        let mut takes = Takes::default();
        takes.began(first);
        takes.set_aside(KEYS, None);
        takes.began(second);
        takes.set_aside(VOICE, Some(SUNG));
        takes.began(third);

        assert_eq!(takes.pass_joins(first), PassJoins::Onto(KEYS));
        assert_eq!(takes.pass_joins(second), PassJoins::Nowhere, "a hum set aside joins whole at its end");
        assert_eq!(takes.pass_joins(third), PassJoins::Current);
        assert_eq!(takes.ended(first), TakeEnded::SetAside { track: KEYS, by_voice: None });
        assert_eq!(takes.ended(second), TakeEnded::SetAside { track: VOICE, by_voice: Some(Box::new(SUNG)) });
        assert_eq!(takes.current(), Some(third));
    }

    #[test]
    fn a_marker_drops_the_takes_set_aside_before_it_whose_markers_were_lost() {
        let [first, second, third] = three_takes();
        let mut takes = Takes::<&str>::default();
        takes.began(first);
        takes.set_aside(KEYS, None);
        takes.began(second);
        takes.set_aside(KEYS, None);
        takes.began(third);

        assert_eq!(takes.ended(second), TakeEnded::SetAside { track: KEYS, by_voice: None });
        assert_eq!(takes.ended(first), TakeEnded::Unknown);
        assert_eq!(takes.pass_joins(first), PassJoins::Nowhere);
    }

    #[test]
    fn with_no_current_take_nothing_is_set_aside() {
        let [first, ..] = three_takes();
        let mut takes = Takes::<&str>::default();
        takes.set_aside(KEYS, None);

        assert_eq!(takes.pass_joins(first), PassJoins::Nowhere);
        assert_eq!(takes.ended(first), TakeEnded::Unknown);
    }
}
