use crate::pan::{Pan, PanLaw};
use crate::solos::Switches;
use crate::strip_mix::StripMix;

pub const BUS_SLOTS: usize = crate::LEVEL_SLOTS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BusId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bus {
    pub id: BusId,
    pub volume: f32,
    pub pan: saw_core::Pan,
    pub reverb_send: saw_core::ReverbSend,
    pub muted: bool,
    pub soloed: bool,
}

impl Bus {
    pub fn new(id: BusId) -> Bus {
        Bus { id, volume: saw_core::REST_VOLUME, pan: saw_core::Pan::CENTRE, reverb_send: saw_core::ReverbSend::NONE, muted: false, soloed: false }
    }

    pub fn of_the_project(bus: &saw_core::Bus) -> Bus {
        let strip = &bus.strip;
        Bus { id: BusId(bus.id.0), volume: strip.volume, pan: strip.pan, reverb_send: strip.reverb_send, muted: strip.muted, soloed: strip.soloed }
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
            .sending(crate::sent_from_the_project(bus.reverb_send))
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

    pub fn freeing(self, done_with: impl Fn(usize, u32) -> bool) -> BusSlots {
        BusSlots { held: std::array::from_fn(|slot| self.held[slot].filter(|&bus| !done_with(slot, bus))) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_new_bus_is_at_rest_on_the_fader_centred_sending_nothing_and_neither_muted_nor_soloed() {
        let bus = Bus::new(BusId(4));
        assert_eq!(bus.volume, saw_core::REST_VOLUME);
        assert_eq!((bus.pan, bus.reverb_send, bus.muted, bus.soloed), (saw_core::Pan::CENTRE, saw_core::ReverbSend::NONE, false, false));
    }
}
