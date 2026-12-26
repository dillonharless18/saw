use crate::strips::StripLevels;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Route {
    Track(usize),
    Leftover(StripLevels, SentAs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentAs {
    Nowhere,
    Track(usize),
    Deleted { slot: usize, at_load: u32 },
}

impl Route {
    pub const AS_HEARD: Route = Route::Leftover(StripLevels::UNITY, SentAs::Nowhere);

    pub fn moved_to(self, slot: usize) -> Route {
        match self {
            Route::Track(_) => Route::Track(slot),
            Route::Leftover(levels, SentAs::Track(_)) => Route::Leftover(levels, SentAs::Track(slot)),
            Route::Leftover(levels, sent) => Route::Leftover(levels, sent),
        }
    }

    pub fn after_a_load(self, slot_of_its_track: Option<usize>, levels_before: &[StripLevels], load: u32) -> Route {
        match (self, slot_of_its_track) {
            (Route::Track(_), Some(slot)) => Route::Track(slot),
            (Route::Track(slot), None) => Route::Leftover(levels_before[slot], SentAs::Deleted { slot, at_load: load }),
            (Route::Leftover(levels, SentAs::Track(_)), Some(slot)) => Route::Leftover(levels, SentAs::Track(slot)),
            (Route::Leftover(levels, SentAs::Track(slot)), None) => Route::Leftover(levels, SentAs::Deleted { slot, at_load: load }),
            (Route::Leftover(levels, sent), _) => Route::Leftover(levels, sent),
        }
    }

    pub fn sent_as(self) -> SentAs {
        match self {
            Route::Track(slot) => SentAs::Track(slot),
            Route::Leftover(_, sent) => sent,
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
        LeftBy { route, track }
    }

    pub fn rerouted(self, rerouted: impl Fn(Route, u32) -> Route) -> LeftBy {
        LeftBy { route: rerouted(self.route, self.track), ..self }
    }
}

#[cfg(test)]
pub mod given {
    use super::Route;
    use crate::gains::Gains;
    use crate::strips::StripLevels;

    pub const LOAD: u32 = 1;

    pub fn heard_at(levels: &[f32]) -> impl Fn(Route) -> Gains + Copy + '_ {
        move |route| match route {
            Route::Track(slot) => Gains::both(levels[slot]),
            Route::Leftover(levels, _) => levels.gains,
        }
    }

    pub fn every_track_rerouted(slot_of_its_track: Option<usize>, levels_before: &[StripLevels]) -> impl Fn(Route, u32) -> Route + Copy + '_ {
        move |route, _| route.after_a_load(slot_of_its_track, levels_before, LOAD)
    }
}

#[cfg(test)]
mod tests {
    use super::given::LOAD;
    use super::*;
    use crate::gains::Gains;
    use crate::heading::{Destination, Heading};

    const ON_A_BUS: Heading = Heading::settled_at(Destination::Bus(4));
    const LEVELS_BEFORE: [StripLevels; 3] = [
        StripLevels { gains: Gains::both(0.1), heading: Heading::TO_THE_MASTER },
        StripLevels { gains: Gains { left: 0.7, right: 0.35 }, heading: ON_A_BUS },
        StripLevels { gains: Gains::both(0.4), heading: Heading::TO_THE_MASTER },
    ];
    const DELETED_FROM_1: SentAs = SentAs::Deleted { slot: 1, at_load: LOAD };

    #[test]
    fn a_route_after_a_load_finds_its_tracks_new_slot_else_keeps_the_gains_heading_and_sends_its_slot_had() {
        assert_eq!(Route::Track(1).after_a_load(Some(2), &LEVELS_BEFORE, LOAD), Route::Track(2));
        assert_eq!(Route::Track(1).after_a_load(None, &LEVELS_BEFORE, LOAD), Route::Leftover(LEVELS_BEFORE[1], DELETED_FROM_1));
    }

    #[test]
    fn a_leftover_route_keeps_the_first_levels_it_was_given_whatever_comes_after() {
        let leftover = Route::Track(1).after_a_load(None, &LEVELS_BEFORE, LOAD);
        let after = [StripLevels { gains: Gains::both(0.2), heading: Heading::TO_THE_MASTER }; 3];
        assert_eq!(leftover.after_a_load(None, &after, LOAD + 1), Route::Leftover(LEVELS_BEFORE[1], DELETED_FROM_1));
        assert_eq!(leftover.after_a_load(Some(0), &after, LOAD + 1), Route::Leftover(LEVELS_BEFORE[1], DELETED_FROM_1));
        assert_eq!(leftover.moved_to(2), Route::Leftover(LEVELS_BEFORE[1], DELETED_FROM_1));
    }

    #[test]
    fn a_sound_left_on_its_tracks_strip_follows_the_track_and_is_sent_as_it_sends() {
        let left = LeftBy::sound_on(Route::Track(1), 7);
        assert_eq!(left, LeftBy { route: Route::Track(1), track: 7 });
        assert_eq!(left.rerouted(|route, _| route.moved_to(2)).route, Route::Track(2));
        assert_eq!(left.rerouted(|route, _| route.after_a_load(None, &LEVELS_BEFORE, LOAD)).route, Route::Leftover(LEVELS_BEFORE[1], DELETED_FROM_1));
        assert_eq!((Route::Track(1).sent_as(), Route::Leftover(LEVELS_BEFORE[1], DELETED_FROM_1).sent_as()), (SentAs::Track(1), DELETED_FROM_1));
    }
}
