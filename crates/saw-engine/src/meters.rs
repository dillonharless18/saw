use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use saw_core::TrackId;

use crate::buses::BusId;
use crate::stereo::Stereo;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackLevel {
    pub track: TrackId,
    pub peak: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BusLevel {
    pub bus: BusId,
    pub peak: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasterLevel {
    pub left: f32,
    pub right: f32,
}

impl MasterLevel {
    pub const SILENT: MasterLevel = MasterLevel { left: SILENT, right: SILENT };

    pub fn reaching(self, frame: Stereo) -> MasterLevel {
        MasterLevel { left: self.left.max(frame.left.abs()), right: self.right.max(frame.right.abs()) }
    }

    pub fn handed_to(&mut self, meter: &MasterMeter) {
        meter.publish(*self);
        *self = MasterLevel::SILENT;
    }
}

pub struct MasterMeter {
    left: AtomicU32,
    right: AtomicU32,
}

impl Default for MasterMeter {
    fn default() -> Self {
        Self { left: AtomicU32::new(SILENT.to_bits()), right: AtomicU32::new(SILENT.to_bits()) }
    }
}

impl MasterMeter {
    fn publish(&self, heard: MasterLevel) {
        raise(&self.left, heard.left);
        raise(&self.right, heard.right);
    }

    pub fn take(&self) -> MasterLevel {
        let taken = |side: &AtomicU32| f32::from_bits(side.swap(SILENT.to_bits(), Ordering::Relaxed));
        MasterLevel { left: taken(&self.left), right: taken(&self.right) }
    }
}

fn raise(side: &AtomicU32, peak: f32) {
    side.update(Ordering::Relaxed, Ordering::Relaxed, |bits| f32::from_bits(bits).max(peak).to_bits());
}

pub fn loudest_side(frame: Stereo) -> f32 {
    frame.left.abs().max(frame.right.abs())
}

pub struct PeaksSoFar<const SLOTS: usize> {
    peaks: [f32; SLOTS],
}

impl<const SLOTS: usize> Default for PeaksSoFar<SLOTS> {
    fn default() -> Self {
        Self { peaks: [SILENT; SLOTS] }
    }
}

impl<const SLOTS: usize> PeaksSoFar<SLOTS> {
    pub fn reach(&mut self, slot: usize, frame: Stereo) {
        self.peaks[slot] = self.peaks[slot].max(loudest_side(frame));
    }

    pub fn handed_to(&mut self, meters: &Meters<SLOTS>, tracks: impl Iterator<Item = u32>) {
        meters.publish(tracks, &self.peaks);
        self.peaks = [SILENT; SLOTS];
    }
}

pub struct Meters<const SLOTS: usize> {
    slots: [AtomicU64; SLOTS],
}

const SILENT: f32 = 0.0;
pub(crate) const NO_TRACK: u32 = u32::MAX;
const UNHEARD: u64 = held(NO_TRACK, SILENT);

const fn held(track: u32, peak: f32) -> u64 {
    ((track as u64) << 32) | peak.to_bits() as u64
}

fn track_of(word: u64) -> u32 {
    (word >> 32) as u32
}

fn peak_of(word: u64) -> f32 {
    f32::from_bits(word as u32)
}

fn raised(word: u64, track: u32, peak: f32) -> u64 {
    let so_far = if track_of(word) == track { peak_of(word) } else { SILENT };
    held(track, so_far.max(peak))
}

fn taken(word: u64) -> u64 {
    held(track_of(word), SILENT)
}

impl<const SLOTS: usize> Default for Meters<SLOTS> {
    fn default() -> Self {
        Self { slots: std::array::from_fn(|_| AtomicU64::new(UNHEARD)) }
    }
}

impl<const SLOTS: usize> Meters<SLOTS> {
    fn publish(&self, tracks: impl Iterator<Item = u32>, peaks: &[f32; SLOTS]) {
        let mut tracks = tracks.fuse();
        let mut slotted: [u32; SLOTS] = std::array::from_fn(|_| tracks.next().unwrap_or(NO_TRACK));
        if tracks.next().is_some() {
            slotted[SLOTS - 1] = NO_TRACK;
        }
        for ((slot, track), peak) in self.slots.iter().zip(slotted).zip(peaks) {
            slot.update(Ordering::Relaxed, Ordering::Relaxed, |word| raised(word, track, *peak));
        }
    }

    pub fn take(&self) -> Vec<TrackLevel> {
        self.taken().map(|(track, peak)| TrackLevel { track: TrackId(track), peak }).collect()
    }

    pub fn take_buses(&self) -> Vec<BusLevel> {
        self.taken().map(|(bus, peak)| BusLevel { bus: BusId(bus), peak }).collect()
    }

    fn taken(&self) -> impl Iterator<Item = (u32, f32)> + '_ {
        self.slots.iter().filter_map(|slot| heard_in(slot.update(Ordering::Relaxed, Ordering::Relaxed, taken)))
    }
}

fn heard_in(word: u64) -> Option<(u32, f32)> {
    let (strip, peak) = (track_of(word), peak_of(word));
    (strip != NO_TRACK && peak > SILENT).then_some((strip, peak))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOTS: usize = crate::LEVEL_SLOTS;
    const FIRST: u32 = 7;
    const SECOND: u32 = 3;

    fn heard(peaks: &mut PeaksSoFar<SLOTS>, meters: &Meters<SLOTS>, tracks: &[u32]) {
        peaks.handed_to(meters, tracks.iter().copied());
    }

    #[test]
    fn the_loudest_side_is_the_larger_of_either_sides_size() {
        assert_eq!(loudest_side(Stereo { left: 0.25, right: -0.5 }), 0.5);
        assert_eq!(loudest_side(Stereo { left: -0.75, right: 0.5 }), 0.75);
        assert_eq!(loudest_side(Stereo::SILENCE), 0.0);
    }

    #[test]
    fn each_slot_keeps_its_loudest_frame_and_hands_it_over_named_by_its_track() {
        let (mut peaks, meters) = (PeaksSoFar::<SLOTS>::default(), Meters::<SLOTS>::default());
        peaks.reach(0, Stereo::centred(0.25));
        peaks.reach(0, Stereo { left: 0.0, right: -0.5 });
        peaks.reach(0, Stereo::centred(0.125));
        peaks.reach(1, Stereo::centred(0.75));

        heard(&mut peaks, &meters, &[FIRST, SECOND]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(FIRST), peak: 0.5 }, TrackLevel { track: TrackId(SECOND), peak: 0.75 }]);
    }

    #[test]
    fn what_is_handed_over_between_two_takes_is_the_loudest_of_it() {
        let (mut peaks, meters) = (PeaksSoFar::<SLOTS>::default(), Meters::<SLOTS>::default());
        peaks.reach(0, Stereo::centred(0.5));
        heard(&mut peaks, &meters, &[FIRST]);
        peaks.reach(0, Stereo::centred(0.25));
        heard(&mut peaks, &meters, &[FIRST]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(FIRST), peak: 0.5 }]);
        assert_eq!(meters.take(), vec![]);
    }

    #[test]
    fn a_silent_track_and_a_slot_with_no_track_are_left_out() {
        let (mut peaks, meters) = (PeaksSoFar::<SLOTS>::default(), Meters::<SLOTS>::default());
        peaks.reach(1, Stereo::centred(0.5));
        peaks.reach(2, Stereo::centred(0.5));

        heard(&mut peaks, &meters, &[FIRST, SECOND]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(SECOND), peak: 0.5 }]);
    }

    #[test]
    fn a_slot_that_changes_track_before_a_take_starts_again_from_the_new_tracks_peak() {
        let (mut peaks, meters) = (PeaksSoFar::<SLOTS>::default(), Meters::<SLOTS>::default());
        peaks.reach(0, Stereo::centred(1.5));
        heard(&mut peaks, &meters, &[FIRST]);
        peaks.reach(0, Stereo::centred(0.25));

        heard(&mut peaks, &meters, &[SECOND]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(SECOND), peak: 0.25 }]);
    }

    #[test]
    fn with_more_tracks_than_slots_the_last_slot_which_they_share_reads_no_track() {
        let (mut peaks, meters) = (PeaksSoFar::<SLOTS>::default(), Meters::<SLOTS>::default());
        peaks.reach(0, Stereo::centred(0.5));
        peaks.reach(SLOTS - 1, Stereo::centred(0.5));
        let one_too_many: Vec<u32> = (0..=SLOTS as u32).collect();

        heard(&mut peaks, &meters, &one_too_many);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(0), peak: 0.5 }]);
    }

    #[test]
    fn the_master_keeps_the_loudest_of_each_side_apart() {
        let heard = [Stereo { left: 0.25, right: -0.5 }, Stereo { left: -0.75, right: 0.125 }, Stereo::centred(f32::NAN)];

        let level = heard.into_iter().fold(MasterLevel::SILENT, MasterLevel::reaching);

        assert_eq!(level, MasterLevel { left: 0.75, right: 0.5 });
    }

    #[test]
    fn the_master_meter_hands_over_the_loudest_published_since_the_last_take_and_then_silence() {
        let meter = MasterMeter::default();
        let mut first = MasterLevel { left: 0.5, right: 0.25 };
        first.handed_to(&meter);
        let mut second = MasterLevel { left: 0.25, right: 1.5 };
        second.handed_to(&meter);

        assert_eq!((first, second), (MasterLevel::SILENT, MasterLevel::SILENT), "each starts again from silence");

        assert_eq!(meter.take(), MasterLevel { left: 0.5, right: 1.5 });
        assert_eq!(meter.take(), MasterLevel::SILENT);
    }

    #[test]
    fn a_frame_that_is_not_a_number_raises_no_level() {
        let (mut peaks, meters) = (PeaksSoFar::<SLOTS>::default(), Meters::<SLOTS>::default());
        peaks.reach(0, Stereo::centred(0.25));
        peaks.reach(0, Stereo::centred(f32::NAN));

        heard(&mut peaks, &meters, &[FIRST]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(FIRST), peak: 0.25 }]);
    }
}
