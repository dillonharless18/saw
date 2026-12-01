use crate::gains::Gains;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Route {
    Track(usize),
    Leftover(Gains),
}

impl Route {
    pub const AS_HEARD: Route = Route::Leftover(Gains::UNITY);

    pub fn moved_to(self, slot: usize) -> Route {
        match self {
            Route::Track(_) => Route::Track(slot),
            Route::Leftover(gains) => Route::Leftover(gains),
        }
    }

    pub fn after_a_load(self, slot_of_its_track: Option<usize>, gains_before: &[Gains]) -> Route {
        match (self, slot_of_its_track) {
            (Route::Leftover(gains), _) => Route::Leftover(gains),
            (Route::Track(_), Some(slot)) => Route::Track(slot),
            (Route::Track(slot), None) => Route::Leftover(gains_before[slot]),
        }
    }

    pub fn gains(self, gains_of_each_slot: &[Gains]) -> Gains {
        match self {
            Route::Track(slot) => gains_of_each_slot[slot],
            Route::Leftover(gains) => gains,
        }
    }
}

#[cfg(test)]
pub mod given {
    use super::Route;
    use crate::gains::Gains;

    pub fn heard_at(levels: &[f32]) -> impl Fn(Route) -> Gains + Copy + '_ {
        move |route| match route {
            Route::Track(slot) => Gains::both(levels[slot]),
            Route::Leftover(gains) => gains,
        }
    }

    pub fn every_track_rerouted(slot_of_its_track: Option<usize>, gains_before: &[Gains]) -> impl Fn(Route, u32) -> Route + Copy + '_ {
        move |route, _| route.after_a_load(slot_of_its_track, gains_before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAINS_BEFORE: [Gains; 3] = [Gains::both(0.1), Gains { left: 0.7, right: 0.35 }, Gains::both(0.4)];

    #[test]
    fn a_route_after_a_load_finds_its_tracks_new_slot_else_keeps_the_gains_its_slot_had() {
        assert_eq!(Route::Track(1).after_a_load(Some(2), &GAINS_BEFORE), Route::Track(2));
        assert_eq!(Route::Track(1).after_a_load(None, &GAINS_BEFORE), Route::Leftover(GAINS_BEFORE[1]));
    }

    #[test]
    fn a_leftover_route_keeps_the_first_gains_it_was_given_whatever_comes_after() {
        let leftover = Route::Track(1).after_a_load(None, &GAINS_BEFORE);
        assert_eq!(leftover.after_a_load(None, &[Gains::both(0.2); 3]), Route::Leftover(GAINS_BEFORE[1]));
        assert_eq!(leftover.after_a_load(Some(0), &[Gains::both(0.2); 3]), Route::Leftover(GAINS_BEFORE[1]));
        assert_eq!(leftover.moved_to(2), Route::Leftover(GAINS_BEFORE[1]));
    }

    #[test]
    fn a_tracks_route_is_at_its_slots_gains_and_a_leftover_at_its_own() {
        assert_eq!(Route::Track(2).gains(&GAINS_BEFORE), GAINS_BEFORE[2]);
        assert_eq!(Route::Track(0).moved_to(2).gains(&GAINS_BEFORE), GAINS_BEFORE[2]);
        assert_eq!(Route::Leftover(Gains::both(0.9)).gains(&GAINS_BEFORE), Gains::both(0.9));
    }
}
