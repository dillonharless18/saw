use crate::gains::Gains;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Route {
    Track(usize),
    Leftover(Gains, SentAs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentAs {
    Nowhere,
    Track(usize),
    Deleted { slot: usize, at_load: u32 },
}

impl Route {
    pub const AS_HEARD: Route = Route::Leftover(Gains::UNITY, SentAs::Nowhere);

    pub fn as_it_left(self) -> Route {
        match self {
            Route::Track(slot) => Route::Leftover(Gains::UNITY, SentAs::Track(slot)),
            Route::Leftover(_, sent) => Route::Leftover(Gains::UNITY, sent),
        }
    }

    pub fn moved_to(self, slot: usize) -> Route {
        match self {
            Route::Track(_) => Route::Track(slot),
            Route::Leftover(gains, SentAs::Track(_)) => Route::Leftover(gains, SentAs::Track(slot)),
            Route::Leftover(gains, sent) => Route::Leftover(gains, sent),
        }
    }

    pub fn after_a_load(self, slot_of_its_track: Option<usize>, gains_before: &[Gains], load: u32) -> Route {
        match (self, slot_of_its_track) {
            (Route::Track(_), Some(slot)) => Route::Track(slot),
            (Route::Track(slot), None) => Route::Leftover(gains_before[slot], SentAs::Deleted { slot, at_load: load }),
            (Route::Leftover(gains, SentAs::Track(_)), Some(slot)) => Route::Leftover(gains, SentAs::Track(slot)),
            (Route::Leftover(gains, SentAs::Track(slot)), None) => Route::Leftover(gains, SentAs::Deleted { slot, at_load: load }),
            (Route::Leftover(gains, sent), _) => Route::Leftover(gains, sent),
        }
    }

    pub fn sent_as(self) -> SentAs {
        match self {
            Route::Track(slot) => SentAs::Track(slot),
            Route::Leftover(_, sent) => sent,
        }
    }

    pub fn gains(self, gains_of_each_slot: &[Gains]) -> Gains {
        match self {
            Route::Track(slot) => gains_of_each_slot[slot],
            Route::Leftover(gains, _) => gains,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeftBy {
    pub route: Route,
    pub track: u32,
}

impl LeftBy {
    pub const NOTHING: LeftBy = LeftBy { route: Route::AS_HEARD, track: 0 };

    pub fn sound_on(route: Route, track: u32) -> LeftBy {
        LeftBy { route: route.as_it_left(), track }
    }

    pub fn rerouted(self, rerouted: impl Fn(Route, u32) -> Route) -> LeftBy {
        LeftBy { route: rerouted(self.route, self.track), ..self }
    }
}

#[cfg(test)]
pub mod given {
    use super::Route;
    use crate::gains::Gains;

    pub const LOAD: u32 = 1;

    pub fn heard_at(levels: &[f32]) -> impl Fn(Route) -> Gains + Copy + '_ {
        move |route| match route {
            Route::Track(slot) => Gains::both(levels[slot]),
            Route::Leftover(gains, _) => gains,
        }
    }

    pub fn every_track_rerouted(slot_of_its_track: Option<usize>, gains_before: &[Gains]) -> impl Fn(Route, u32) -> Route + Copy + '_ {
        move |route, _| route.after_a_load(slot_of_its_track, gains_before, LOAD)
    }
}

#[cfg(test)]
mod tests {
    use super::given::LOAD;
    use super::*;

    const GAINS_BEFORE: [Gains; 3] = [Gains::both(0.1), Gains { left: 0.7, right: 0.35 }, Gains::both(0.4)];
    const DELETED_FROM_1: SentAs = SentAs::Deleted { slot: 1, at_load: LOAD };

    #[test]
    fn a_route_after_a_load_finds_its_tracks_new_slot_else_keeps_the_gains_and_sends_its_slot_had() {
        assert_eq!(Route::Track(1).after_a_load(Some(2), &GAINS_BEFORE, LOAD), Route::Track(2));
        assert_eq!(Route::Track(1).after_a_load(None, &GAINS_BEFORE, LOAD), Route::Leftover(GAINS_BEFORE[1], DELETED_FROM_1));
    }

    #[test]
    fn a_leftover_route_keeps_the_first_gains_it_was_given_whatever_comes_after() {
        let leftover = Route::Track(1).after_a_load(None, &GAINS_BEFORE, LOAD);
        assert_eq!(leftover.after_a_load(None, &[Gains::both(0.2); 3], LOAD + 1), Route::Leftover(GAINS_BEFORE[1], DELETED_FROM_1));
        assert_eq!(leftover.after_a_load(Some(0), &[Gains::both(0.2); 3], LOAD + 1), Route::Leftover(GAINS_BEFORE[1], DELETED_FROM_1));
        assert_eq!(leftover.moved_to(2), Route::Leftover(GAINS_BEFORE[1], DELETED_FROM_1));
    }

    #[test]
    fn a_sound_leaving_its_strip_as_heard_is_sent_as_its_track_sends_wherever_the_track_moves_until_it_is_deleted() {
        let left = Route::Track(1).as_it_left();
        assert_eq!(left, Route::Leftover(Gains::UNITY, SentAs::Track(1)));
        assert_eq!(left.as_it_left(), left);
        assert_eq!(left.moved_to(2), Route::Leftover(Gains::UNITY, SentAs::Track(2)));
        assert_eq!(left.after_a_load(Some(0), &GAINS_BEFORE, LOAD), Route::Leftover(Gains::UNITY, SentAs::Track(0)));
        assert_eq!(left.after_a_load(None, &GAINS_BEFORE, LOAD), Route::Leftover(Gains::UNITY, DELETED_FROM_1));
        assert_eq!(Route::AS_HEARD.as_it_left(), Route::AS_HEARD);
        assert_eq!((Route::Track(1).sent_as(), left.sent_as()), (SentAs::Track(1), SentAs::Track(1)));
    }

    #[test]
    fn a_tracks_route_is_at_its_slots_gains_and_a_leftover_at_its_own() {
        assert_eq!(Route::Track(2).gains(&GAINS_BEFORE), GAINS_BEFORE[2]);
        assert_eq!(Route::Track(0).moved_to(2).gains(&GAINS_BEFORE), GAINS_BEFORE[2]);
        assert_eq!(Route::Leftover(Gains::both(0.9), SentAs::Nowhere).gains(&GAINS_BEFORE), Gains::both(0.9));
    }
}
