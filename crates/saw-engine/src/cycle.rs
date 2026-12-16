use crate::transport::Looped;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtTheEnd {
    WrapToTheStart,
    Stop,
    RunOn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cycle {
    start: u64,
    end: u64,
    at_the_end: AtTheEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    On(u64),
    Wrap(u64),
    End(u64),
    Stop(u64),
}

impl Cycle {
    pub const OFF: Cycle = Cycle::running_on_to(u64::MAX);

    pub fn between(start: u64, end: u64) -> Cycle {
        Cycle { start, end, at_the_end: AtTheEnd::WrapToTheStart }
    }

    pub const fn running_on_to(end: u64) -> Cycle {
        Cycle { start: 0, end, at_the_end: AtTheEnd::RunOn }
    }

    pub fn stopping_at(end: u64) -> Cycle {
        Cycle { start: 0, end, at_the_end: AtTheEnd::Stop }
    }

    pub fn end(self) -> u64 {
        self.end
    }

    pub fn looped(self) -> Option<Looped> {
        (self.at_the_end == AtTheEnd::WrapToTheStart).then_some(Looped { start: self.start, end: self.end })
    }

    pub fn reachable(self, frame: u64) -> u64 {
        if self.plays_at(frame) { frame } else { self.start }
    }

    pub fn home(self, cue: Option<u64>) -> u64 {
        cue.map_or(self.start, |cue| self.reachable(cue))
    }

    pub fn play_from(self, frame: u64, cue: Option<u64>) -> u64 {
        match self.at_the_end {
            AtTheEnd::Stop if !self.plays_at(frame) => self.home(cue),
            _ => frame,
        }
    }

    pub fn after(self, frame: u64) -> Step {
        let next = frame + 1;
        if self.plays_at(next) {
            return Step::On(next);
        }
        match self.at_the_end {
            AtTheEnd::WrapToTheStart => Step::Wrap(self.start),
            AtTheEnd::Stop => Step::Stop(next),
            AtTheEnd::RunOn if next == self.end => Step::End(next),
            AtTheEnd::RunOn => Step::On(next),
        }
    }

    pub fn next_change_after(self, frame: u64) -> Option<u64> {
        match self.at_the_end {
            AtTheEnd::WrapToTheStart => Some(self.end.max(frame + 1)),
            AtTheEnd::Stop | AtTheEnd::RunOn => (frame < self.end).then_some(self.end),
        }
    }

    pub fn heard_ahead(self, frame: u64, by: u64) -> u64 {
        let ahead = frame.saturating_add(by);
        match self.at_the_end {
            AtTheEnd::WrapToTheStart => ahead.min(self.end.saturating_sub(1)).max(frame),
            AtTheEnd::Stop | AtTheEnd::RunOn => ahead,
        }
    }

    fn plays_at(self, frame: u64) -> bool {
        frame < self.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: u64 = 100;
    const END: u64 = 1_000;

    fn from_100_to_1_000() -> Cycle {
        Cycle::between(START, END)
    }

    #[test]
    fn only_a_cycle_that_wraps_is_a_loop() {
        assert_eq!(from_100_to_1_000().looped(), Some(Looped { start: START, end: END }));
        assert_eq!(Cycle::stopping_at(END).looped(), None);
        assert_eq!(Cycle::OFF.looped(), None);
    }

    #[test]
    fn a_frame_heard_ahead_inside_a_cycle_stops_at_its_last_frame() {
        assert_eq!(from_100_to_1_000().heard_ahead(500, 300), 800);
        assert_eq!(from_100_to_1_000().heard_ahead(900, 300), 999);
        assert_eq!(from_100_to_1_000().heard_ahead(1_000, 300), 1_000);
    }

    #[test]
    fn a_frame_heard_ahead_with_the_cycle_off_runs_on_to_the_end_and_past_it() {
        assert_eq!(Cycle::stopping_at(1_000).heard_ahead(900, 300), 1_200);
        assert_eq!(Cycle::OFF.heard_ahead(u64::MAX - 1, 300), u64::MAX);
    }

    #[test]
    fn a_frame_at_or_past_the_cycles_end_is_reached_at_its_start() {
        assert_eq!(from_100_to_1_000().reachable(END - 1), END - 1);
        assert_eq!(from_100_to_1_000().reachable(END), START);
        assert_eq!(from_100_to_1_000().reachable(START - 90), START - 90);
    }

    #[test]
    fn playback_returns_to_a_reachable_cue_and_otherwise_to_the_cycles_start() {
        assert_eq!(from_100_to_1_000().home(None), START);
        assert_eq!(from_100_to_1_000().home(Some(10)), 10);
        assert_eq!(from_100_to_1_000().home(Some(500)), 500);
        assert_eq!(from_100_to_1_000().home(Some(END)), START);
    }

    #[test]
    fn the_frame_after_one_steps_on_until_the_cycles_end_and_then_wraps_to_its_start() {
        assert_eq!(from_100_to_1_000().after(10), Step::On(11));
        assert_eq!(from_100_to_1_000().after(END - 2), Step::On(END - 1));
        assert_eq!(from_100_to_1_000().after(END - 1), Step::Wrap(START));
        assert_eq!(from_100_to_1_000().after(END + 5), Step::Wrap(START));
    }

    #[test]
    fn with_the_cycle_off_any_frame_is_reached_and_stepped_on_from_and_playback_returns_to_the_first_frame() {
        assert_eq!(Cycle::OFF.reachable(123_456_789), 123_456_789);
        assert_eq!(Cycle::OFF.after(123_456_789), Step::On(123_456_790));
        assert_eq!(Cycle::OFF.home(None), 0);
        assert_eq!(Cycle::OFF.home(Some(42)), 42);
    }

    #[test]
    fn with_the_cycle_off_up_to_an_end_playback_steps_on_to_it_reaches_the_end_once_and_runs_on_past_it() {
        let to_the_end = Cycle::running_on_to(END);
        assert_eq!(to_the_end.after(10), Step::On(11));
        assert_eq!(to_the_end.after(END - 2), Step::On(END - 1));
        assert_eq!(to_the_end.after(END - 1), Step::End(END));
        assert_eq!(to_the_end.after(END), Step::On(END + 1));
        assert_eq!(to_the_end.after(END + 5), Step::On(END + 6));
    }

    #[test]
    fn with_the_cycle_off_up_to_an_end_playback_runs_from_the_first_frame_to_the_end() {
        let to_the_end = Cycle::running_on_to(END);
        assert_eq!(to_the_end.reachable(END - 1), END - 1);
        assert_eq!(to_the_end.reachable(END), 0);
        assert_eq!(to_the_end.home(None), 0);
        assert_eq!(to_the_end.home(Some(START)), START);
        assert_eq!(to_the_end.home(Some(END)), 0);
    }

    #[test]
    fn with_the_cycle_off_for_playback_it_steps_on_to_the_end_and_stops_there_and_at_every_frame_past_it() {
        let to_the_end = Cycle::stopping_at(END);
        assert_eq!(to_the_end.after(START), Step::On(START + 1));
        assert_eq!(to_the_end.after(END - 2), Step::On(END - 1));
        assert_eq!(to_the_end.after(END - 1), Step::Stop(END));
        assert_eq!(to_the_end.after(END), Step::Stop(END + 1));
        assert_eq!(to_the_end.after(END + 5), Step::Stop(END + 6));
    }

    #[test]
    fn with_the_cycle_off_for_playback_any_frame_before_the_end_is_reached_and_playback_returns_to_the_cue_or_the_first_frame() {
        let to_the_end = Cycle::stopping_at(END);
        assert_eq!(to_the_end.reachable(START - 90), START - 90);
        assert_eq!(to_the_end.reachable(END - 1), END - 1);
        assert_eq!(to_the_end.reachable(END), 0);
        assert_eq!(to_the_end.home(None), 0);
        assert_eq!(to_the_end.home(Some(START)), START);
        assert_eq!(to_the_end.home(Some(END)), 0);
        assert_eq!(to_the_end.end(), END);
    }

    #[test]
    fn with_the_cycle_off_for_playback_play_from_the_end_or_past_it_starts_from_home_and_anywhere_else_from_where_it_is() {
        let to_the_end = Cycle::stopping_at(END);
        assert_eq!(to_the_end.play_from(START, None), START);
        assert_eq!(to_the_end.play_from(END - 1, Some(START)), END - 1);
        assert_eq!(to_the_end.play_from(END, Some(START)), START);
        assert_eq!(to_the_end.play_from(END + 5, None), 0);
    }

    #[test]
    fn a_cycle_next_changes_playback_at_its_end_and_once_past_it_a_wrap_comes_on_the_next_frame() {
        assert_eq!(from_100_to_1_000().next_change_after(START), Some(END));
        assert_eq!(from_100_to_1_000().next_change_after(END - 1), Some(END));
        assert_eq!(from_100_to_1_000().next_change_after(END + 5), Some(END + 6));
    }

    #[test]
    fn with_the_cycle_off_playback_next_changes_at_the_end_and_never_once_past_it() {
        for to_the_end in [Cycle::stopping_at(END), Cycle::running_on_to(END)] {
            assert_eq!(to_the_end.next_change_after(START), Some(END));
            assert_eq!(to_the_end.next_change_after(END), None);
            assert_eq!(to_the_end.next_change_after(END + 5), None);
        }
        assert_eq!(Cycle::OFF.next_change_after(START), Some(u64::MAX));
    }

    #[test]
    fn with_a_cycle_or_for_a_render_play_starts_from_where_it_is() {
        assert_eq!(from_100_to_1_000().play_from(END + 5, Some(START)), END + 5);
        assert_eq!(Cycle::running_on_to(END).play_from(END + 5, Some(START)), END + 5);
    }
}
