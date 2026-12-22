use saw_core::{Command, PPQ, Project, TimeSignature, TrackId, TrackSetting};
use saw_engine::{AudioProcessor, AudioRegion, EngineHandle, SampleBuffer, Sequence, Stereo, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const TEMPO_BPM: f64 = 120.0;
const SLOWER_BPM: f64 = 90.0;
const BAR: u64 = 4 * PPQ;
const BAR_FRAMES: usize = 2 * SAMPLE_RATE as usize;
const SHORTEST_EDGE_FADE: usize = SAMPLE_RATE as usize / 500;
const LONGEST_EDGE_FADE: usize = SAMPLE_RATE as usize / 200;
const PAST_THE_PLAY_FADE: usize = SAMPLE_RATE as usize / 10;
const PART_WAY: usize = 60_000;
const SOURCE_START: usize = 1_000;
const STEADY: f32 = 0.5;
const A_TENTH_OF_A_SECOND: usize = SAMPLE_RATE as usize / 10;
const EACH_FRAME_APART: f32 = 1e-6;
const RAMP_FROM: f32 = 0.125;

fn every_frame_different(frames: usize) -> SampleBuffer {
    SampleBuffer::new((0..frames).map(distinct_frame).collect::<Vec<Stereo>>())
}

fn distinct_frame(index: usize) -> Stereo {
    let left = RAMP_FROM + index as f32 * EACH_FRAME_APART;
    Stereo { left, right: -left / 2.0 }
}

fn steady(frames: usize) -> SampleBuffer {
    SampleBuffer::new(vec![Stereo::centred(STEADY); frames])
}

struct Arranged {
    project: Project,
    tracks: Vec<TrackId>,
}

fn tracks(count: usize, cycle_bars: (u64, u64)) -> Arranged {
    let mut project = Project::new(TEMPO_BPM, TimeSignature::new(4, 4));
    let tracks = (0..count).map(|_| project.add_track("Audio")).collect();
    project.set_loop(cycle_bars.0 * BAR, cycle_bars.1 * BAR);
    Arranged { project, tracks }
}

fn region(track: TrackId, bars: (u64, u64), buffer: &SampleBuffer, source_start: usize) -> AudioRegion {
    AudioRegion {
        track,
        start_tick: bars.0 * BAR,
        end_tick: bars.1 * BAR,
        buffer: buffer.clone(),
        source_start,
        source_frames: buffer.frames().len() - source_start,
        repeat: false,
        fades: saw_engine::RegionFades::NONE,
    }
}

fn sequence(project: &Project, regions: &[AudioRegion]) -> Sequence {
    Sequence::from_project_with_audio(project, SAMPLE_RATE, regions)
}

fn playing(project: &Project, regions: &[AudioRegion]) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.load(sequence(project, regions));
    handle.play();
    (handle, processor)
}

fn render(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    let mut interleaved = vec![f32::NAN; frames * CHANNELS];
    processor.process(&mut interleaved, CHANNELS);
    interleaved.chunks(CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect()
}

fn the_buffer_from(buffer: &SampleBuffer, from: usize, frames: usize) -> Vec<Stereo> {
    buffer.frames()[from..from + frames].to_vec()
}

fn lefts(heard: &[Stereo]) -> Vec<f32> {
    heard.iter().map(|frame| frame.left).collect()
}

fn first_at_full(heard: &[f32]) -> usize {
    heard.iter().position(|s| *s == STEADY).expect("reaches full")
}

fn largest_step(heard: &[f32]) -> f32 {
    heard.windows(2).fold(0.0f32, |most, w| most.max((w[1] - w[0]).abs()))
}

fn rises_steadily(heard: &[f32]) -> bool {
    heard.windows(2).all(|w| w[1] >= w[0])
}

fn falls_steadily(heard: &[f32]) -> bool {
    heard.windows(2).all(|w| w[1] <= w[0])
}

fn is_silent(heard: &[Stereo]) -> bool {
    heard.iter().all(|frame| *frame == Stereo::SILENCE)
}

#[test]
fn the_test_bar_lasts_two_seconds() {
    let arranged = tracks(1, (0, 4));
    assert_eq!(arranged.project.frame_at_tick(BAR, SAMPLE_RATE) as usize, BAR_FRAMES);
}

#[test]
fn a_region_is_silent_before_its_start_and_sounds_its_audio_from_its_first_frame() {
    let arranged = tracks(1, (0, 4));
    let audio = every_frame_different(BAR_FRAMES);
    let (_handle, mut processor) = playing(&arranged.project, &[region(arranged.tracks[0], (1, 2), &audio, 0)]);

    let before = render(&mut processor, BAR_FRAMES);
    let from_its_start = render(&mut processor, A_TENTH_OF_A_SECOND);

    assert!(is_silent(&before));
    assert_eq!(
        from_its_start[LONGEST_EDGE_FADE..],
        the_buffer_from(&audio, LONGEST_EDGE_FADE, A_TENTH_OF_A_SECOND - LONGEST_EDGE_FADE)[..]
    );
}

#[test]
fn a_region_starts_part_way_after_a_seek_into_it_from_its_source_start() {
    let arranged = tracks(1, (0, 4));
    let audio = every_frame_different(2 * BAR_FRAMES);
    let (mut handle, mut processor) =
        playing(&arranged.project, &[region(arranged.tracks[0], (0, 2), &audio, SOURCE_START)]);
    render(&mut processor, PAST_THE_PLAY_FADE);

    handle.seek(PART_WAY as u64);
    let after_the_seek = render(&mut processor, A_TENTH_OF_A_SECOND);

    assert_eq!(
        after_the_seek[LONGEST_EDGE_FADE..],
        the_buffer_from(&audio, SOURCE_START + PART_WAY + LONGEST_EDGE_FADE, A_TENTH_OF_A_SECOND - LONGEST_EDGE_FADE)[..]
    );
}

#[test]
fn a_region_that_began_before_the_cycle_plays_on_from_the_cycle_start_after_each_wrap() {
    let arranged = tracks(1, (1, 2));
    let audio = every_frame_different(3 * BAR_FRAMES);
    let (_handle, mut processor) = playing(&arranged.project, &[region(arranged.tracks[0], (0, 3), &audio, 0)]);
    let to_the_cycle_end = 2 * BAR_FRAMES;
    render(&mut processor, to_the_cycle_end);

    for pass in 0..2 {
        let after_the_wrap = render(&mut processor, BAR_FRAMES);

        assert_eq!(
            after_the_wrap[LONGEST_EDGE_FADE..],
            the_buffer_from(&audio, BAR_FRAMES + LONGEST_EDGE_FADE, BAR_FRAMES - LONGEST_EDGE_FADE)[..],
            "pass {pass}"
        );
    }
}

fn kept_across(change: impl FnOnce(&mut Project)) -> (Vec<Stereo>, Vec<Stereo>) {
    let mut arranged = tracks(1, (0, 4));
    let audio = every_frame_different(2 * BAR_FRAMES);
    let regions = [region(arranged.tracks[0], (0, 2), &audio, 0)];
    let (mut handle, mut processor) = playing(&arranged.project, &regions);
    render(&mut processor, PART_WAY);

    change(&mut arranged.project);
    handle.load(sequence(&arranged.project, &regions));
    let after_the_load = render(&mut processor, A_TENTH_OF_A_SECOND);

    (after_the_load, the_buffer_from(&audio, PART_WAY, A_TENTH_OF_A_SECOND))
}

#[test]
fn a_load_keeps_a_playing_region_reading_on_with_no_jump_and_no_fade() {
    let (heard, read_on) = kept_across(|_| {});

    assert_eq!(heard, read_on);
}

#[test]
fn a_load_at_a_new_tempo_keeps_a_playing_region_reading_on_at_its_own_speed() {
    let (heard, read_on) = kept_across(|project| {
        project.apply(Command::SetTempo { bpm: SLOWER_BPM }).unwrap();
    });

    assert_eq!(heard, read_on);
}

const FASTER_BPM: f64 = 160.0;

struct AcrossATempoChange {
    heard: Vec<f32>,
    clip_ends: usize,
}

fn a_one_bar_clip_playing_through_a_change_to(bpm: f64) -> AcrossATempoChange {
    let mut arranged = tracks(1, (0, 4));
    let audio = steady(2 * BAR_FRAMES);
    let regions = [region(arranged.tracks[0], (0, 1), &audio, 0)];
    let (mut handle, mut processor) = playing(&arranged.project, &regions);
    render(&mut processor, PART_WAY);
    let playhead = arranged.project.tick_at_frame(PART_WAY as u64, SAMPLE_RATE);

    arranged.project.apply(Command::SetTempo { bpm }).unwrap();
    handle.load(sequence(&arranged.project, &regions));
    let carried_to = arranged.project.frame_at_tick(playhead, SAMPLE_RATE);
    let clip_ends = (arranged.project.frame_at_tick(BAR, SAMPLE_RATE) - carried_to) as usize;
    AcrossATempoChange { heard: lefts(&render(&mut processor, 2 * BAR_FRAMES)), clip_ends }
}

#[test]
fn a_region_kept_across_a_load_at_a_slower_tempo_is_silent_from_its_clips_end_after_its_fade() {
    let AcrossATempoChange { heard, clip_ends } = a_one_bar_clip_playing_through_a_change_to(SLOWER_BPM);
    let (sounding, after) = heard.split_at(clip_ends);
    let last_at_full = sounding.iter().rposition(|s| *s == STEADY).unwrap();
    let fall = clip_ends - last_at_full;

    assert!(sounding[..=last_at_full].iter().all(|s| *s == STEADY));
    assert!((SHORTEST_EDGE_FADE..=LONGEST_EDGE_FADE).contains(&fall), "falls over {fall} frames");
    assert!(falls_steadily(&sounding[last_at_full..]));
    assert!(after.iter().all(|s| *s == 0.0), "heard past the clip's end");
}

#[test]
fn a_region_kept_across_a_load_at_a_faster_tempo_sounds_up_to_its_clips_end() {
    let AcrossATempoChange { heard, clip_ends } = a_one_bar_clip_playing_through_a_change_to(FASTER_BPM);
    let (sounding, after) = heard.split_at(clip_ends);

    assert!(sounding[..clip_ends - LONGEST_EDGE_FADE].iter().all(|s| *s == STEADY), "stopped before the clip's end");
    assert!(sounding[clip_ends - 1] > 0.0);
    assert!(after.iter().all(|s| *s == 0.0));
}

#[test]
fn a_region_rises_into_its_start_and_falls_into_its_end_each_within_two_to_five_ms() {
    let arranged = tracks(1, (0, 4));
    let audio = steady(A_TENTH_OF_A_SECOND);
    let (_handle, mut processor) = playing(&arranged.project, &[region(arranged.tracks[0], (1, 2), &audio, 0)]);
    render(&mut processor, BAR_FRAMES);

    let heard = lefts(&render(&mut processor, 2 * A_TENTH_OF_A_SECOND));
    let (region, after) = heard.split_at(A_TENTH_OF_A_SECOND);
    let rise = first_at_full(region);
    let last_at_full = region.len() - 1 - region.iter().rev().position(|s| *s == STEADY).unwrap();
    let fall = region.len() - last_at_full;

    assert!((SHORTEST_EDGE_FADE..=LONGEST_EDGE_FADE).contains(&rise), "rises over {rise} frames");
    assert!((SHORTEST_EDGE_FADE..=LONGEST_EDGE_FADE).contains(&fall), "falls over {fall} frames");
    assert!(region[0] < STEADY / SHORTEST_EDGE_FADE as f32);
    assert!(rises_steadily(&region[..=rise]) && falls_steadily(&region[last_at_full..]));
    assert!(after.iter().all(|s| *s == 0.0));
}

#[test]
fn a_region_stopped_by_a_seek_away_fades_out_within_two_to_five_ms() {
    let arranged = tracks(1, (0, 4));
    let audio = steady(2 * BAR_FRAMES);
    let (mut handle, mut processor) = playing(&arranged.project, &[region(arranged.tracks[0], (0, 2), &audio, 0)]);
    render(&mut processor, PART_WAY);

    handle.seek(3 * BAR_FRAMES as u64);
    let heard = lefts(&render(&mut processor, A_TENTH_OF_A_SECOND));
    let gone = heard.iter().position(|s| *s == 0.0).unwrap();

    assert!((SHORTEST_EDGE_FADE..=LONGEST_EDGE_FADE).contains(&gone), "gone after {gone} frames");
    assert!(falls_steadily(&heard));
    assert!(largest_step(&heard) <= STEADY / SHORTEST_EDGE_FADE as f32);
    assert!(heard[gone..].iter().all(|s| *s == 0.0));
}

fn steady_level_heard(arrange: impl FnOnce(&mut Arranged)) -> f32 {
    let mut arranged = tracks(3, (0, 4));
    arrange(&mut arranged);
    let audio = steady(BAR_FRAMES);
    let (_handle, mut processor) = playing(&arranged.project, &[region(arranged.tracks[1], (0, 1), &audio, 0)]);
    render(&mut processor, PAST_THE_PLAY_FADE);
    let heard = render(&mut processor, A_TENTH_OF_A_SECOND);
    assert!(heard.windows(2).all(|w| w[0] == w[1]), "the level has settled");
    heard[0].left / STEADY
}

#[test]
fn a_region_is_heard_at_its_tracks_level() {
    let at_rest = steady_level_heard(|_| {});
    let half_way = steady_level_heard(|arranged| {
        let track = arranged.tracks[1];
        arranged.project.set_track_setting(track, TrackSetting::Volume(saw_core::REST_VOLUME / 2.0)).unwrap();
    });

    assert_eq!(at_rest, 1.0);
    assert_eq!(half_way, 0.25);
}

#[test]
fn a_region_on_a_muted_track_or_beside_a_soloed_one_is_silent() {
    let muted = steady_level_heard(|arranged| {
        let track = arranged.tracks[1];
        arranged.project.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    });
    let beside_a_solo = steady_level_heard(|arranged| {
        let track = arranged.tracks[2];
        arranged.project.set_track_setting(track, TrackSetting::Soloed(true)).unwrap();
    });
    let itself_soloed = steady_level_heard(|arranged| {
        let track = arranged.tracks[1];
        arranged.project.set_track_setting(track, TrackSetting::Soloed(true)).unwrap();
    });

    assert_eq!((muted, beside_a_solo, itself_soloed), (0.0, 0.0, 1.0));
}

#[test]
fn muting_a_track_while_its_region_plays_glides_it_to_silence() {
    let mut arranged = tracks(1, (0, 4));
    let audio = steady(2 * BAR_FRAMES);
    let regions = [region(arranged.tracks[0], (0, 2), &audio, 0)];
    let (mut handle, mut processor) = playing(&arranged.project, &regions);
    render(&mut processor, PART_WAY);

    arranged.project.set_track_setting(arranged.tracks[0], TrackSetting::Muted(true)).unwrap();
    handle.load(sequence(&arranged.project, &regions));
    let heard = lefts(&render(&mut processor, A_TENTH_OF_A_SECOND));

    assert!(falls_steadily(&heard));
    assert!(largest_step(&heard) < STEADY / SHORTEST_EDGE_FADE as f32);
    assert!(heard.last().unwrap().abs() < 1e-4);
}

#[test]
fn a_region_starts_part_way_on_play_from_where_the_playhead_was_put() {
    let arranged = tracks(1, (0, 4));
    let audio = every_frame_different(2 * BAR_FRAMES);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(sequence(&arranged.project, &[region(arranged.tracks[0], (0, 2), &audio, 0)]));
    handle.seek(PART_WAY as u64);
    render(&mut processor, A_TENTH_OF_A_SECOND);

    handle.play();
    render(&mut processor, PAST_THE_PLAY_FADE);
    let heard = render(&mut processor, A_TENTH_OF_A_SECOND);

    assert_eq!(heard, the_buffer_from(&audio, PART_WAY + PAST_THE_PLAY_FADE, A_TENTH_OF_A_SECOND));
}

#[test]
fn a_load_that_adds_a_region_under_the_playhead_starts_it_part_way() {
    let arranged = tracks(1, (0, 4));
    let audio = every_frame_different(2 * BAR_FRAMES);
    let (mut handle, mut processor) = playing(&arranged.project, &[]);
    render(&mut processor, PART_WAY);

    handle.load(sequence(&arranged.project, &[region(arranged.tracks[0], (0, 2), &audio, 0)]));
    let heard = render(&mut processor, A_TENTH_OF_A_SECOND);

    assert_eq!(heard[0], Stereo::SILENCE);
    assert_eq!(
        heard[LONGEST_EDGE_FADE..],
        the_buffer_from(&audio, PART_WAY + LONGEST_EDGE_FADE, A_TENTH_OF_A_SECOND - LONGEST_EDGE_FADE)[..]
    );
}

#[test]
fn edits_and_seeks_while_stopped_leave_nothing_of_where_the_playhead_was_to_be_heard_on_play() {
    let arranged = tracks(1, (0, 4));
    let audio = steady(2 * BAR_FRAMES);
    let regions = [region(arranged.tracks[0], (0, 2), &audio, 0)];
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for place in 1..=8 {
        handle.load(sequence(&arranged.project, &regions));
        handle.seek((place * PART_WAY / 8) as u64);
        render(&mut processor, A_TENTH_OF_A_SECOND);
    }

    handle.seek(3 * BAR_FRAMES as u64);
    handle.play();
    let heard = render(&mut processor, A_TENTH_OF_A_SECOND);

    assert!(is_silent(&heard));
}
