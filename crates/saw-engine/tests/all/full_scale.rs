use saw_core::{Clip, Note, Project, Sound, TimeSignature};
use saw_engine::{AudioRegion, SampleBuffer, Sequence, Stereo, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const SECOND: usize = SAMPLE_RATE as usize;
const BAR: u64 = 3_840;
const EIGHTH: u64 = 240;
const A1: u8 = 33;
const LOUDEST: u8 = 127;
const QUIET_THEN_LOUD_GROUPS: [(u64, u8, u8); 4] = [(1, 1, LOUDEST), (3, 1, LOUDEST), (8, 60, 120), (24, 60, 120)];
const FULL_SCALE: f32 = 1.0;
const ROUNDING: f32 = 1e-6;
const DEMO_SECONDS: usize = 4;
const TONE_HZ: f32 = 220.0;
const FAR_FEWER: usize = 10;

fn bass_line(notes: Vec<Note>, bars: u64) -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, bars * BAR);
    let clip = p.add_clip(Clip::midi(bars * BAR, notes));
    let track = p.add_track_playing("Bass", Sound::Bass);
    p.place_clip(track, clip, 0);
    p
}

fn heard(project: &Project, seconds: usize) -> Vec<f32> {
    heard_with_audio(project, &[], seconds)
}

fn heard_with_audio(project: &Project, regions: &[AudioRegion], seconds: usize) -> Vec<f32> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project_with_audio(project, SAMPLE_RATE, regions));
    handle.play();
    let mut buffer = vec![f32::NAN; seconds * SECOND * CHANNELS];
    processor.process(&mut buffer, CHANNELS);
    buffer
}

fn quiet_touching_then_loud_overlapping(groups: u64, quiet: u8, loud: u8) -> Vec<Note> {
    let mut notes = vec![Note::new(A1, 0, EIGHTH, loud)];
    for group in 0..groups {
        let at = EIGHTH + group * 2 * EIGHTH;
        notes.push(Note::new(A1, at, 2 * EIGHTH, quiet));
        notes.push(Note::new(A1, at + EIGHTH, EIGHTH, loud));
    }
    notes
}

fn bars_holding(groups: u64) -> u64 {
    (EIGHTH + groups * 2 * EIGHTH).div_ceil(BAR)
}

fn a1_held(ticks: u64, velocity: u8) -> Vec<Note> {
    vec![Note::new(A1, 0, ticks, velocity)]
}

fn assert_within_full_scale(samples: &[f32], how: &str) {
    let not_finite = samples.iter().filter(|s| !s.is_finite()).count();
    assert_eq!(not_finite, 0, "{how}: every sample is a number");
    let peak = peak(samples);
    assert!(peak <= FULL_SCALE, "{how}: the peak is {peak}, over full scale");
}

#[test]
fn a_bass_line_of_quieter_notes_taken_over_and_louder_ones_gliding_in_never_passes_full_scale() {
    for (groups, quiet, loud) in QUIET_THEN_LOUD_GROUPS {
        let bars = bars_holding(groups);
        let samples = heard(&bass_line(quiet_touching_then_loud_overlapping(groups, quiet, loud), bars), 4);
        assert_within_full_scale(&samples, &format!("{groups} groups of v{quiet} then v{loud}"));
    }
}

#[test]
fn one_such_group_in_a_one_bar_cycle_stays_within_full_scale_and_its_loudest_note_pass_after_pass() {
    let samples = heard(&bass_line(quiet_touching_then_loud_overlapping(1, 1, LOUDEST), 1), 16);
    assert_within_full_scale(&samples, "eight passes of the cycle");
    let held_alone = peak(&heard(&bass_line(a1_held(BAR, LOUDEST), 1), 16));
    let line = peak(&samples);
    assert!(line <= AS_LOUD_ALLOWING_THE_FILTER_OPENING_AGAIN * held_alone, "a peak of {line} against {held_alone} held alone");
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

const AS_LOUD_ALLOWING_THE_FILTER_OPENING_AGAIN: f32 = 1.25;

#[test]
fn a_bass_line_of_quieter_notes_taken_over_and_louder_ones_gliding_in_is_never_louder_than_its_loudest_note_held_alone() {
    for (groups, quiet, loud) in QUIET_THEN_LOUD_GROUPS {
        let bars = bars_holding(groups);
        let line = peak(&heard(&bass_line(quiet_touching_then_loud_overlapping(groups, quiet, loud), bars), 4));
        let held_alone = peak(&heard(&bass_line(a1_held(bars * BAR, loud), bars), 4));
        assert!(
            line <= AS_LOUD_ALLOWING_THE_FILTER_OPENING_AGAIN * held_alone,
            "{groups} groups of v{quiet} then v{loud}: a peak of {line} against {held_alone} for v{loud} held alone"
        );
    }
}

#[test]
fn a_mix_of_more_tracks_than_full_scale_holds_reaches_the_output_held_at_full_scale_by_the_limiter() {
    let mut p = bass_line(a1_held(BAR, LOUDEST), 1);
    for n in 0..8 {
        let clip = p.add_clip(Clip::midi(BAR, a1_held(BAR, LOUDEST)));
        let track = p.add_track_playing(&format!("Bass {n}"), Sound::Bass);
        p.place_clip(track, clip, 0);
    }
    let samples = heard(&p, 1);
    assert_within_full_scale(&samples, "nine loud bass tracks");
    assert!(peak(&samples) >= FULL_SCALE - ROUNDING, "the mix is loud enough to reach full scale, at {}", peak(&samples));
}

fn full_scale_tone(seconds: usize) -> SampleBuffer {
    let frames = seconds * SECOND;
    let at = |frame: usize| (std::f32::consts::TAU * TONE_HZ * frame as f32 / SAMPLE_RATE as f32).sin();
    SampleBuffer::new((0..frames).map(|frame| Stereo::centred(at(frame))).collect::<Vec<Stereo>>())
}

struct DemoWithAFullScaleTone {
    heard: Vec<f32>,
    unlimited: Vec<f32>,
}

fn the_demo_with_a_full_scale_tone_beside_it() -> DemoWithAFullScaleTone {
    let tone = full_scale_tone(DEMO_SECONDS);
    let mut project = Project::demo();
    let track = project.add_track("Imported");
    let (start_tick, end_tick) = project.loop_range();
    let region = AudioRegion { track, start_tick, end_tick, buffer: tone.clone(), source_start: 0, source_frames: tone.frames().len(), repeat: false, fades: saw_engine::RegionFades::NONE };
    DemoWithAFullScaleTone {
        heard: heard_with_audio(&project, &[region], DEMO_SECONDS),
        unlimited: the_sum_unlimited(&heard(&Project::demo(), DEMO_SECONDS), &tone),
    }
}

fn the_sum_unlimited(demo: &[f32], tone: &SampleBuffer) -> Vec<f32> {
    let tone_interleaved = tone.frames().iter().flat_map(|frame| [frame.left, frame.right]);
    demo.iter().zip(tone_interleaved).map(|(demo, tone)| demo + tone).collect()
}

fn touching_full_scale(samples: &[f32]) -> usize {
    samples.iter().filter(|sample| sample.abs() >= FULL_SCALE - ROUNDING).count()
}

#[test]
fn a_full_scale_region_summed_with_the_demo_stays_within_full_scale() {
    let DemoWithAFullScaleTone { heard, unlimited } = the_demo_with_a_full_scale_tone_beside_it();

    assert!(peak(&unlimited) > FULL_SCALE, "the sum goes over full scale unlimited, to {}", peak(&unlimited));
    assert_within_full_scale(&heard, "a full-scale tone summed with the demo");
}

#[test]
fn a_full_scale_region_summed_with_the_demo_is_held_down_not_clipped() {
    let DemoWithAFullScaleTone { heard, unlimited } = the_demo_with_a_full_scale_tone_beside_it();

    let limited = touching_full_scale(&heard);
    let clipped = touching_full_scale(&unlimited.iter().map(|sample| sample.clamp(-FULL_SCALE, FULL_SCALE)).collect::<Vec<f32>>());
    assert!(limited * FAR_FEWER < clipped, "{limited} samples at full scale limited, against {clipped} clipped");
    assert!(limited > 0, "the limiter holds the loudest peaks at full scale");
}
