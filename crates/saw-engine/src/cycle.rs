use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtTheEnd {
    WrapToTheStart,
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
}

impl Cycle {
    pub const OFF: Cycle = Cycle::off_to(u64::MAX);

    pub fn between(start: u64, end: u64) -> Cycle {
        Cycle { start, end, at_the_end: AtTheEnd::WrapToTheStart }
    }

    pub const fn off_to(end: u64) -> Cycle {
        Cycle { start: 0, end, at_the_end: AtTheEnd::RunOn }
    }

    pub fn end(self) -> u64 {
        self.end
    }

    pub fn reachable(self, frame: u64) -> u64 {
        if self.plays_at(frame) { frame } else { self.start }
    }

    pub fn home(self, cue: Option<u64>) -> u64 {
        cue.map_or(self.start, |cue| self.reachable(cue))
    }

    pub fn after(self, frame: u64) -> Step {
        let next = frame + 1;
        match (next.cmp(&self.end), self.at_the_end) {
            (Ordering::Less, _) => Step::On(next),
            (_, AtTheEnd::WrapToTheStart) => Step::Wrap(self.start),
            (Ordering::Equal, AtTheEnd::RunOn) => Step::End(next),
            (Ordering::Greater, AtTheEnd::RunOn) => Step::On(next),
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
        let to_the_end = Cycle::off_to(END);
        assert_eq!(to_the_end.after(10), Step::On(11));
        assert_eq!(to_the_end.after(END - 2), Step::On(END - 1));
        assert_eq!(to_the_end.after(END - 1), Step::End(END));
        assert_eq!(to_the_end.after(END), Step::On(END + 1));
        assert_eq!(to_the_end.after(END + 5), Step::On(END + 6));
    }

    #[test]
    fn with_the_cycle_off_up_to_an_end_playback_runs_from_the_first_frame_to_the_end() {
        let to_the_end = Cycle::off_to(END);
        assert_eq!(to_the_end.reachable(END - 1), END - 1);
        assert_eq!(to_the_end.reachable(END), 0);
        assert_eq!(to_the_end.home(None), 0);
        assert_eq!(to_the_end.home(Some(START)), START);
        assert_eq!(to_the_end.home(Some(END)), 0);
    }
}
