use std::fmt;
use std::sync::Arc;

use saw_core::TrackId;

use crate::stereo::Stereo;

type Frames = dyn AsRef<[Stereo]> + Send + Sync;

#[derive(Clone)]
pub struct SampleBuffer(Arc<Frames>);

impl SampleBuffer {
    pub fn new(frames: impl AsRef<[Stereo]> + Send + Sync + 'static) -> Self {
        Self(Arc::new(frames))
    }

    pub fn frames(&self) -> &[Stereo] {
        (*self.0).as_ref()
    }

    pub fn is(&self, other: &SampleBuffer) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.0), Arc::as_ptr(&other.0))
    }
}

impl PartialEq for SampleBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.is(other)
    }
}

impl fmt::Debug for SampleBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SampleBuffer({} frames)", self.frames().len())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioRegion {
    pub track: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub buffer: SampleBuffer,
    pub source_start: usize,
    pub source_frames: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionKey {
    pub track: u32,
    pub start_tick: u64,
    pub source_start: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SequenceRegion {
    pub key: RegionKey,
    pub level_slot: usize,
    pub buffer: SampleBuffer,
    pub start_frame: u64,
    pub end_frame: u64,
}

impl SequenceRegion {
    pub fn source_at(&self, frame: u64) -> usize {
        self.key.source_start + (frame - self.start_frame) as usize
    }

    pub fn source_end(&self) -> usize {
        self.source_at(self.end_frame)
    }

    pub fn started_before_and_plays_at(&self, frame: u64) -> bool {
        self.start_frame < frame && frame < self.end_frame
    }

    pub fn is_the_one_read_as(&self, key: RegionKey, buffer: &SampleBuffer) -> bool {
        self.key == key && self.buffer.is(buffer)
    }
}

pub fn regions_in_frames(
    regions: &[AudioRegion],
    frame_at: impl Fn(u64) -> u64,
    slot_of: impl Fn(u32) -> Option<usize>,
) -> Vec<SequenceRegion> {
    let mut placed: Vec<SequenceRegion> =
        regions.iter().filter_map(|region| in_frames(region, &frame_at, slot_of(region.track.0)?)).collect();
    placed.sort_by_key(|region| (region.start_frame, region.key.start_tick));
    placed
}

fn in_frames(region: &AudioRegion, frame_at: impl Fn(u64) -> u64, level_slot: usize) -> Option<SequenceRegion> {
    let start_frame = frame_at(region.start_tick);
    let in_the_buffer = region.buffer.frames().len().saturating_sub(region.source_start);
    let audio_end = start_frame + region.source_frames.min(in_the_buffer) as u64;
    let end_frame = frame_at(region.end_tick).min(audio_end);
    (end_frame > start_frame).then(|| SequenceRegion {
        key: RegionKey {
            track: region.track.0,
            start_tick: region.start_tick,
            source_start: region.source_start,
        },
        level_slot,
        buffer: region.buffer.clone(),
        start_frame,
        end_frame,
    })
}

pub fn starting_on<T>(sorted_by_tick: &[T], tick: u64, tick_of: impl Fn(&T) -> u64 + Copy) -> impl Iterator<Item = &T> {
    let first_starting_on_it = sorted_by_tick.partition_point(|item| tick_of(item) < tick);
    sorted_by_tick[first_starting_on_it..].iter().take_while(move |item| tick_of(item) == tick)
}

pub fn the_region_read_as<'a>(regions: &'a [SequenceRegion], key: RegionKey, buffer: &SampleBuffer) -> Option<&'a SequenceRegion> {
    starting_on(regions, key.start_tick, |r| r.key.start_tick).find(|r| r.is_the_one_read_as(key, buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAMES_A_TICK: u64 = 2;
    const TRACK: u32 = 7;
    const SLOT: usize = 3;
    const AUDIO: usize = 100;

    fn audio() -> SampleBuffer {
        SampleBuffer::new(vec![Stereo::SILENCE; AUDIO])
    }

    fn on(track: u32, start_tick: u64, end_tick: u64, buffer: &SampleBuffer, source_start: usize, source_frames: usize) -> AudioRegion {
        AudioRegion { track: TrackId(track), start_tick, end_tick, buffer: buffer.clone(), source_start, source_frames }
    }

    fn in_frames_of(regions: &[AudioRegion]) -> Vec<SequenceRegion> {
        regions_in_frames(regions, |tick| tick * FRAMES_A_TICK, |track| (track == TRACK).then_some(SLOT))
    }

    fn spans(regions: &[SequenceRegion]) -> Vec<(u64, u64)> {
        regions.iter().map(|r| (r.start_frame, r.end_frame)).collect()
    }

    #[test]
    fn a_region_starts_at_its_ticks_frame_on_its_tracks_slot() {
        let buffer = audio();
        let regions = in_frames_of(&[on(TRACK, 10, 40, &buffer, 0, AUDIO)]);

        assert_eq!(spans(&regions), vec![(20, 80)]);
        assert_eq!(regions[0].level_slot, SLOT);
        assert_eq!(regions[0].key, RegionKey { track: TRACK, start_tick: 10, source_start: 0 });
    }

    #[test]
    fn a_region_ends_at_whichever_comes_first_of_its_clips_end_its_audios_end_and_its_buffers_end() {
        let buffer = audio();
        let ends = in_frames_of(&[
            on(TRACK, 0, 30, &buffer, 0, AUDIO),
            on(TRACK, 100, 1_000, &buffer, 0, 40),
            on(TRACK, 2_000, 3_000, &buffer, 90, AUDIO),
        ]);

        assert_eq!(spans(&ends), vec![(0, 60), (200, 240), (4_000, 4_010)]);
    }

    #[test]
    fn a_region_on_no_track_of_the_project_or_with_nothing_to_play_is_left_out() {
        let buffer = audio();
        let regions =
            in_frames_of(&[on(TRACK + 1, 0, 30, &buffer, 0, AUDIO), on(TRACK, 0, 0, &buffer, 0, AUDIO), on(TRACK, 0, 30, &buffer, AUDIO, 10)]);

        assert!(regions.is_empty());
    }

    #[test]
    fn regions_are_in_the_order_they_start() {
        let buffer = audio();
        let regions = in_frames_of(&[on(TRACK, 50, 60, &buffer, 0, AUDIO), on(TRACK, 0, 10, &buffer, 0, AUDIO)]);

        assert_eq!(spans(&regions), vec![(0, 20), (100, 120)]);
    }

    #[test]
    fn a_frame_part_way_reads_the_audio_as_far_from_its_source_start_and_the_end_is_read_at_the_regions_end() {
        let buffer = audio();
        let region = &in_frames_of(&[on(TRACK, 10, 20, &buffer, 5, AUDIO)])[0];

        assert_eq!(region.source_at(25), 10);
        assert_eq!(region.source_end(), 25);
    }

    #[test]
    fn a_region_is_under_the_playhead_after_its_first_frame_and_before_its_end() {
        let buffer = audio();
        let region = &in_frames_of(&[on(TRACK, 10, 20, &buffer, 5, AUDIO)])[0];

        assert!(!region.started_before_and_plays_at(20));
        assert!(region.started_before_and_plays_at(21));
        assert!(!region.started_before_and_plays_at(40));
    }

    #[test]
    fn a_region_is_found_again_only_with_its_key_and_the_very_same_buffer() {
        let (buffer, same_frames_elsewhere) = (audio(), audio());
        let regions = in_frames_of(&[on(TRACK, 0, 10, &buffer, 0, AUDIO), on(TRACK, 10, 20, &buffer, 0, AUDIO)]);
        let key = regions[1].key;

        assert_eq!(the_region_read_as(&regions, key, &buffer), Some(&regions[1]));
        assert_eq!(the_region_read_as(&regions, key, &same_frames_elsewhere), None);
        assert_eq!(the_region_read_as(&regions, RegionKey { source_start: 1, ..key }, &buffer), None);
        assert!(buffer.is(&buffer.clone()));
    }

    #[test]
    fn the_items_starting_on_a_tick_are_those_of_that_tick_alone_in_their_order() {
        let items: [(u64, char); 5] = [(0, 'a'), (10, 'b'), (10, 'c'), (10, 'd'), (20, 'e')];
        let on_tick = |tick| starting_on(&items, tick, |&(t, _)| t).map(|&(_, name)| name).collect::<String>();

        assert_eq!([0, 5, 10, 20, 30].map(on_tick), ["a", "", "bcd", "e", ""]);
    }
}
