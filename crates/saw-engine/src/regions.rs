use std::collections::HashMap;

use saw_core::TrackId;

use crate::by_tick::starting_on;
use crate::clip_fades::{FadeWindow, RegionFades};
use crate::sample_buffer::SampleBuffer;

#[derive(Debug, Clone, PartialEq)]
pub struct AudioRegion {
    pub track: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub buffer: SampleBuffer,
    pub source_start: usize,
    pub source_frames: usize,
    pub repeat: bool,
    pub fades: RegionFades,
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
    pub clip_end_frame: u64,
    pub source_audio_end: usize,
    pub follows: Option<RegionKey>,
    pub runs_on: bool,
    pub fade: FadeWindow,
    pub is_a_render: bool,
}

impl SequenceRegion {
    pub fn source_at(&self, frame: u64) -> usize {
        self.key.source_start + (frame - self.start_frame) as usize
    }

    pub fn source_end(&self) -> usize {
        self.source_at(self.end_frame)
    }

    pub fn source_end_for(&self, read_at: usize, frame: u64) -> usize {
        let left_in_the_clip = self.clip_end_frame.saturating_sub(frame) as usize;
        read_at.saturating_add(left_in_the_clip).min(self.source_audio_end)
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
    let mut placed: Vec<Placed> = regions.iter().filter_map(|region| in_frames(region, &frame_at, slot_of(region.track.0)?)).collect();
    faded_out_where_the_sound_stops(&mut placed, &frame_at);
    placed.sort_by_key(|placed| (placed.region.start_frame, placed.region.key.start_tick));
    joined_at_the_seams(placed)
}

struct Placed {
    region: SequenceRegion,
    fades: RegionFades,
    repeat: bool,
    reaches_its_end: bool,
}

fn faded_out_where_the_sound_stops(placed: &mut [Placed], frame_at: impl Fn(u64) -> u64) {
    let mut sound_ends: HashMap<(u32, u64), u64> = HashMap::new();
    for each in placed.iter() {
        let sound_end = sound_ends.entry((each.region.key.track, each.fades.clip_start_tick)).or_default();
        *sound_end = (*sound_end).max(each.region.end_frame);
    }
    for each in placed.iter_mut() {
        let sound_end = sound_ends[&(each.region.key.track, each.fades.clip_start_tick)];
        each.region.fade = FadeWindow::heard_until(each.fades, &frame_at, sound_end);
    }
}

impl AudioRegion {
    pub(crate) fn starts_its_clip(&self) -> bool {
        !self.repeat && self.start_tick == self.fades.clip_start_tick
    }

    fn ends_its_clip(&self) -> bool {
        self.end_tick == self.fades.clip_end_tick
    }

    pub fn starts_early_by(&self) -> usize {
        if self.starts_its_clip() { self.fades.crossing_in.half_frames.min(self.source_start) } else { 0 }
    }

    pub fn plays_on_by(&self) -> usize {
        if self.ends_its_clip() { self.fades.crossing_out.half_frames } else { 0 }
    }
}

fn in_frames(region: &AudioRegion, frame_at: impl Fn(u64) -> u64, level_slot: usize) -> Option<Placed> {
    let early = region.starts_early_by();
    let start_frame = frame_at(region.start_tick).saturating_sub(early as u64);
    let source_start = region.source_start - early;
    let in_the_buffer = region.buffer.frames().len().saturating_sub(source_start);
    let audio_frames = region.source_frames.saturating_add(early).min(in_the_buffer);
    let audio_end_frame = start_frame + audio_frames as u64;
    let its_end = frame_at(region.end_tick).saturating_add(region.plays_on_by() as u64);
    let end_frame = its_end.min(audio_end_frame);
    (end_frame > start_frame).then(|| Placed {
        region: SequenceRegion {
            key: RegionKey {
                track: region.track.0,
                start_tick: region.start_tick,
                source_start,
            },
            level_slot,
            buffer: region.buffer.clone(),
            start_frame,
            end_frame,
            clip_end_frame: its_end,
            source_audio_end: source_start + audio_frames,
            follows: None,
            runs_on: false,
            fade: FadeWindow::heard_until(region.fades, &frame_at, end_frame),
            is_a_render: region.fades.is_a_render,
        },
        fades: region.fades,
        repeat: region.repeat,
        reaches_its_end: end_frame == its_end,
    })
}

fn joined_at_the_seams(mut placed: Vec<Placed>) -> Vec<SequenceRegion> {
    for repeat in 0..placed.len() {
        if !placed[repeat].repeat {
            continue;
        }
        let this = &placed[repeat].region;
        let before = placed[..repeat].iter().rposition(|earlier| earlier.region.key.track == this.key.track);
        let ran_into_it = before.filter(|&before| {
            let earlier = &placed[before];
            earlier.reaches_its_end && earlier.region.end_frame == this.start_frame && earlier.region.buffer.is(&this.buffer)
        });
        if let Some(before) = ran_into_it {
            placed[before].region.runs_on = true;
            placed[repeat].region.follows = Some(placed[before].region.key);
        }
    }
    placed.into_iter().map(|placed| placed.region).collect()
}

pub fn the_region_read_as<'a>(regions: &'a [SequenceRegion], key: RegionKey, buffer: &SampleBuffer) -> Option<&'a SequenceRegion> {
    starting_on(regions, key.start_tick, |r| r.key.start_tick).find(|r| r.is_the_one_read_as(key, buffer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stereo::Stereo;

    const FRAMES_A_TICK: u64 = 2;
    const TRACK: u32 = 7;
    const SLOT: usize = 3;
    const AUDIO: usize = 100;

    fn audio() -> SampleBuffer {
        SampleBuffer::new(vec![Stereo::SILENCE; AUDIO])
    }

    fn on(track: u32, start_tick: u64, end_tick: u64, buffer: &SampleBuffer, source_start: usize, source_frames: usize) -> AudioRegion {
        AudioRegion { track: TrackId(track), start_tick, end_tick, buffer: buffer.clone(), source_start, source_frames, repeat: false, fades: crate::clip_fades::RegionFades::NONE }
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

    fn faded(region: AudioRegion, out_frames: usize) -> AudioRegion {
        let fades = RegionFades { clip_start_tick: region.start_tick, clip_end_tick: region.end_tick, out_frames, ..RegionFades::NONE };
        AudioRegion { fades, ..region }
    }

    #[test]
    fn a_fade_out_ends_where_the_sound_stops_when_the_audio_runs_out_before_the_clip_ends() {
        let buffer = audio();
        let region = &in_frames_of(&[faded(on(TRACK, 100, 1_000, &buffer, 0, 40), 20)])[0];

        assert_eq!(region.fade, FadeWindow::over(200..240, 0, 20));
    }

    #[test]
    fn a_loops_fade_out_ends_where_its_last_time_through_stops_sounding() {
        let buffer = audio();
        let fades = RegionFades { clip_start_tick: 0, clip_end_tick: 300, out_frames: 20, ..RegionFades::NONE };
        let times_through = [on(TRACK, 0, 100, &buffer, 0, 40), AudioRegion { repeat: true, ..on(TRACK, 100, 200, &buffer, 0, 40) }].map(|region| AudioRegion { fades, ..region });

        let regions = in_frames_of(&times_through);

        assert!(regions.iter().all(|region| region.fade == FadeWindow::over(0..240, 0, 20)), "{regions:?}");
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
    fn a_voice_reading_in_step_stops_where_the_region_ends_and_one_out_of_step_at_its_clips_end_frame_unless_its_audio_runs_out_first() {
        let buffer = audio();
        let region = &in_frames_of(&[on(TRACK, 10, 20, &buffer, 5, AUDIO)])[0];

        assert_eq!(region.source_end_for(region.source_at(25), 25), region.source_end());
        assert_eq!(region.source_end_for(3, 25), 3 + 15);
        assert_eq!(region.source_end_for(90, 25), AUDIO);
        assert_eq!(region.source_end_for(30, 40), 30);
    }

    #[test]
    fn a_region_is_under_the_playhead_after_its_first_frame_and_before_its_end() {
        let buffer = audio();
        let region = &in_frames_of(&[on(TRACK, 10, 20, &buffer, 5, AUDIO)])[0];

        assert!(!region.started_before_and_plays_at(20));
        assert!(region.started_before_and_plays_at(21));
        assert!(!region.started_before_and_plays_at(40));
    }

    fn times_through(buffer: &SampleBuffer, spans: &[(u64, u64)], source_frames: usize) -> Vec<AudioRegion> {
        spans
            .iter()
            .enumerate()
            .map(|(time, (start, end))| AudioRegion { repeat: time > 0, ..on(TRACK, *start, *end, buffer, 10, source_frames) })
            .collect()
    }

    fn seams(regions: &[SequenceRegion]) -> Vec<(Option<u64>, bool)> {
        regions.iter().map(|r| (r.follows.map(|key| key.start_tick), r.runs_on)).collect()
    }

    #[test]
    fn each_repeat_follows_on_from_the_time_through_before_it_and_only_the_last_does_not_run_on() {
        let buffer = audio();

        let regions = in_frames_of(&times_through(&buffer, &[(0, 10), (10, 20), (20, 25)], 50));

        assert_eq!(seams(&regions), vec![(None, true), (Some(0), true), (Some(10), false)]);
    }

    #[test]
    fn a_time_through_whose_audio_runs_out_before_its_end_does_not_run_on_into_the_next() {
        let buffer = audio();

        let regions = in_frames_of(&times_through(&buffer, &[(0, 10), (10, 20)], 15));

        assert_eq!(seams(&regions), vec![(None, false), (None, false)]);
    }

    #[test]
    fn clips_back_to_back_that_are_not_repeats_of_one_another_keep_their_edges() {
        let buffer = audio();

        let regions = in_frames_of(&[on(TRACK, 0, 10, &buffer, 0, AUDIO), on(TRACK, 10, 20, &buffer, 0, AUDIO)]);

        assert_eq!(seams(&regions), vec![(None, false), (None, false)]);
    }

    #[test]
    fn a_repeat_follows_on_only_from_a_time_through_on_its_own_track() {
        let buffer = audio();
        let other_track = AudioRegion { track: TrackId(TRACK + 1), ..on(TRACK, 0, 10, &buffer, 10, 50) };
        let repeat = AudioRegion { repeat: true, ..on(TRACK, 10, 20, &buffer, 10, 50) };

        let regions = regions_in_frames(&[other_track, repeat], |tick| tick * FRAMES_A_TICK, |_| Some(SLOT));

        assert_eq!(seams(&regions), vec![(None, false), (None, false)]);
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
}
