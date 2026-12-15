use crate::LEVEL_SLOTS;
use crate::gains::{Gains, glided, level_glide};
use crate::heading::{Destination, Heading};
use crate::route::Route;
use crate::stereo::Stereo;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripLevels {
    pub gains: Gains,
    pub send: f32,
    pub heading: Heading,
}

impl StripLevels {
    pub const SILENT: StripLevels = StripLevels { gains: Gains::SILENT, send: NOTHING_SENT, heading: Heading::TO_THE_MASTER };
    pub const UNITY: StripLevels = StripLevels { gains: Gains::UNITY, send: NOTHING_SENT, heading: Heading::TO_THE_MASTER };

    pub fn heard(self, signal: Stereo) -> Stereo {
        signal * self.gains
    }

    pub fn sent(self, signal: Stereo) -> f32 {
        signal.mixed_down() * self.send
    }

    pub fn headed(self, signal: Stereo) -> [(Destination, Stereo); 2] {
        self.heading.split(self.heard(signal))
    }
}

pub struct ChannelStrips {
    gains: [Gains; LEVEL_SLOTS],
    gains_before: [Gains; LEVEL_SLOTS],
    sends: [f32; LEVEL_SLOTS],
    headings: [Heading; LEVEL_SLOTS],
    signals: [Stereo; LEVEL_SLOTS],
    leftover: Stereo,
    glide: f32,
}

impl ChannelStrips {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            gains: [Gains::SILENT; LEVEL_SLOTS],
            gains_before: [Gains::SILENT; LEVEL_SLOTS],
            sends: [NOTHING_SENT; LEVEL_SLOTS],
            headings: [Heading::TO_THE_MASTER; LEVEL_SLOTS],
            signals: [Stereo::SILENCE; LEVEL_SLOTS],
            leftover: Stereo::SILENCE,
            glide: level_glide(sample_rate),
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

    pub fn sends(&self) -> &[f32; LEVEL_SLOTS] {
        &self.sends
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

    pub fn carry_sends_over_to(&mut self, sends: [f32; LEVEL_SLOTS]) {
        self.sends = sends;
    }

    pub fn headings(&self) -> &[Heading; LEVEL_SLOTS] {
        &self.headings
    }

    pub fn head_to(&mut self, headings: [Heading; LEVEL_SLOTS]) {
        self.headings = headings;
    }

    pub fn glide_headings(&mut self, slots: usize) {
        let glide = self.glide;
        glide_each(&mut self.headings, slots, |_, heading: Heading| heading.glided(glide));
    }

    pub fn settle_at(&mut self, target_of: impl Fn(usize) -> Gains) {
        settle_each(&mut self.gains, target_of);
    }

    pub fn settle_sends_at(&mut self, target_of: impl Fn(usize) -> f32) {
        settle_each(&mut self.sends, target_of);
    }

    pub fn glide_to(&mut self, target_of: impl Fn(usize) -> Gains, slots: usize) {
        let glide = self.glide;
        glide_each(&mut self.gains, slots, |slot, gains: Gains| gains.glided_to(target_of(slot), glide));
    }

    pub fn glide_sends_to(&mut self, target_of: impl Fn(usize) -> f32, slots: usize) {
        let glide = self.glide;
        glide_each(&mut self.sends, slots, |slot, send| glided(send, target_of(slot), glide));
    }

    pub fn glide_one_to(&mut self, slot: usize, target: StripLevels) -> StripLevels {
        self.gains[slot] = self.gains[slot].glided_to(target.gains, self.glide);
        self.sends[slot] = glided(self.sends[slot], target.send, self.glide);
        self.levels_of(slot)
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

    pub fn signal(&self, slot: usize) -> Stereo {
        self.signals[slot]
    }

    pub fn levels_of(&self, slot: usize) -> StripLevels {
        StripLevels { gains: self.gains[slot], send: self.sends[slot], heading: self.headings[slot] }
    }

    pub fn taken_out(&mut self, slot: usize) -> (Stereo, StripLevels) {
        (std::mem::replace(&mut self.signals[slot], Stereo::SILENCE), self.levels_of(slot))
    }

    pub fn heard(&self, slot: usize) -> Stereo {
        self.levels_of(slot).heard(self.signals[slot])
    }

    pub fn leftover(&self) -> Stereo {
        self.leftover
    }

    pub fn each_headed(&self) -> impl Iterator<Item = (Destination, Stereo)> + '_ {
        let leftover = std::iter::once((Destination::Master, self.leftover));
        (0..LEVEL_SLOTS).flat_map(|slot| self.levels_of(slot).headed(self.signals[slot])).chain(leftover)
    }

    pub fn mixed(&self) -> Stereo {
        (0..LEVEL_SLOTS).map(|slot| self.heard(slot)).sum::<Stereo>() + self.leftover()
    }

    pub fn sent_from(&self, slot: usize) -> f32 {
        self.levels_of(slot).sent(self.signals[slot])
    }

    pub fn sent(&self) -> f32 {
        (0..LEVEL_SLOTS).map(|slot| self.sent_from(slot)).sum()
    }
}

pub const NOTHING_SENT: f32 = 0.0;

fn settle_each<T>(each_slot: &mut [T], target_of: impl Fn(usize) -> T) {
    for (slot, value) in each_slot.iter_mut().enumerate() {
        *value = target_of(slot);
    }
}

fn glide_each<T: Copy>(each_slot: &mut [T], slots: usize, glided: impl Fn(usize, T) -> T) {
    for (slot, value) in each_slot.iter_mut().take(slots).enumerate() {
        *value = glided(slot, *value);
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

    fn sending(first: f32, second: f32) -> ChannelStrips {
        let mut strips = at_gains(Gains::UNITY, PANNED_LEFT);
        strips.settle_sends_at(|slot| [first, second].get(slot).copied().unwrap_or(NOTHING_SENT));
        strips
    }

    #[test]
    fn a_strip_sends_its_signal_mixed_down_to_one_side_at_its_send_whatever_its_pan() {
        let mut strips = sending(0.5, 0.25);
        strips.take(Route::Track(0), SIDES_APART);
        strips.take(Route::Track(1), SIDES_APART);
        assert_eq!(strips.sent_from(0), SIDES_APART.mixed_down() * 0.5);
        assert_eq!(strips.sent_from(1), SIDES_APART.mixed_down() * 0.25);
        assert_eq!(strips.sent(), SIDES_APART.mixed_down() * 0.75);
    }

    #[test]
    fn a_strip_that_sends_nothing_and_the_leftover_path_send_nothing() {
        let mut strips = sending(NOTHING_SENT, 1.0);
        strips.take(Route::Track(0), SIDES_APART);
        strips.take(Route::Leftover(Gains::UNITY), SIDES_APART);
        assert_eq!(strips.sent(), 0.0);
        strips.take(Route::Track(1), SIDES_APART);
        strips.clear();
        assert_eq!(strips.sent(), 0.0);
    }

    #[test]
    fn sends_glide_like_gains_only_in_the_slots_in_use_settle_in_every_slot_and_are_carried_over_as_given() {
        let mut strips = sending(1.0, 1.0);
        strips.glide_sends_to(|_| 0.0, 1);
        assert!(0.0 < strips.sends()[0] && strips.sends()[0] < 1.0);
        assert_eq!(strips.sends()[1], 1.0);
        strips.settle_sends_at(|_| 0.25);
        assert!(strips.sends().iter().all(|send| *send == 0.25));
        strips.carry_sends_over_to([0.5; LEVEL_SLOTS]);
        assert!(strips.sends().iter().all(|send| *send == 0.5));
    }

    #[test]
    fn one_strip_glides_its_gains_and_send_as_every_strip_does_and_the_others_stay() {
        let target = StripLevels { gains: PANNED_LEFT, send: 0.0, heading: Heading::TO_THE_MASTER };
        let (mut one, mut every) = (sending(1.0, 1.0), sending(1.0, 1.0));
        let levels = one.glide_one_to(1, target);
        every.glide_to(|_| PANNED_LEFT, 2);
        every.glide_sends_to(|_| 0.0, 2);
        assert_eq!(levels, every.levels_of(1));
        assert_eq!((one.gains()[1], one.sends()[1]), (every.gains()[1], every.sends()[1]));
        assert_eq!((one.gains()[0], one.sends()[0]), (Gains::UNITY, 1.0));
    }

    #[test]
    fn a_strip_taken_out_gives_its_signal_and_levels_and_is_heard_and_sent_no_more() {
        let mut strips = sending(0.5, 0.25);
        strips.take(Route::Track(1), SIDES_APART);
        strips.take(Route::Track(0), SIDES_APART);

        assert_eq!(strips.taken_out(1), (SIDES_APART, StripLevels { gains: PANNED_LEFT, send: 0.25, heading: Heading::TO_THE_MASTER }));
        assert_eq!(strips.mixed(), SIDES_APART);
        assert_eq!(strips.sent(), SIDES_APART.mixed_down() * 0.5);
        assert_eq!(strips.taken_out(1).0, Stereo::SILENCE);
    }

    #[test]
    fn new_strips_send_nothing() {
        assert!(ChannelStrips::new(SAMPLE_RATE).sends().iter().all(|send| *send == NOTHING_SENT));
        assert!(ChannelStrips::as_written(SAMPLE_RATE).sends().iter().all(|send| *send == NOTHING_SENT));
    }

    fn summed_at(strips: &ChannelStrips, at: Destination) -> Stereo {
        strips.each_headed().filter(|(to, _)| *to == at).map(|(_, heard)| heard).sum()
    }

    #[test]
    fn each_strip_is_heard_where_it_heads_and_the_leftover_path_on_the_master() {
        let mut strips = at_gains(Gains::UNITY, PANNED_LEFT);
        let mut headings = [Heading::TO_THE_MASTER; LEVEL_SLOTS];
        headings[1] = Heading::settled_at(Destination::Bus(4));
        strips.head_to(headings);
        strips.take(Route::Track(0), SIDES_APART);
        strips.take(Route::Track(1), SIDES_APART);
        strips.take(Route::Leftover(Gains::both(0.5)), SIDES_APART);

        assert_eq!(summed_at(&strips, Destination::Master), SIDES_APART + SIDES_APART * 0.5);
        assert_eq!(summed_at(&strips, Destination::Bus(4)), strips.heard(1));
        assert_eq!(strips.taken_out(1).1.heading, headings[1]);
    }

    #[test]
    fn headings_glide_across_only_in_the_slots_in_use() {
        let mut strips = at_levels(1.0, 1.0);
        let turned = Heading::TO_THE_MASTER.turned_to(Destination::Bus(0));
        strips.head_to([turned; LEVEL_SLOTS]);
        strips.glide_headings(1);
        assert_eq!(strips.headings()[0], turned.glided(level_glide(SAMPLE_RATE)));
        assert_eq!(strips.headings()[1], turned);
    }

    #[test]
    fn the_strips_written_as_is_hear_every_slot_at_unity() {
        let strips = ChannelStrips::as_written(SAMPLE_RATE);
        assert!(strips.gains().iter().all(|gains| *gains == Gains::UNITY));
    }
}
