use crate::LEVEL_SLOTS;
use crate::gains::Gains;
use crate::route::Route;
use crate::stereo::Stereo;

const LEVEL_GLIDE_SECONDS: f32 = 0.01;

pub struct ChannelStrips {
    gains: [Gains; LEVEL_SLOTS],
    gains_before: [Gains; LEVEL_SLOTS],
    signals: [Stereo; LEVEL_SLOTS],
    leftover: Stereo,
    glide: f32,
}

impl ChannelStrips {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            gains: [Gains::SILENT; LEVEL_SLOTS],
            gains_before: [Gains::SILENT; LEVEL_SLOTS],
            signals: [Stereo::SILENCE; LEVEL_SLOTS],
            leftover: Stereo::SILENCE,
            glide: 1.0 - (-1.0 / (LEVEL_GLIDE_SECONDS * sample_rate as f32)).exp(),
        }
    }

    pub fn as_written(sample_rate: u32) -> Self {
        let mut strips = Self::new(sample_rate);
        strips.settle_at(|_| Gains::UNITY);
        strips
    }

    pub fn gains(&self) -> &[Gains; LEVEL_SLOTS] {
        &self.gains
    }

    pub fn gains_of(&self, route: Route) -> Gains {
        route.gains(&self.gains)
    }

    pub fn heard_at(&self) -> impl Fn(Route) -> Gains + '_ {
        |route| self.gains_of(route)
    }

    pub fn after_a_load(&self, route: Route, slot_of_its_track: Option<usize>) -> Route {
        route.after_a_load(slot_of_its_track, &self.gains_before)
    }

    pub fn carry_over_to(&mut self, gains: [Gains; LEVEL_SLOTS]) {
        self.gains_before = std::mem::replace(&mut self.gains, gains);
    }

    pub fn settle_at(&mut self, target_of: impl Fn(usize) -> Gains) {
        for (slot, gains) in self.gains.iter_mut().enumerate() {
            *gains = target_of(slot);
        }
    }

    pub fn glide_to(&mut self, target_of: impl Fn(usize) -> Gains, slots: usize) {
        let glide = self.glide;
        for (slot, gains) in self.gains.iter_mut().take(slots).enumerate() {
            *gains = gains.glided_to(target_of(slot), glide);
        }
    }

    pub fn clear(&mut self) {
        self.signals = [Stereo::SILENCE; LEVEL_SLOTS];
        self.leftover = Stereo::SILENCE;
    }

    pub fn take(&mut self, route: Route, sample: Stereo) {
        match route {
            Route::Track(slot) => self.signals[slot] = self.signals[slot] + sample,
            Route::Leftover(gains) => self.leftover = self.leftover + sample * gains,
        }
    }

    pub fn take_all(&mut self, routed: impl Iterator<Item = (Route, Stereo)>) {
        for (route, sample) in routed {
            self.take(route, sample);
        }
    }

    pub fn heard(&self, slot: usize) -> Stereo {
        self.signals[slot] * self.gains[slot]
    }

    pub fn leftover(&self) -> Stereo {
        self.leftover
    }

    pub fn mixed(&self) -> Stereo {
        (0..LEVEL_SLOTS).map(|slot| self.heard(slot)).sum::<Stereo>() + self.leftover()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;
    const SIDES_APART: Stereo = Stereo { left: 0.5, right: -0.25 };
    const PANNED_LEFT: Gains = Gains { left: 1.0, right: 0.5 };

    fn at_gains(first: Gains, second: Gains) -> ChannelStrips {
        let mut strips = ChannelStrips::new(SAMPLE_RATE);
        strips.settle_at(|slot| [first, second].get(slot).copied().unwrap_or(Gains::SILENT));
        strips
    }

    fn at_levels(first: f32, second: f32) -> ChannelStrips {
        at_gains(Gains::both(first), Gains::both(second))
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
    fn a_strip_is_heard_at_its_gain_on_each_side() {
        let mut strips = at_gains(Gains::UNITY, PANNED_LEFT);
        strips.take(Route::Track(1), SIDES_APART);
        assert_eq!(strips.heard(1), Stereo { left: 0.5, right: -0.125 });
    }

    #[test]
    fn a_sample_on_the_leftover_path_is_heard_at_its_own_gains_whatever_its_slot_is_at() {
        let mut strips = at_levels(0.0, 0.0);
        strips.take(Route::Leftover(Gains::both(0.5)), SIDES_APART);
        strips.take(Route::Leftover(PANNED_LEFT), SIDES_APART);
        assert_eq!(strips.leftover(), Stereo { left: 0.75, right: -0.25 });
        assert_eq!(strips.mixed(), Stereo { left: 0.75, right: -0.25 });
    }

    #[test]
    fn the_mix_is_every_strip_heard_and_the_leftover_and_clearing_leaves_silence() {
        let mut strips = at_levels(1.0, 0.5);
        strips.take(Route::Track(0), SIDES_APART);
        strips.take(Route::Track(1), Stereo::centred(1.0));
        strips.take(Route::Leftover(Gains::both(0.25)), Stereo::centred(1.0));
        assert_eq!(strips.mixed(), Stereo { left: 1.25, right: 0.5 });
        strips.clear();
        assert_eq!(strips.mixed(), Stereo::SILENCE);
    }

    #[test]
    fn a_tracks_route_is_heard_at_its_strips_gains_now_and_a_leftover_at_its_own() {
        let strips = at_gains(Gains::UNITY, PANNED_LEFT);
        assert_eq!(strips.gains_of(Route::Track(1)), PANNED_LEFT);
        assert_eq!(strips.gains_of(Route::Leftover(Gains::both(0.25))), Gains::both(0.25));
    }

    #[test]
    fn after_a_load_a_route_finds_its_tracks_new_slot_else_keeps_the_gains_its_slot_had_before_the_load() {
        let mut strips = at_gains(Gains::UNITY, PANNED_LEFT);
        strips.carry_over_to([Gains::both(0.75); LEVEL_SLOTS]);
        assert_eq!(strips.after_a_load(Route::Track(1), Some(0)), Route::Track(0));
        assert_eq!(strips.after_a_load(Route::Track(1), None), Route::Leftover(PANNED_LEFT));
        assert_eq!(strips.after_a_load(Route::Leftover(Gains::both(0.25)), None), Route::Leftover(Gains::both(0.25)));
    }

    #[test]
    fn gains_glide_side_by_side_only_in_the_slots_in_use_and_settle_in_every_slot() {
        let mut strips = at_levels(1.0, 1.0);
        strips.glide_to(|_| PANNED_LEFT, 1);
        assert_eq!(strips.gains()[0].left, 1.0);
        assert!(PANNED_LEFT.right < strips.gains()[0].right && strips.gains()[0].right < 1.0);
        assert_eq!(strips.gains()[1], Gains::UNITY);
        strips.settle_at(|_| Gains::both(0.25));
        assert!(strips.gains().iter().all(|gains| *gains == Gains::both(0.25)));
    }

    #[test]
    fn the_strips_written_as_is_hear_every_slot_at_unity() {
        let strips = ChannelStrips::as_written(SAMPLE_RATE);
        assert!(strips.gains().iter().all(|gains| *gains == Gains::UNITY));
    }
}
