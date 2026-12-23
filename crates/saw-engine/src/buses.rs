use crate::pan::{Pan, PanLaw};
use crate::solos::Switches;
use crate::strip_mix::StripMix;

pub const BUS_SLOTS: usize = saw_core::MAX_BUSES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BusId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bus {
    pub id: BusId,
    pub volume: f32,
    pub pan: saw_core::Pan,
    pub muted: bool,
    pub soloed: bool,
}

impl Bus {
    pub fn new(id: BusId) -> Bus {
        Bus { id, volume: saw_core::REST_VOLUME, pan: saw_core::Pan::CENTRE, muted: false, soloed: false }
    }

    pub fn of_the_project(bus: &saw_core::Bus) -> Bus {
        let strip = &bus.strip;
        Bus { id: BusId(bus.id.0), volume: strip.volume, pan: strip.pan, muted: strip.muted, soloed: strip.soloed }
    }
}

pub(crate) fn buses_of(project: &saw_core::Project) -> Vec<Bus> {
    project.buses().iter().map(Bus::of_the_project).collect()
}

pub(crate) fn outputs_of(project: &saw_core::Project) -> Vec<(saw_core::TrackId, BusId)> {
    project.tracks().iter().filter_map(|track| track.output.bus().map(|bus| (track.id, BusId(bus.0)))).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BusMix {
    pub bus: u32,
    pub strip: StripMix,
}

impl BusMix {
    pub fn of(bus: &Bus) -> BusMix {
        let strip = StripMix::panned(saw_core::level_of_the_fader(bus.volume), PanLaw::Balance, Pan::of_the_project(bus.pan))
            .switched(Switches { muted: bus.muted, soloed: bus.soloed });
        BusMix { bus: bus.id.0, strip }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BusSlots {
    held: [Option<u32>; BUS_SLOTS],
}

impl BusSlots {
    pub const NONE_HELD: BusSlots = BusSlots { held: [None; BUS_SLOTS] };

    pub fn slot_of(&self, bus: u32) -> Option<usize> {
        self.held.iter().position(|held| *held == Some(bus))
    }

    pub fn held_in(&self, slot: usize) -> Option<u32> {
        self.held[slot]
    }

    pub fn in_use(&self) -> usize {
        self.held.iter().rposition(Option::is_some).map_or(0, |last| last + 1)
    }

    pub fn each_held(&self) -> impl Iterator<Item = Option<u32>> + '_ {
        self.held.iter().copied()
    }

    pub fn holding(self, buses: impl Iterator<Item = u32>) -> BusSlots {
        let mut slots = self;
        for bus in buses {
            if slots.slot_of(bus).is_some() {
                continue;
            }
            if let Some(free) = slots.held.iter().position(Option::is_none) {
                slots.held[free] = Some(bus);
            }
        }
        slots
    }

    pub fn in_the_order(&self, buses: impl Iterator<Item = u32>, feeding: impl Iterator<Item = (usize, usize)> + Clone) -> BusOrder {
        let mut as_listed = BusOrder::NONE;
        buses.filter_map(|bus| self.slot_of(bus)).for_each(|slot| as_listed.add(slot));
        (0..BUS_SLOTS).filter(|slot| self.held[*slot].is_some()).for_each(|slot| as_listed.add(slot));
        let waves = waves_of(feeding);
        let mut order = BusOrder { waves, ..BusOrder::NONE };
        for wave in 0..BUS_SLOTS {
            as_listed.each().filter(|slot| waves[*slot] == wave).for_each(|slot| order.add(slot));
        }
        order
    }

    pub fn freeing(self, done_with: impl Fn(usize, u32) -> bool) -> BusSlots {
        BusSlots { held: std::array::from_fn(|slot| self.held[slot].filter(|&bus| !done_with(slot, bus))) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BusOrder {
    slots: [usize; BUS_SLOTS],
    placed: [bool; BUS_SLOTS],
    len: usize,
    waves: [usize; BUS_SLOTS],
}

impl BusOrder {
    const NONE: BusOrder = BusOrder { slots: [0; BUS_SLOTS], placed: [false; BUS_SLOTS], len: 0, waves: [0; BUS_SLOTS] };

    pub fn each(&self) -> impl Iterator<Item = usize> + '_ {
        self.slots[..self.len].iter().copied()
    }

    pub fn in_waves(&self) -> impl Iterator<Item = &[usize]> + '_ {
        self.slots[..self.len].chunk_by(|first, next| self.waves[*first] == self.waves[*next])
    }

    fn add(&mut self, slot: usize) {
        if !self.placed[slot] {
            self.placed[slot] = true;
            self.slots[self.len] = slot;
            self.len += 1;
        }
    }
}

fn waves_of(feeding: impl Iterator<Item = (usize, usize)> + Clone) -> [usize; BUS_SLOTS] {
    let mut waves = [0; BUS_SLOTS];
    for _ in 0..BUS_SLOTS {
        let mut moved = false;
        for (from, to) in feeding.clone().filter(|(from, to)| from != to) {
            let after = waves[from] + 1;
            if waves[to] < after && after < BUS_SLOTS {
                waves[to] = after;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    waves
}

pub(crate) fn latency_reached_from_each(latencies: &[u64; BUS_SLOTS], feeding: impl Iterator<Item = (usize, usize)> + Clone) -> [u64; BUS_SLOTS] {
    let mut reached = *latencies;
    for _ in 0..BUS_SLOTS {
        let mut moved = false;
        for (from, to) in feeding.clone().filter(|(from, to)| from != to) {
            let through_it = latencies[from].saturating_add(reached[to]);
            if reached[from] < through_it {
                reached[from] = through_it;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    reached
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Feeding {
    feeds: [u64; BUS_SLOTS],
}

impl Feeding {
    pub fn of(pairs: impl Iterator<Item = (usize, usize)>) -> Feeding {
        let mut feeds = [0; BUS_SLOTS];
        for (from, to) in pairs.filter(|(from, to)| *from < BUS_SLOTS && *to < BUS_SLOTS) {
            feeds[from] |= 1 << to;
        }
        Feeding { feeds }
    }

    pub fn each(&self) -> impl Iterator<Item = (usize, usize)> + Clone + '_ {
        self.feeds.iter().enumerate().flat_map(|(from, feeds)| SlotsIn(*feeds).map(move |to| (from, to)))
    }
}

const _: () = assert!(BUS_SLOTS <= u64::BITS as usize);

#[derive(Debug, Clone, Copy)]
struct SlotsIn(u64);

impl Iterator for SlotsIn {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let slot = usize::try_from(self.0.trailing_zeros()).ok().filter(|slot| *slot < BUS_SLOTS)?;
        self.0 &= self.0 - 1;
        Some(slot)
    }
}

pub(crate) fn held_back_by(ahead: u64, reached_where_it_goes: u64) -> u64 {
    ahead.saturating_sub(reached_where_it_goes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bus_ahead_holds_back_what_goes_where_less_is_reached_by_the_difference_and_never_less_than_none() {
        assert_eq!(held_back_by(300, 0), 300);
        assert_eq!(held_back_by(300, 120), 180);
        assert_eq!(held_back_by(120, 300), 0);
    }

    fn latencies(each: &[(usize, u64)]) -> [u64; BUS_SLOTS] {
        let mut latencies = [0; BUS_SLOTS];
        each.iter().for_each(|&(slot, latency)| latencies[slot] = latency);
        latencies
    }

    #[test]
    fn feeding_names_each_pair_of_slots_once_from_the_lowest_and_leaves_out_slots_past_the_last() {
        let feeding = Feeding::of([(3, 1), (0, 63), (3, 1), (0, 2), (BUS_SLOTS, 0), (1, BUS_SLOTS)].into_iter());
        assert_eq!(feeding.each().collect::<Vec<_>>(), vec![(0, 2), (0, 63), (3, 1)]);
    }

    #[test]
    fn a_bus_sending_nowhere_reaches_only_its_own_latency() {
        let reached = latency_reached_from_each(&latencies(&[(0, 30), (2, 5)]), std::iter::empty());
        assert_eq!(reached[..3], [30, 0, 5]);
    }

    #[test]
    fn a_bus_reaches_its_own_latency_and_the_most_any_bus_it_sends_to_reaches() {
        let feeding = [(0, 1), (1, 2)];
        let reached = latency_reached_from_each(&latencies(&[(1, 10), (2, 300)]), feeding.iter().copied());
        assert_eq!(reached[..3], [310, 310, 300]);
    }

    #[test]
    fn a_bus_reaching_one_latent_bus_by_two_routes_reaches_the_later_route() {
        let feeding = [(0, 1), (0, 2), (1, 3), (2, 3)];
        let reached = latency_reached_from_each(&latencies(&[(2, 120), (3, 300)]), feeding.iter().copied());
        assert_eq!(reached[..4], [420, 300, 420, 300]);
    }

    #[test]
    fn a_loop_passing_for_one_run_goes_round_once_a_pass_and_stops_after_a_pass_for_each_slot() {
        let feeding = [(0, 1), (1, 0)];
        let reached = latency_reached_from_each(&latencies(&[(0, 7), (1, 3)]), feeding.iter().copied());
        let round_the_loop = (7 + 3) * BUS_SLOTS as u64;
        assert_eq!(reached[..2], [round_the_loop, round_the_loop + 3]);
    }

    #[test]
    fn each_new_bus_takes_the_first_free_slot_and_a_bus_already_held_keeps_its_own() {
        let slots = BusSlots::NONE_HELD.holding([7, 3].into_iter());
        assert_eq!((slots.slot_of(7), slots.slot_of(3), slots.in_use()), (Some(0), Some(1), 2));
        let again = slots.freeing(|_, bus| bus == 7).holding([3, 9].into_iter());
        assert_eq!((again.slot_of(3), again.slot_of(9), again.slot_of(7)), (Some(1), Some(0), None));
    }

    #[test]
    fn a_bus_gone_from_the_sequence_keeps_its_slot_until_freed() {
        let slots = BusSlots::NONE_HELD.holding([5, 6].into_iter()).holding([6].into_iter());
        assert_eq!((slots.held_in(0), slots.slot_of(6)), (Some(5), Some(1)));
        assert_eq!(slots.freeing(|slot, _| slot == 0).holding([8].into_iter()).slot_of(8), Some(0));
    }

    #[test]
    fn buses_past_the_last_slot_hold_none() {
        let slots = BusSlots::NONE_HELD.holding(0..(BUS_SLOTS as u32 + 2));
        assert_eq!(slots.in_use(), BUS_SLOTS);
        assert_eq!(slots.slot_of(BUS_SLOTS as u32), None);
    }

    #[test]
    fn the_buses_are_worked_in_the_sequences_order_then_those_gone_from_it_in_slot_order() {
        let slots = BusSlots::NONE_HELD.holding([7, 3, 5, 8].into_iter()).freeing(|_, bus| bus == 3);
        let order: Vec<usize> = slots.in_the_order([8, 7].into_iter(), std::iter::empty()).each().collect();
        assert_eq!(order, vec![3, 0, 2]);
    }

    #[test]
    fn a_bus_the_sequence_names_without_a_slot_is_not_worked() {
        let slots = BusSlots::NONE_HELD.holding([4].into_iter());
        assert_eq!(slots.in_the_order([9, 4].into_iter(), std::iter::empty()).each().collect::<Vec<_>>(), vec![0]);
        assert_eq!(BusSlots::NONE_HELD.in_the_order([9].into_iter(), std::iter::empty()).each().count(), 0);
    }

    fn waves(order: &BusOrder) -> Vec<Vec<usize>> {
        order.in_waves().map(<[usize]>::to_vec).collect()
    }

    #[test]
    fn a_bus_is_worked_after_every_bus_that_sends_to_it_and_buses_fed_by_none_come_first_in_the_sequences_order() {
        let slots = BusSlots::NONE_HELD.holding([10, 11, 12, 13].into_iter());
        let order = slots.in_the_order([10, 11, 12, 13].into_iter(), [(2, 0), (0, 1)].into_iter());
        assert_eq!(waves(&order), vec![vec![2, 3], vec![0], vec![1]]);
    }

    #[test]
    fn a_bus_fed_by_two_comes_after_the_later_of_them() {
        let slots = BusSlots::NONE_HELD.holding([10, 11, 12, 13].into_iter());
        let order = slots.in_the_order([13, 12, 11, 10].into_iter(), [(3, 1), (1, 0), (2, 0)].into_iter());
        assert_eq!(waves(&order), vec![vec![3, 2], vec![1], vec![0]]);
    }

    #[test]
    fn with_no_bus_feeding_another_every_bus_is_in_one_wave_as_listed() {
        let slots = BusSlots::NONE_HELD.holding([10, 11].into_iter());
        assert_eq!(waves(&slots.in_the_order([11, 10].into_iter(), std::iter::empty())), vec![vec![1, 0]]);
        assert_eq!(waves(&BusSlots::NONE_HELD.in_the_order(std::iter::empty(), std::iter::empty())), Vec::<Vec<usize>>::new());
    }

    #[test]
    fn a_loop_passing_for_one_run_still_gives_every_bus_one_place() {
        let slots = BusSlots::NONE_HELD.holding([10, 11, 12].into_iter());
        let order = slots.in_the_order([10, 11, 12].into_iter(), [(0, 1), (1, 0), (2, 2)].into_iter());
        assert_eq!(order, slots.in_the_order([10, 11, 12].into_iter(), [(0, 1), (1, 0), (2, 2)].into_iter()));
        let mut each: Vec<usize> = order.each().collect();
        each.sort_unstable();
        assert_eq!(each, vec![0, 1, 2]);
    }

    #[test]
    fn a_new_bus_is_at_rest_on_the_fader_centred_and_neither_muted_nor_soloed() {
        let bus = Bus::new(BusId(4));
        assert_eq!(bus.volume, saw_core::REST_VOLUME);
        assert_eq!((bus.pan, bus.muted, bus.soloed), (saw_core::Pan::CENTRE, false, false));
    }
}
