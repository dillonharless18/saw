use std::collections::{HashMap, HashSet};
use std::io;
use std::iter;
use std::ops::Range;

use saw_disk::{AudioFileFound, FileIdentity};
use saw_core::{AudioSource, ClipOnTimeline, MissingAudio, Project, Track};

use crate::clip_fades::{Crossing, RegionFades, Shape};
use crate::pool::{AudioId, FileToRead};
use crate::regions::AudioRegion;
use crate::sample_buffer::SampleBuffer;
use crate::wav::ReadError;

pub fn audio_files(project: &Project) -> Vec<&str> {
    let mut listed = HashSet::new();
    placed_audio(project).map(|(_, source)| source.file.as_str()).filter(|file| listed.insert(*file)).collect()
}

pub fn audio_missing(project: &Project, has_buffer: impl Fn(&AudioId) -> bool) -> MissingAudio {
    MissingAudio::of(audio_files(project).into_iter().filter(|file| !has_buffer(&AudioId::new(*file))).map(str::to_string))
}

pub fn grouped_by_file<'a>(found: impl IntoIterator<Item = (&'a str, io::Result<AudioFileFound>)>) -> (Vec<FileToRead>, Vec<ReadError>) {
    let mut to_read: Vec<FileToRead> = Vec::new();
    let mut read_as: HashMap<FileIdentity, usize> = HashMap::new();
    let mut refused = Vec::new();
    for (name, found) in found {
        match found {
            Ok(found) => match read_as.get(&found.identity) {
                Some(index) => to_read[*index].names.push(AudioId::new(name)),
                None => {
                    read_as.insert(found.identity, to_read.len());
                    to_read.push(FileToRead { names: vec![AudioId::new(name)], path: found.path });
                }
            },
            Err(error) => refused.push(ReadError::CannotOpen(error.to_string())),
        }
    }
    (to_read, refused)
}

pub fn audio_regions(project: &Project, device_rate: u32, buffer_of: impl Fn(&AudioId) -> Option<SampleBuffer>) -> Vec<AudioRegion> {
    let clock = project.clock(device_rate);
    project
        .tracks()
        .iter()
        .flat_map(|track| {
            let mut placed: Vec<PlacedRegions> = audio_on(project, track)
                .filter_map(|(on, source)| {
                    let buffer = buffer_of(&AudioId::new(source.file.as_str()))?;
                    let fades = fades_of(&on, source, device_rate);
                    let regions = times_through(&on).map(|(over, repeat)| AudioRegion { repeat, fades, ..region_of(track, over, source, buffer.clone(), device_rate) }).collect();
                    Some(PlacedRegions { source, hidden_before: hidden_before(source, device_rate), regions })
                })
                .collect();
            placed.sort_by_key(|each| each.regions.first().map(|region| region.start_tick));
            crossed_where_they_join(&mut placed, device_rate, |tick| clock.frame_at(tick));
            placed.into_iter().flat_map(|each| each.regions)
        })
        .collect()
}

struct PlacedRegions<'a> {
    source: &'a AudioSource,
    hidden_before: usize,
    regions: Vec<AudioRegion>,
}

impl PlacedRegions<'_> {
    fn first(&self) -> Option<&AudioRegion> {
        self.regions.first()
    }

    fn last(&self) -> Option<&AudioRegion> {
        self.regions.last()
    }

    fn crossed(&mut self, change: impl Fn(&mut RegionFades)) {
        for region in &mut self.regions {
            change(&mut region.fades);
        }
    }
}

fn hidden_before(source: &AudioSource, device_rate: u32) -> usize {
    start_at_rate(source.first_frame_heard(), source.rate, device_rate).saturating_sub(start_at_rate(source.start_frame, source.rate, device_rate))
}

fn crossed_where_they_join(placed: &mut [PlacedRegions], device_rate: u32, frame_at: impl Fn(u64) -> u64) {
    let played = |region: &AudioRegion| usize::try_from(frame_at(region.end_tick).saturating_sub(frame_at(region.start_tick))).unwrap_or(usize::MAX);
    for second in 1..placed.len() {
        let (before, after) = placed.split_at_mut(second);
        let (first, second) = (&mut before[second - 1], &mut after[0]);
        let (Some(last), Some(next)) = (first.last(), second.first()) else { continue };
        if first.source.crossfade_frames == 0 || last.end_tick != next.start_tick {
            continue;
        }
        let in_the_buffer = last.buffer.frames().len().saturating_sub(last.source_start);
        let hidden_after = last.source_frames.min(in_the_buffer).saturating_sub(played(last));
        let wanted = length_at_rate(first.source.crossfade_frames, first.source.rate, device_rate) / 2;
        let half_frames = [wanted, hidden_after, second.hidden_before, played(last).saturating_sub(if last.starts_its_clip() { last.fades.crossing_in.half_frames } else { 0 }), played(next)].into_iter().min().unwrap_or(0);
        let runs_on = first.source.file == second.source.file && last.source_start.saturating_add(played(last)).abs_diff(next.source_start) <= 1;
        let crossing = Crossing { half_frames, shape: if runs_on { Shape::EqualGain } else { Shape::EqualPower } };
        first.crossed(|fades| fades.crossing_out = crossing);
        second.crossed(|fades| fades.crossing_in = crossing);
    }
}

fn times_through(on: &ClipOnTimeline<'_>) -> impl Iterator<Item = (Range<u64>, bool)> + use<> {
    let length = on.clip.length_ticks.max(1);
    let repeats = on.repeats_heard.clone();
    let repeat_starts = repeats.clone().step_by(usize::try_from(length).unwrap_or(usize::MAX));
    iter::once((on.heard.start..on.rings_out_until, false)).chain(repeat_starts.map(move |start| (start..start.saturating_add(length).min(repeats.end), true)))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioWindow {
    pub rate: u32,
    pub source_start_frame: u64,
    pub first_frame: u64,
    pub end_frame: u64,
    pub frames_a_tick: f64,
}

pub fn audio_window(project: &Project, source: &AudioSource) -> AudioWindow {
    let clock = project.clock(source.rate);
    AudioWindow {
        rate: source.rate,
        source_start_frame: source.start_frame,
        first_frame: source.first_frame_heard().min(source.start_frame.saturating_add(source.frames)),
        end_frame: source.start_frame.saturating_add(source.frames),
        frames_a_tick: clock.frames_per_tick(),
    }
}

fn placed_audio(project: &Project) -> impl Iterator<Item = (ClipOnTimeline<'_>, &AudioSource)> {
    project.tracks().iter().flat_map(move |track| audio_on(project, track))
}

fn audio_on<'a>(project: &'a Project, track: &'a Track) -> impl Iterator<Item = (ClipOnTimeline<'a>, &'a AudioSource)> + 'a {
    project.clips_on(track).into_iter().filter_map(|on| Some((on.clone(), on.clip.audio_source()?)))
}

fn fades_of(on: &ClipOnTimeline<'_>, source: &AudioSource, device_rate: u32) -> RegionFades {
    let covers = on.ticks_covered();
    RegionFades {
        clip_start_tick: covers.start,
        clip_end_tick: covers.end,
        in_frames: length_at_rate(source.fades.in_frames, source.rate, device_rate),
        out_frames: length_at_rate(source.fades.out_frames, source.rate, device_rate),
        crossing_in: Crossing::NONE,
        crossing_out: Crossing::NONE,
        is_a_render: source.rings_out_from.is_some(),
        song_cuts_at_tick: Some(if on.repeats_heard.is_empty() { on.heard.end } else { on.repeats_heard.end }),
    }
}

fn region_of(track: &Track, over: Range<u64>, source: &AudioSource, buffer: SampleBuffer, device_rate: u32) -> AudioRegion {
    let source_end = start_at_rate(source.start_frame, source.rate, device_rate).saturating_add(length_at_rate(source.frames, source.rate, device_rate));
    let source_start = start_at_rate(source.first_frame_heard(), source.rate, device_rate);
    AudioRegion {
        track: track.id,
        start_tick: over.start,
        end_tick: over.end,
        buffer,
        source_start,
        source_frames: source_end.saturating_sub(source_start),
        repeat: false,
        fades: RegionFades::NONE,
    }
}

fn start_at_rate(frame: u64, from: u32, to: u32) -> usize {
    as_far_as_usize_reaches((frame as u128 * u128::from(to) + u128::from(from) / 2) / u128::from(from))
}

fn length_at_rate(frames: u64, from: u32, to: u32) -> usize {
    as_far_as_usize_reaches((frames as u128 * u128::from(to)).div_ceil(u128::from(from)))
}

fn as_far_as_usize_reaches(frames: u128) -> usize {
    usize::try_from(frames).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use saw_core::{AudioSource, Clip, ClipId, ClipPlacement, Command, Note, Project, Sound, TimeSignature, TrackId, TrackKind};

    use super::*;
    use crate::stereo::Stereo;

    const DEVICE: u32 = 48_000;
    const BEAT: u64 = 960;
    const BAR: u64 = 4 * BEAT;
    const FRAMES_A_TICK: usize = 25;
    const TAKE: &str = "audio/take.wav";
    const OTHER: &str = "audio/other.wav";

    fn source(file: &str, start_frame: u64, frames: u64, rate: u32) -> AudioSource {
        AudioSource::new(file, start_frame, frames, rate)
    }

    fn trimmed_by_a_beat(source: AudioSource) -> AudioSource {
        source.trimmed(BEAT * FRAMES_A_TICK as u64)
    }

    fn bars_long(bars: u32) -> Project {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars }).unwrap();
        project
    }

    fn with_audio(project: &mut Project, at: u64, length: u64, source: AudioSource) -> TrackId {
        let track = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let clip = project.add_clip(Clip::audio(length, source));
        project.place_clip(track, clip, at);
        track
    }

    fn buffer() -> SampleBuffer {
        SampleBuffer::new(vec![Stereo::SILENCE; 96_000])
    }

    fn every_file_known(buffer: &SampleBuffer) -> impl Fn(&AudioId) -> Option<SampleBuffer> + '_ {
        move |_| Some(buffer.clone())
    }

    #[test]
    fn each_file_the_placed_audio_clips_name_is_listed_once() {
        let mut project = bars_long(8);
        with_audio(&mut project, 0, BAR, source(TAKE, 0, 100, 44_100));
        with_audio(&mut project, BAR, BAR, source(OTHER, 0, 100, 44_100));
        with_audio(&mut project, 2 * BAR, BAR, source(TAKE, 50, 10, 44_100));
        project.add_clip(Clip::audio(BAR, source("audio/never placed.wav", 0, 100, 44_100)));

        assert_eq!(audio_files(&project), vec![TAKE, OTHER]);
    }

    #[test]
    fn a_file_is_missing_when_no_buffer_is_held_for_it() {
        let mut project = bars_long(8);
        with_audio(&mut project, 0, BAR, source(TAKE, 0, 100, 44_100));
        with_audio(&mut project, BAR, BAR, source(OTHER, 0, 100, 44_100));
        with_audio(&mut project, 2 * BAR, BAR, source(TAKE, 50, 10, 44_100));
        let notes = project.add_track_playing("Synth", Sound::Synth);
        let clip = project.add_clip(Clip::midi(BAR, Vec::new()));
        project.place_clip(notes, clip, 0);

        let missing = audio_missing(&project, |id| *id == AudioId::new(OTHER));

        assert_eq!(missing, MissingAudio::of([TAKE.to_string()]));
        assert_eq!(audio_missing(&project, |_| true), MissingAudio::none());
    }

    #[test]
    fn a_region_covers_the_bars_its_clip_is_heard_over_on_its_track() {
        let mut project = bars_long(8);
        let vocals = with_audio(&mut project, 2 * BAR, 2 * BAR, source(TAKE, 0, 96_000, DEVICE));
        let buffer = buffer();

        let regions = audio_regions(&project, DEVICE, every_file_known(&buffer));

        assert_eq!(
            regions,
            vec![AudioRegion { track: vocals, start_tick: 2 * BAR, end_tick: 4 * BAR, buffer, source_start: 0, source_frames: 96_000, repeat: false, fades: RegionFades { clip_start_tick: 2 * BAR, clip_end_tick: 4 * BAR, song_cuts_at_tick: Some(4 * BAR), ..RegionFades::NONE } }]
        );
    }

    #[test]
    fn the_source_start_and_length_are_moved_from_the_files_rate_to_the_devices() {
        let mut project = bars_long(8);
        with_audio(&mut project, 0, BAR, source(TAKE, 4_410, 44_101, 44_100));

        let region = &audio_regions(&project, DEVICE, every_file_known(&buffer()))[0];

        assert_eq!((region.source_start, region.source_frames), (4_800, 48_002));
    }

    #[test]
    fn a_start_on_a_frame_between_two_device_frames_goes_to_the_nearer() {
        assert_eq!(start_at_rate(1, 44_100, DEVICE), 1);
        assert_eq!(start_at_rate(3, 44_100, DEVICE), 3);
        assert_eq!(start_at_rate(11, 44_100, DEVICE), 12);
    }

    #[test]
    fn a_clip_with_its_start_trimmed_reads_on_from_that_far_into_its_audio() {
        let mut project = bars_long(8);
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let clip = project.add_clip(Clip::audio(BAR, trimmed_by_a_beat(source(TAKE, 0, 96_000, DEVICE))));
        project.place(vocals, ClipPlacement::at(clip, BAR));

        let region = &audio_regions(&project, DEVICE, every_file_known(&buffer()))[0];

        assert_eq!((region.start_tick, region.source_start), (BAR, BEAT as usize * FRAMES_A_TICK));
        assert_eq!(region.source_frames, 96_000 - BEAT as usize * FRAMES_A_TICK);
    }

    #[test]
    fn a_start_too_far_into_its_file_to_place_makes_no_sound_and_no_overflow() {
        const LOWEST_RATE: u32 = 1;
        const A_START_PAST_ANY_FRAME_A_BUFFER_HOLDS: u64 = 31_897_494_960_789_433;
        let mut project = bars_long(8);
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let clip = project.add_clip(Clip::audio(BAR, trimmed_by_a_beat(source(TAKE, A_START_PAST_ANY_FRAME_A_BUFFER_HOLDS, 1, LOWEST_RATE))));
        project.place(vocals, ClipPlacement::at(clip, BAR));

        let region = &audio_regions(&project, DEVICE, every_file_known(&buffer()))[0];

        assert_eq!(region.source_start, usize::MAX);
        assert!(crate::regions::regions_in_frames(std::slice::from_ref(region), |tick| tick * FRAMES_A_TICK as u64, |_| Some(0)).is_empty());
    }

    fn each_time_through(regions: &[AudioRegion]) -> Vec<(u64, u64, usize, bool)> {
        regions.iter().map(|region| (region.start_tick, region.end_tick, region.source_start, region.repeat)).collect()
    }

    #[test]
    fn a_looped_audio_clip_reads_the_same_part_of_its_file_each_time_through_and_the_last_is_cut_where_the_loop_ends() {
        let mut project = bars_long(8);
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let clip = project.add_clip(Clip::audio(2 * BAR, trimmed_by_a_beat(source(TAKE, 0, 192_000, DEVICE))));
        project.place(vocals, ClipPlacement::at(clip, BAR).looping_over(5 * BAR));

        let regions = audio_regions(&project, DEVICE, every_file_known(&buffer()));

        let trimmed = BEAT as usize * FRAMES_A_TICK;
        assert_eq!(each_time_through(&regions), vec![(BAR, 3 * BAR, trimmed, false), (3 * BAR, 5 * BAR, trimmed, true), (5 * BAR, 6 * BAR, trimmed, true)]);
        assert!(regions.iter().all(|region| region.source_frames == 192_000 - trimmed));
    }

    #[test]
    fn a_looped_audio_clip_stops_going_through_at_the_projects_end() {
        let mut project = bars_long(4);
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let clip = project.add_clip(Clip::audio(BAR, source(TAKE, 0, 96_000, DEVICE)));
        project.place(vocals, ClipPlacement::at(clip, BAR).looping_over(7 * BAR));

        let regions = audio_regions(&project, DEVICE, every_file_known(&buffer()));

        assert_eq!(each_time_through(&regions), vec![(BAR, 2 * BAR, 0, false), (2 * BAR, 3 * BAR, 0, true), (3 * BAR, 4 * BAR, 0, true)]);
    }

    #[test]
    fn a_clip_running_past_the_projects_end_is_cut_there() {
        let mut project = bars_long(2);
        with_audio(&mut project, BAR, 4 * BAR, source(TAKE, 0, 96_000, DEVICE));

        let region = &audio_regions(&project, DEVICE, every_file_known(&buffer()))[0];

        assert_eq!((region.start_tick, region.end_tick), (BAR, 2 * BAR));
    }

    #[test]
    fn the_projects_count_of_audio_times_through_is_the_regions_made_for_them() {
        let shapes = [
            ClipPlacement::at(ClipId(0), BAR),
            ClipPlacement::at(ClipId(0), BAR).looping_over(7 * BAR),
            ClipPlacement { offset_ticks: BEAT, ..ClipPlacement::at(ClipId(0), BAR) }.looping_over(7 * BAR),
            ClipPlacement { offset_ticks: BAR - BEAT, ..ClipPlacement::at(ClipId(0), 0) }.looping_over(4 * BAR - 1),
            ClipPlacement::at(ClipId(0), 6 * BAR).looping_over(2 * BAR),
        ];
        for (length, shape) in shapes.map(|shape| (BAR, shape)).into_iter().chain([(0, ClipPlacement::at(ClipId(0), BAR))]) {
            let mut project = bars_long(4);
            let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
            let clip = project.add_clip(Clip::audio(length, source(TAKE, 0, 96_000, DEVICE)));
            project.place(vocals, ClipPlacement { clip, ..shape });

            let regions = audio_regions(&project, DEVICE, every_file_known(&buffer()));

            assert_eq!(regions.len() as u64, project.audio_times_through(), "{shape:?} of a clip {length} ticks long");
        }
    }

    #[test]
    fn a_clip_whose_audio_is_not_in_the_pool_plays_nothing() {
        let mut project = bars_long(8);
        with_audio(&mut project, 0, BAR, source(TAKE, 0, 100, DEVICE));
        with_audio(&mut project, BAR, BAR, source(OTHER, 0, 100, DEVICE));
        let buffer = buffer();

        let regions = audio_regions(&project, DEVICE, |id| (*id == AudioId::new(OTHER)).then(|| buffer.clone()));

        assert_eq!(regions.iter().map(|region| region.start_tick).collect::<Vec<_>>(), vec![BAR]);
    }

    fn the_window_of(project: &Project, track: TrackId) -> AudioWindow {
        let on = &project.clips_on(project.tracks().iter().find(|each| each.id == track).unwrap())[0];
        audio_window(project, on.clip.audio_source().unwrap())
    }

    #[test]
    fn a_clips_window_on_its_file_runs_from_its_source_start_to_its_end_in_the_files_own_frames_at_the_tempo() {
        let mut project = bars_long(8);
        let vocals = with_audio(&mut project, BAR, BAR, source(TAKE, 4_410, 44_100, 44_100));

        assert_eq!(the_window_of(&project, vocals), AudioWindow { rate: 44_100, source_start_frame: 4_410, first_frame: 4_410, end_frame: 48_510, frames_a_tick: 44_100.0 / (2.0 * BEAT as f64) });
    }

    #[test]
    fn a_clip_with_its_start_trimmed_shows_its_file_from_that_far_in() {
        let mut project = bars_long(8);
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let clip = project.add_clip(Clip::audio(BAR, trimmed_by_a_beat(source(TAKE, 100, 96_000, DEVICE))));
        project.place(vocals, ClipPlacement::at(clip, BAR));

        let window = the_window_of(&project, vocals);

        assert_eq!((window.first_frame, window.end_frame), (100 + BEAT * FRAMES_A_TICK as u64, 96_100));
    }

    #[test]
    fn a_window_too_far_into_its_file_to_count_stops_at_the_last_frame_that_can_be_counted() {
        let mut project = bars_long(8);
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let clip = project.add_clip(Clip::audio(BAR, trimmed_by_a_beat(source(TAKE, u64::MAX - 1, 10, DEVICE))));
        project.place(vocals, ClipPlacement::at(clip, BAR));

        let window = the_window_of(&project, vocals);

        assert_eq!((window.first_frame, window.end_frame), (u64::MAX, u64::MAX));
    }

    fn split_at_bar_4() -> (Project, TrackId) {
        let mut project = bars_long(8);
        let vocals = with_audio(&mut project, BAR, 4 * BAR, source(TAKE, 4_410, 441_000, 44_100));
        let take = project.tracks()[0].placements[0].clip;
        project.apply(Command::SplitClip { clip: take, bar: 4 }).unwrap();
        (project, vocals)
    }

    #[test]
    fn the_second_part_of_a_split_reads_its_file_on_from_the_sample_the_cut_falls_on() {
        let (project, _) = split_at_bar_4();
        let two_bars_at_the_device = 2 * BAR as usize * FRAMES_A_TICK;

        let regions = audio_regions(&project, DEVICE, every_file_known(&buffer()));

        let start_at_the_device = start_at_rate(4_410, 44_100, DEVICE);
        let read = regions.iter().map(|region| (region.start_tick, region.end_tick, region.source_start)).collect::<Vec<_>>();
        assert_eq!(read, vec![(BAR, 3 * BAR, start_at_the_device), (3 * BAR, 5 * BAR, start_at_the_device + two_bars_at_the_device)]);
    }

    #[test]
    fn the_second_part_of_a_split_shows_its_file_from_the_sample_the_cut_falls_on_in_the_files_own_frames() {
        let (project, vocals) = split_at_bar_4();
        let two_bars_in_the_file = 4 * 44_100;

        let windows: Vec<AudioWindow> = project
            .clips_on(project.tracks().iter().find(|each| each.id == vocals).unwrap())
            .iter()
            .map(|on| audio_window(&project, on.clip.audio_source().unwrap()))
            .collect();

        assert_eq!(windows.iter().map(|window| (window.first_frame, window.end_frame)).collect::<Vec<_>>(), vec![(4_410, 445_410), (4_410 + two_bars_in_the_file, 445_410)]);
    }

    #[test]
    fn the_second_part_of_a_split_keeps_its_sample_after_a_slower_tempo_so_the_first_part_reads_on_past_it() {
        let (mut project, _) = split_at_bar_4();
        let before = audio_regions(&project, DEVICE, every_file_known(&buffer()));
        project.apply(Command::SetTempo { bpm: 100.0 }).unwrap();
        let clock = project.clock(DEVICE);

        let regions = audio_regions(&project, DEVICE, every_file_known(&buffer()));

        let [first, second] = &regions[..] else { panic!("two parts: {regions:?}") };
        let first_reads_up_to = first.source_start + (clock.frame_at(first.end_tick) - clock.frame_at(first.start_tick)) as usize;
        assert_eq!(second.source_start, before[1].source_start);
        assert!(first_reads_up_to > second.source_start, "the first part stops at {first_reads_up_to}, the second starts at {}", second.source_start);
    }

    fn three_takes_in_a_row_the_middle_one_a_beat_long_each_asking_for_a_long_crossfade() -> Project {
        let mut project = bars_long(8);
        let track = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let ten_seconds = 10 * u64::from(DEVICE);
        let two_seconds = 2 * u64::from(DEVICE);
        let take = |trimmed| source(TAKE, 0, ten_seconds, DEVICE).trimmed(trimmed).crossfaded(two_seconds);
        for (at, length, trimmed) in [(0, BAR, 0), (BAR, BEAT, two_seconds), (BAR + BEAT, BAR, two_seconds)] {
            let clip = project.add_clip(Clip::audio(length, take(trimmed)));
            project.place_clip(track, clip, at);
        }
        project
    }

    #[test]
    fn crossfades_on_both_sides_of_a_short_clip_never_have_three_of_its_tracks_regions_sounding_at_once() {
        let project = three_takes_in_a_row_the_middle_one_a_beat_long_each_asking_for_a_long_crossfade();
        let ten_seconds = SampleBuffer::new(vec![Stereo::SILENCE; 10 * DEVICE as usize]);

        let regions = audio_regions(&project, DEVICE, every_file_known(&ten_seconds));

        let placed = crate::regions::regions_in_frames(&regions, |tick| tick * FRAMES_A_TICK as u64, |_| Some(0));
        let sounding_at = |frame: u64| placed.iter().filter(|region| (region.start_frame..region.end_frame).contains(&frame)).count();
        assert!(placed.iter().all(|region| sounding_at(region.start_frame) <= 2));
        let beat_frames = BEAT as usize * FRAMES_A_TICK;
        assert_eq!(regions.iter().map(|region| (region.fades.crossing_in.half_frames, region.fades.crossing_out.half_frames)).collect::<Vec<_>>(), vec![
            (0, beat_frames),
            (beat_frames, 0),
            (0, 0)
        ]);
    }

    #[test]
    fn a_crossfade_reaches_no_further_than_the_audio_hidden_on_each_side() {
        let mut project = bars_long(8);
        let track = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let a_beat_hidden = BEAT * FRAMES_A_TICK as u64;
        let first = project.add_clip(Clip::audio(BAR, source(TAKE, 0, BAR * FRAMES_A_TICK as u64 + 2 * a_beat_hidden, DEVICE).crossfaded(u64::from(DEVICE) * 4)));
        let second = project.add_clip(Clip::audio(BAR, source(OTHER, 0, 2 * BAR * FRAMES_A_TICK as u64, DEVICE).trimmed(a_beat_hidden / 2)));
        project.place_clip(track, first, 0);
        project.place_clip(track, second, BAR);
        let long = SampleBuffer::new(vec![Stereo::SILENCE; 10 * DEVICE as usize]);

        let regions = audio_regions(&project, DEVICE, every_file_known(&long));

        assert_eq!(regions[0].fades.crossing_out, Crossing { half_frames: a_beat_hidden as usize / 2, shape: Shape::EqualPower });
        assert_eq!(regions[1].fades.crossing_in, regions[0].fades.crossing_out);
    }

    #[test]
    fn clips_of_notes_make_no_regions_and_name_no_files() {
        let mut project = bars_long(8);
        let synth = project.add_track_playing("Synth", Sound::Synth);
        let notes = project.add_clip(Clip::midi(BAR, vec![Note::new(60, 0, BEAT, 100)]));
        project.place_clip(synth, notes, 0);

        assert!(audio_regions(&project, DEVICE, every_file_known(&buffer())).is_empty());
        assert!(audio_files(&project).is_empty());
    }
}
