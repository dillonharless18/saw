#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Route {
    Track(usize),
    Leftover(f32),
}

impl Route {
    pub const AS_HEARD: Route = Route::Leftover(1.0);

    pub fn moved_to(self, slot: usize) -> Route {
        match self {
            Route::Track(_) => Route::Track(slot),
            Route::Leftover(level) => Route::Leftover(level),
        }
    }

    pub fn after_a_load(self, slot_of_its_track: Option<usize>, levels_before: &[f32]) -> Route {
        match (self, slot_of_its_track) {
            (Route::Leftover(level), _) => Route::Leftover(level),
            (Route::Track(_), Some(slot)) => Route::Track(slot),
            (Route::Track(slot), None) => Route::Leftover(levels_before[slot]),
        }
    }

    pub fn level(self, levels: &[f32]) -> f32 {
        match self {
            Route::Track(slot) => levels[slot],
            Route::Leftover(level) => level,
        }
    }
}

#[cfg(test)]
pub mod given {
    use super::Route;

    pub fn heard_at(levels: &[f32]) -> impl Fn(Route) -> f32 + Copy + '_ {
        move |route| route.level(levels)
    }

    pub fn every_track_rerouted(slot_of_its_track: Option<usize>, levels_before: &[f32]) -> impl Fn(Route, u32) -> Route + Copy + '_ {
        move |route, _| route.after_a_load(slot_of_its_track, levels_before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVELS_BEFORE: [f32; 3] = [0.1, 0.7, 0.4];

    #[test]
    fn a_route_after_a_load_finds_its_tracks_new_slot_else_keeps_the_level_its_slot_had() {
        assert_eq!(Route::Track(1).after_a_load(Some(2), &LEVELS_BEFORE), Route::Track(2));
        assert_eq!(Route::Track(1).after_a_load(None, &LEVELS_BEFORE), Route::Leftover(0.7));
    }

    #[test]
    fn a_leftover_route_keeps_the_first_level_it_was_given_whatever_comes_after() {
        let leftover = Route::Track(1).after_a_load(None, &LEVELS_BEFORE);
        assert_eq!(leftover.after_a_load(None, &[0.2; 3]), Route::Leftover(0.7));
        assert_eq!(leftover.after_a_load(Some(0), &[0.2; 3]), Route::Leftover(0.7));
        assert_eq!(leftover.moved_to(2), Route::Leftover(0.7));
    }

    #[test]
    fn a_tracks_route_is_at_its_slots_level_and_a_leftover_at_its_own() {
        assert_eq!(Route::Track(2).level(&LEVELS_BEFORE), 0.4);
        assert_eq!(Route::Track(0).moved_to(2).level(&LEVELS_BEFORE), 0.4);
        assert_eq!(Route::Leftover(0.9).level(&LEVELS_BEFORE), 0.9);
    }
}
