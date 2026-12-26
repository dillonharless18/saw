use crate::used_up_to::UsedUpTo;
use crate::gains::{Gains, level_glide};
use crate::heading::{Destination, Heading};
use crate::ringing_out::RINGING_OUT_AT_ONCE;
use crate::route::{Route, SentAs};
use crate::stereo::Stereo;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripLevels {
    pub gains: Gains,
    pub heading: Heading,
}

impl StripLevels {
    pub const SILENT: StripLevels = StripLevels { gains: Gains::SILENT, heading: Heading::TO_THE_MASTER };
    pub const UNITY: StripLevels = StripLevels { gains: Gains::UNITY, heading: Heading::TO_THE_MASTER };

    pub fn heard(self, signal: Stereo) -> Stereo {
        signal * self.gains
    }

    pub fn headed(self, signal: Stereo) -> [(Destination, Stereo); 2] {
        self.heading.split(self.heard(signal))
    }

    pub fn headed_from(self, signal_for: impl Fn(Destination) -> Stereo) -> [(Destination, Stereo); 2] {
        self.heading.split_from(|to| self.heard(signal_for(to)))
    }
}

const SUMMED_AT_ONCE: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Summed<K, const AT_ONCE: usize = SUMMED_AT_ONCE> {
    sums: [(K, Stereo); AT_ONCE],
    len: usize,
}

impl<K: Copy + PartialEq, const AT_ONCE: usize> Summed<K, AT_ONCE> {
    const fn none(placeholder: K) -> Self {
        Summed { sums: [(placeholder, Stereo::SILENCE); AT_ONCE], len: 0 }
    }

    fn add(&mut self, key: K, heard: Stereo) {
        match self.sums[..self.len].iter_mut().find(|(already, _)| *already == key) {
            Some((_, so_far)) => *so_far = *so_far + heard,
            None if self.len < AT_ONCE => {
                self.sums[self.len] = (key, heard);
                self.len += 1;
            }
            None => {}
        }
    }

    fn add_if_held(&mut self, key: K, heard: Stereo) -> bool {
        let held = self.sums[..self.len].iter_mut().find(|(already, _)| *already == key);
        held.map(|(_, so_far)| *so_far = *so_far + heard).is_some()
    }

    fn sum_of(&self, key: K) -> Option<Stereo> {
        self.each().iter().find(|(held, _)| *held == key).map(|(_, sum)| *sum)
    }

    fn silence_each_sum(&mut self) {
        self.sums[..self.len].iter_mut().for_each(|(_, sum)| *sum = Stereo::SILENCE);
    }

    fn each(&self) -> &[(K, Stereo)] {
        &self.sums[..self.len]
    }

    fn clear(&mut self) {
        self.len = 0;
    }
}

pub struct ChannelStrips<const SLOTS: usize> {
    gains: [Gains; SLOTS],
    levels_before: Box<[StripLevels]>,
    loads: u32,
    headings: [Heading; SLOTS],
    signals: [Stereo; SLOTS],
    in_use: UsedUpTo,
    leftover: Summed<Destination>,
    left_to_send: Summed<SentAs>,
    ringing_out: Summed<SentAs, RINGING_OUT_AT_ONCE>,
    glide: f32,
}

impl<const SLOTS: usize> ChannelStrips<SLOTS> {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            gains: [Gains::SILENT; SLOTS],
            levels_before: vec![StripLevels::SILENT; SLOTS].into_boxed_slice(),
            loads: 0,
            headings: [Heading::TO_THE_MASTER; SLOTS],
            signals: [Stereo::SILENCE; SLOTS],
            in_use: UsedUpTo::NOTHING,
            leftover: Summed::none(Destination::Master),
            left_to_send: Summed::none(SentAs::Nowhere),
            ringing_out: Summed::none(SentAs::Nowhere),
            glide: level_glide(sample_rate),
        }
    }

    pub fn as_written(sample_rate: u32) -> Self {
        let mut strips = Self::new(sample_rate);
        strips.settle_at(|_| Gains::UNITY);
        strips
    }

    pub fn gains(&self) -> &[Gains; SLOTS] {
        &self.gains
    }

    pub fn after_a_load(&self, route: Route, slot_of_its_track: Option<usize>) -> Route {
        route.after_a_load(slot_of_its_track, &self.levels_before, self.loads)
    }

    pub fn carry_over_to(&mut self, gains: [Gains; SLOTS]) {
        for (slot, before) in self.levels_before.iter_mut().enumerate() {
            *before = StripLevels { gains: self.gains[slot], heading: self.headings[slot] };
        }
        self.gains = gains;
        self.loads = self.loads.wrapping_add(1);
    }

    pub fn loads(&self) -> u32 {
        self.loads
    }

    pub fn headings(&self) -> &[Heading; SLOTS] {
        &self.headings
    }

    pub fn head_to(&mut self, headings: [Heading; SLOTS]) {
        self.headings = headings;
    }

    pub fn glide_headings(&mut self, slots: usize) {
        let glide = self.glide;
        glide_each(&mut self.headings, slots, |_, heading: Heading| heading.glided(glide));
    }

    pub fn settle_at(&mut self, target_of: impl Fn(usize) -> Gains) {
        settle_each(&mut self.gains, target_of);
    }

    pub fn glide_to(&mut self, target_of: impl Fn(usize) -> Gains, slots: usize) {
        let glide = self.glide;
        glide_each(&mut self.gains, slots, |slot, gains: Gains| gains.glided_to(target_of(slot), glide));
    }

    pub fn glide_one_to(&mut self, slot: usize, gains: Gains) -> StripLevels {
        self.gains[slot] = self.gains[slot].glided_to(gains, self.glide);
        self.levels_of(slot)
    }

    pub fn clear(&mut self) {
        self.in_use.of_mut(&mut self.signals).fill(Stereo::SILENCE);
        self.leftover.clear();
        self.left_to_send.clear();
        self.ringing_out.silence_each_sum();
    }

    pub fn ring_out_as(&mut self, sent_as: impl Iterator<Item = SentAs>) {
        self.ringing_out.clear();
        sent_as.for_each(|sent_as| self.ringing_out.add(sent_as, Stereo::SILENCE));
    }

    pub fn rung_out_as(&self, sent_as: SentAs) -> Option<Stereo> {
        self.ringing_out.sum_of(sent_as)
    }

    pub fn take(&mut self, route: Route, sample: Stereo) {
        match route {
            Route::Track(slot) => {
                self.signals[slot] = self.signals[slot] + sample;
                self.in_use.mark(slot);
            }
            Route::Leftover(_, sent_as) if self.ringing_out.add_if_held(sent_as, sample) => {}
            Route::Leftover(levels, sent_as) => {
                for (to, heard) in levels.headed(sample) {
                    self.leftover.add(to, heard);
                }
                if let Some(sent_as) = self.still_sent(sent_as) {
                    self.left_to_send.add(sent_as, levels.heard(sample));
                }
            }
        }
    }

    pub fn still_sent(&self, sent_as: SentAs) -> Option<SentAs> {
        (sent_as != SentAs::Nowhere).then_some(sent_as)
    }

    pub fn left_to_send(&self) -> &[(SentAs, Stereo)] {
        self.left_to_send.each()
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
        StripLevels { gains: self.gains[slot], heading: self.headings[slot] }
    }

    pub fn taken_out(&mut self, slot: usize) -> (Stereo, StripLevels) {
        (std::mem::replace(&mut self.signals[slot], Stereo::SILENCE), self.levels_of(slot))
    }

    pub fn heard(&self, slot: usize) -> Stereo {
        self.levels_of(slot).heard(self.signals[slot])
    }

    pub fn leftover(&self) -> Stereo {
        self.leftover.each().iter().map(|(_, heard)| *heard).sum()
    }

    pub fn each_headed(&self) -> impl Iterator<Item = (Destination, Stereo)> + '_ {
        self.sounding().flat_map(|slot| self.levels_of(slot).headed(self.signals[slot])).chain(self.leftover.each().iter().copied())
    }

    pub fn sounding(&self) -> impl Iterator<Item = usize> + '_ {
        self.in_use.places().filter(|slot| self.signals[*slot] != Stereo::SILENCE)
    }

    pub fn mixed(&self) -> Stereo {
        self.in_use.places().map(|slot| self.heard(slot)).sum::<Stereo>() + self.leftover()
    }
}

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
    const SLOTS: usize = crate::LEVEL_SLOTS;
    const SIDES_APART: Stereo = Stereo { left: 0.5, right: -0.25 };
    const PANNED_LEFT: Gains = Gains { left: 1.0, right: 0.5 };

    fn at_gains(first: Gains, second: Gains) -> ChannelStrips<SLOTS> {
        let mut strips = ChannelStrips::<SLOTS>::new(SAMPLE_RATE);
        strips.settle_at(|slot| [first, second].get(slot).copied().unwrap_or(Gains::SILENT));
        strips
    }

    #[test]
    fn a_bank_of_as_many_strips_as_tracks_mixes_and_clears_up_to_the_last_strip_written_and_heads_only_those_that_sound_and_no_silent_leftover() {
        let mut strips = ChannelStrips::<SLOTS>::new(SAMPLE_RATE);
        strips.settle_at(|_| Gains::UNITY);
        strips.take(Route::Track(SLOTS - 1), SIDES_APART);
        strips.take(Route::Track(2), SIDES_APART);

        assert_eq!(strips.sounding().collect::<Vec<_>>(), vec![2, SLOTS - 1]);
        assert_eq!((strips.mixed(), strips.each_headed().count()), (SIDES_APART + SIDES_APART, 2 * 2));
        strips.clear();
        assert_eq!((strips.sounding().count(), strips.mixed()), (0, Stereo::SILENCE));
    }

    fn at_levels(first: f32, second: f32) -> ChannelStrips<SLOTS> {
        at_gains(Gains::both(first), Gains::both(second))
    }

    fn at(gains: Gains) -> StripLevels {
        StripLevels { gains, heading: Heading::TO_THE_MASTER }
    }

    #[test]
    fn a_leftover_sound_whose_deleted_track_rings_out_is_summed_for_its_chain_and_neither_heard_nor_sent_here() {
        let mut strips = at_levels(1.0, 1.0);
        let ringing = SentAs::Deleted { slot: 1, at_load: 3 };
        let other = SentAs::Deleted { slot: 0, at_load: 3 };
        strips.ring_out_as([ringing].into_iter());

        strips.take(Route::Leftover(at(Gains::both(0.5)), ringing), SIDES_APART);
        strips.take(Route::Leftover(at(Gains::both(0.5)), ringing), SIDES_APART);
        strips.take(Route::Leftover(at(Gains::both(0.5)), other), SIDES_APART);

        assert_eq!(strips.rung_out_as(ringing), Some(SIDES_APART + SIDES_APART));
        assert_eq!((strips.leftover(), strips.left_to_send()), (SIDES_APART * 0.5, &[(other, SIDES_APART * 0.5)][..]));
        strips.clear();
        assert_eq!(strips.rung_out_as(ringing), Some(Stereo::SILENCE), "cleared each frame, still held");
        strips.ring_out_as(std::iter::empty());
        assert_eq!(strips.rung_out_as(ringing), None);
    }

    fn left(gains: Gains) -> Route {
        Route::Leftover(at(gains), SentAs::Nowhere)
    }

    #[test]
    fn a_leftover_sample_is_kept_to_send_as_its_track_sends_or_as_its_deleted_track_did_through_later_loads() {
        let mut strips = at_levels(1.0, 1.0);
        strips.carry_over_to([Gains::UNITY; SLOTS]);
        let deleted = SentAs::Deleted { slot: 3, at_load: strips.loads() };
        strips.take(Route::Leftover(at(Gains::both(0.5)), SentAs::Track(1)), SIDES_APART);
        strips.take(Route::Leftover(StripLevels::UNITY, SentAs::Track(1)), SIDES_APART);
        strips.take(Route::Leftover(StripLevels::UNITY, deleted), SIDES_APART);
        strips.take(left(Gains::UNITY), SIDES_APART);
        assert_eq!(strips.left_to_send(), &[(SentAs::Track(1), SIDES_APART * 1.5), (deleted, SIDES_APART)]);
        assert_eq!(strips.leftover(), SIDES_APART * 3.5);

        strips.clear();
        assert!(strips.left_to_send().is_empty());
        strips.carry_over_to([Gains::UNITY; SLOTS]);
        strips.take(Route::Leftover(StripLevels::UNITY, deleted), SIDES_APART);
        assert_eq!(strips.left_to_send(), &[(deleted, SIDES_APART)], "a later load keeps what the deletion sent");
    }

    #[test]
    fn a_leftover_sample_is_heard_where_its_levels_head_it() {
        let mut strips = at_levels(1.0, 1.0);
        let crossing = Heading::settled_at(Destination::Bus(2)).turned_to(Destination::Bus(5));
        strips.take(Route::Leftover(StripLevels { gains: Gains::both(0.5), heading: Heading::settled_at(Destination::Bus(2)) }, SentAs::Nowhere), SIDES_APART);
        strips.take(Route::Leftover(StripLevels { gains: Gains::UNITY, heading: crossing }, SentAs::Nowhere), SIDES_APART);

        assert_eq!(summed_at(&strips, Destination::Bus(2)), SIDES_APART * 1.5);
        assert_eq!((summed_at(&strips, Destination::Bus(5)), summed_at(&strips, Destination::Master)), (Stereo::SILENCE, Stereo::SILENCE));
        assert_eq!(strips.left_to_send(), &[]);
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
        strips.take(left(Gains::both(0.5)), SIDES_APART);
        strips.take(left(PANNED_LEFT), SIDES_APART);
        assert_eq!(strips.leftover(), Stereo { left: 0.75, right: -0.25 });
        assert_eq!(strips.mixed(), Stereo { left: 0.75, right: -0.25 });
    }

    #[test]
    fn the_mix_is_every_strip_heard_and_the_leftover_and_clearing_leaves_silence() {
        let mut strips = at_levels(1.0, 0.5);
        strips.take(Route::Track(0), SIDES_APART);
        strips.take(Route::Track(1), Stereo::centred(1.0));
        strips.take(left(Gains::both(0.25)), Stereo::centred(1.0));
        assert_eq!(strips.mixed(), Stereo { left: 1.25, right: 0.5 });
        strips.clear();
        assert_eq!(strips.mixed(), Stereo::SILENCE);
    }

    #[test]
    fn after_a_load_a_route_finds_its_tracks_new_slot_else_keeps_the_gains_and_heading_its_slot_had_before_the_load() {
        let mut strips = at_gains(Gains::UNITY, PANNED_LEFT);
        let on_a_bus = Heading::settled_at(Destination::Bus(4));
        strips.head_to(std::array::from_fn(|slot| if slot == 1 { on_a_bus } else { Heading::TO_THE_MASTER }));
        strips.carry_over_to([Gains::both(0.75); SLOTS]);
        strips.head_to([Heading::TO_THE_MASTER; SLOTS]);
        let before = StripLevels { gains: PANNED_LEFT, heading: on_a_bus };
        assert_eq!(strips.after_a_load(Route::Track(1), Some(0)), Route::Track(0));
        assert_eq!(strips.after_a_load(Route::Track(1), None), Route::Leftover(before, SentAs::Deleted { slot: 1, at_load: strips.loads() }));
        assert_eq!(strips.after_a_load(left(Gains::both(0.25)), None), left(Gains::both(0.25)));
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
    fn one_strip_glides_its_gains_as_every_strip_does_and_the_others_stay() {
        let (mut one, mut every) = (at_levels(1.0, 1.0), at_levels(1.0, 1.0));
        let levels = one.glide_one_to(1, PANNED_LEFT);
        every.glide_to(|_| PANNED_LEFT, 2);
        assert_eq!(levels, every.levels_of(1));
        assert_eq!(one.gains()[1], every.gains()[1]);
        assert_eq!(one.gains()[0], Gains::UNITY);
    }

    #[test]
    fn a_strip_taken_out_gives_its_signal_and_levels_and_is_heard_no_more() {
        let mut strips = at_gains(Gains::UNITY, PANNED_LEFT);
        strips.take(Route::Track(1), SIDES_APART);
        strips.take(Route::Track(0), SIDES_APART);

        assert_eq!(strips.taken_out(1), (SIDES_APART, StripLevels { gains: PANNED_LEFT, heading: Heading::TO_THE_MASTER }));
        assert_eq!(strips.mixed(), SIDES_APART);
        assert_eq!(strips.taken_out(1).0, Stereo::SILENCE);
    }

    fn summed_at(strips: &ChannelStrips<SLOTS>, at: Destination) -> Stereo {
        strips.each_headed().filter(|(to, _)| *to == at).map(|(_, heard)| heard).sum()
    }

    #[test]
    fn each_strip_is_heard_where_it_heads_and_the_leftover_path_on_the_master() {
        let mut strips = at_gains(Gains::UNITY, PANNED_LEFT);
        let mut headings = [Heading::TO_THE_MASTER; SLOTS];
        headings[1] = Heading::settled_at(Destination::Bus(4));
        strips.head_to(headings);
        strips.take(Route::Track(0), SIDES_APART);
        strips.take(Route::Track(1), SIDES_APART);
        strips.take(left(Gains::both(0.5)), SIDES_APART);

        assert_eq!(summed_at(&strips, Destination::Master), SIDES_APART + SIDES_APART * 0.5);
        assert_eq!(summed_at(&strips, Destination::Bus(4)), strips.heard(1));
        assert_eq!(strips.taken_out(1).1.heading, headings[1]);
    }

    #[test]
    fn headings_glide_across_only_in_the_slots_in_use() {
        let mut strips = at_levels(1.0, 1.0);
        let turned = Heading::TO_THE_MASTER.turned_to(Destination::Bus(0));
        strips.head_to([turned; SLOTS]);
        strips.glide_headings(1);
        assert_eq!(strips.headings()[0], turned.glided(level_glide(SAMPLE_RATE)));
        assert_eq!(strips.headings()[1], turned);
    }

    #[test]
    fn the_strips_written_as_is_hear_every_slot_at_unity() {
        let strips = ChannelStrips::<SLOTS>::as_written(SAMPLE_RATE);
        assert!(strips.gains().iter().all(|gains| *gains == Gains::UNITY));
    }
}
