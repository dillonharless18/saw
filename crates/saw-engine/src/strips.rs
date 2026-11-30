use crate::LEVEL_SLOTS;
use crate::route::Route;
use crate::stereo::Stereo;

const LEVEL_GLIDE_SECONDS: f32 = 0.01;
const LEVEL_ARRIVED: f32 = 1e-5;
const AS_WRITTEN: f32 = 1.0;

pub struct ChannelStrips {
    levels: [f32; LEVEL_SLOTS],
    levels_before: [f32; LEVEL_SLOTS],
    signals: [Stereo; LEVEL_SLOTS],
    leftover: Stereo,
    glide: f32,
}

impl ChannelStrips {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            levels: [0.0; LEVEL_SLOTS],
            levels_before: [0.0; LEVEL_SLOTS],
            signals: [Stereo::SILENCE; LEVEL_SLOTS],
            leftover: Stereo::SILENCE,
            glide: 1.0 - (-1.0 / (LEVEL_GLIDE_SECONDS * sample_rate as f32)).exp(),
        }
    }

    pub fn as_written(sample_rate: u32) -> Self {
        let mut strips = Self::new(sample_rate);
        strips.settle_at(|_| AS_WRITTEN);
        strips
    }

    pub fn levels(&self) -> &[f32; LEVEL_SLOTS] {
        &self.levels
    }

    pub fn level_of(&self, route: Route) -> f32 {
        route.level(&self.levels)
    }

    pub fn heard_at(&self) -> impl Fn(Route) -> f32 + '_ {
        |route| self.level_of(route)
    }

    pub fn after_a_load(&self, route: Route, slot_of_its_track: Option<usize>) -> Route {
        route.after_a_load(slot_of_its_track, &self.levels_before)
    }

    pub fn carry_over_to(&mut self, levels: [f32; LEVEL_SLOTS]) {
        self.levels_before = std::mem::replace(&mut self.levels, levels);
    }

    pub fn settle_at(&mut self, target_of: impl Fn(usize) -> f32) {
        for (slot, level) in self.levels.iter_mut().enumerate() {
            *level = target_of(slot);
        }
    }

    pub fn glide_to(&mut self, target_of: impl Fn(usize) -> f32, slots: usize) {
        let glide = self.glide;
        for (slot, level) in self.levels.iter_mut().take(slots).enumerate() {
            *level = glided(*level, target_of(slot), glide);
        }
    }

    pub fn clear(&mut self) {
        self.signals = [Stereo::SILENCE; LEVEL_SLOTS];
        self.leftover = Stereo::SILENCE;
    }

    pub fn take(&mut self, route: Route, sample: Stereo) {
        match route {
            Route::Track(slot) => self.signals[slot] = self.signals[slot] + sample,
            Route::Leftover(level) => self.leftover = self.leftover + sample * level,
        }
    }

    pub fn take_all(&mut self, routed: impl Iterator<Item = (Route, Stereo)>) {
        for (route, sample) in routed {
            self.take(route, sample);
        }
    }

    pub fn heard(&self, slot: usize) -> Stereo {
        self.signals[slot] * self.levels[slot]
    }

    pub fn leftover(&self) -> Stereo {
        self.leftover
    }

    pub fn mixed(&self) -> Stereo {
        (0..LEVEL_SLOTS).map(|slot| self.heard(slot)).sum::<Stereo>() + self.leftover()
    }
}

fn glided(level: f32, target: f32, glide: f32) -> f32 {
    let apart = target - level;
    if apart.abs() < LEVEL_ARRIVED { target } else { level + apart * glide }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const SIDES_APART: Stereo = Stereo { left: 0.5, right: -0.25 };

    fn at_levels(first: f32, second: f32) -> ChannelStrips {
        let mut strips = ChannelStrips::new(SAMPLE_RATE);
        strips.settle_at(|slot| [first, second].get(slot).copied().unwrap_or(0.0));
        strips
    }

    #[test]
    fn a_level_glides_by_its_share_of_the_way_and_arrives_once_nearer_than_the_threshold() {
        assert_eq!(glided(1.0, 0.0, 0.25), 0.75);
        assert_eq!(glided(LEVEL_ARRIVED, 0.0, 0.25), LEVEL_ARRIVED * 0.75);
        assert_eq!(glided(LEVEL_ARRIVED / 2.0, 0.0, 0.25), 0.0);
    }

    #[test]
    fn a_sample_lands_unscaled_in_its_strip_and_is_heard_at_the_strips_level() {
        let mut strips = at_levels(1.0, 0.5);
        strips.take(Route::Track(1), SIDES_APART);
        strips.take(Route::Track(1), SIDES_APART);
        assert_eq!(strips.heard(1), SIDES_APART);
        assert_eq!(strips.heard(0), Stereo::SILENCE);
    }

    #[test]
    fn a_sample_on_the_leftover_path_is_heard_at_its_own_level_whatever_its_slot_is_at() {
        let mut strips = at_levels(0.0, 0.0);
        strips.take(Route::Leftover(0.5), SIDES_APART);
        assert_eq!(strips.leftover(), Stereo { left: 0.25, right: -0.125 });
        assert_eq!(strips.mixed(), Stereo { left: 0.25, right: -0.125 });
    }

    #[test]
    fn the_mix_is_every_strip_heard_and_the_leftover_and_clearing_leaves_silence() {
        let mut strips = at_levels(1.0, 0.5);
        strips.take(Route::Track(0), SIDES_APART);
        strips.take(Route::Track(1), Stereo::centred(1.0));
        strips.take(Route::Leftover(0.25), Stereo::centred(1.0));
        assert_eq!(strips.mixed(), Stereo { left: 1.25, right: 0.5 });
        strips.clear();
        assert_eq!(strips.mixed(), Stereo::SILENCE);
    }

    #[test]
    fn a_tracks_route_is_heard_at_its_strips_level_now_and_a_leftover_at_its_own() {
        let strips = at_levels(1.0, 0.5);
        assert_eq!(strips.level_of(Route::Track(1)), 0.5);
        assert_eq!(strips.level_of(Route::Leftover(0.25)), 0.25);
    }

    #[test]
    fn after_a_load_a_route_finds_its_tracks_new_slot_else_keeps_the_level_its_slot_had_before_the_load() {
        let mut strips = at_levels(1.0, 0.5);
        strips.carry_over_to([0.75; LEVEL_SLOTS]);
        assert_eq!(strips.after_a_load(Route::Track(1), Some(0)), Route::Track(0));
        assert_eq!(strips.after_a_load(Route::Track(1), None), Route::Leftover(0.5));
        assert_eq!(strips.after_a_load(Route::Leftover(0.25), None), Route::Leftover(0.25));
    }

    #[test]
    fn levels_glide_only_in_the_slots_in_use_and_settle_in_every_slot() {
        let mut strips = at_levels(1.0, 1.0);
        strips.glide_to(|_| 0.0, 1);
        assert!(strips.levels()[0] < 1.0);
        assert_eq!(strips.levels()[1], 1.0);
        strips.settle_at(|_| 0.25);
        assert!(strips.levels().iter().all(|level| *level == 0.25));
    }
}
