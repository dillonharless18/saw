use std::sync::atomic::{AtomicU32, Ordering};

use saw_core::TrackId;

use crate::LEVEL_SLOTS;
use crate::stereo::Stereo;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackLevel {
    pub track: TrackId,
    pub peak: f32,
}

pub fn loudest_side(frame: Stereo) -> f32 {
    frame.left.abs().max(frame.right.abs())
}

pub struct PeaksSoFar {
    peaks: [f32; LEVEL_SLOTS],
}

impl PeaksSoFar {
    pub fn new() -> Self {
        Self { peaks: [SILENT; LEVEL_SLOTS] }
    }

    pub fn reach(&mut self, slot: usize, frame: Stereo) {
        self.peaks[slot] = self.peaks[slot].max(loudest_side(frame));
    }

    pub fn handed_to(&mut self, meters: &Meters, tracks: impl Iterator<Item = u32>) {
        meters.publish(tracks, &self.peaks);
        self.peaks = [SILENT; LEVEL_SLOTS];
    }
}

pub struct Meters {
    slots: [MeterSlot; LEVEL_SLOTS],
}

struct MeterSlot {
    track: AtomicU32,
    peak: AtomicU32,
}

const SILENT: f32 = 0.0;
const NO_TRACK: u32 = u32::MAX;

impl Default for Meters {
    fn default() -> Self {
        Self { slots: std::array::from_fn(|_| MeterSlot { track: AtomicU32::new(NO_TRACK), peak: AtomicU32::new(SILENT.to_bits()) }) }
    }
}

impl Meters {
    fn publish(&self, tracks: impl Iterator<Item = u32>, peaks: &[f32; LEVEL_SLOTS]) {
        let mut tracks = tracks.fuse();
        for (slot, peak) in self.slots.iter().zip(peaks) {
            slot.track.store(tracks.next().unwrap_or(NO_TRACK), Ordering::Relaxed);
            slot.peak.fetch_max(peak.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn take(&self) -> Vec<TrackLevel> {
        self.slots.iter().filter_map(MeterSlot::taken).collect()
    }
}

impl MeterSlot {
    fn taken(&self) -> Option<TrackLevel> {
        let peak = f32::from_bits(self.peak.swap(SILENT.to_bits(), Ordering::Relaxed));
        let track = self.track.load(Ordering::Relaxed);
        (track != NO_TRACK && peak > SILENT).then_some(TrackLevel { track: TrackId(track), peak })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: u32 = 7;
    const SECOND: u32 = 3;

    fn heard(peaks: &mut PeaksSoFar, meters: &Meters, tracks: &[u32]) {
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
        let (mut peaks, meters) = (PeaksSoFar::new(), Meters::default());
        peaks.reach(0, Stereo::centred(0.25));
        peaks.reach(0, Stereo { left: 0.0, right: -0.5 });
        peaks.reach(0, Stereo::centred(0.125));
        peaks.reach(1, Stereo::centred(0.75));

        heard(&mut peaks, &meters, &[FIRST, SECOND]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(FIRST), peak: 0.5 }, TrackLevel { track: TrackId(SECOND), peak: 0.75 }]);
    }

    #[test]
    fn what_is_handed_over_between_two_takes_is_the_loudest_of_it() {
        let (mut peaks, meters) = (PeaksSoFar::new(), Meters::default());
        peaks.reach(0, Stereo::centred(0.5));
        heard(&mut peaks, &meters, &[FIRST]);
        peaks.reach(0, Stereo::centred(0.25));
        heard(&mut peaks, &meters, &[FIRST]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(FIRST), peak: 0.5 }]);
        assert_eq!(meters.take(), vec![]);
    }

    #[test]
    fn a_silent_track_and_a_slot_with_no_track_are_left_out() {
        let (mut peaks, meters) = (PeaksSoFar::new(), Meters::default());
        peaks.reach(1, Stereo::centred(0.5));
        peaks.reach(2, Stereo::centred(0.5));

        heard(&mut peaks, &meters, &[FIRST, SECOND]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(SECOND), peak: 0.5 }]);
    }

    #[test]
    fn a_frame_that_is_not_a_number_raises_no_level() {
        let (mut peaks, meters) = (PeaksSoFar::new(), Meters::default());
        peaks.reach(0, Stereo::centred(0.25));
        peaks.reach(0, Stereo::centred(f32::NAN));

        heard(&mut peaks, &meters, &[FIRST]);

        assert_eq!(meters.take(), vec![TrackLevel { track: TrackId(FIRST), peak: 0.25 }]);
    }
}
