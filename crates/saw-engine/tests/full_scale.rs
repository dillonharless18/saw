use saw_core::{Clip, Note, Project, Sound, TimeSignature};
use saw_engine::{Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const SECOND: usize = SAMPLE_RATE as usize;
const BAR: u64 = 3_840;
const EIGHTH: u64 = 240;
const A1: u8 = 33;
const FULL_SCALE: f32 = 1.0;

fn bass_line(notes: Vec<Note>, bars: u64) -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, bars * BAR);
    let clip = p.add_clip(Clip::midi(bars * BAR, notes));
    let track = p.add_track_playing("Bass", Sound::Bass);
    p.place_clip(track, clip, 0);
    p
}

fn heard(project: &Project, seconds: usize) -> Vec<f32> {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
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

fn assert_within_full_scale(samples: &[f32], how: &str) {
    let not_finite = samples.iter().filter(|s| !s.is_finite()).count();
    assert_eq!(not_finite, 0, "{how}: every sample is a number");
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak <= FULL_SCALE, "{how}: the peak is {peak}, over full scale");
}

#[test]
fn a_bass_line_of_quieter_notes_taken_over_and_louder_ones_gliding_in_never_passes_full_scale() {
    for (groups, quiet, loud) in [(1, 1, 127), (3, 1, 127), (8, 60, 120), (24, 60, 120)] {
        let bars = (EIGHTH + groups * 2 * EIGHTH).div_ceil(BAR);
        let samples = heard(&bass_line(quiet_touching_then_loud_overlapping(groups, quiet, loud), bars), 4);
        assert_within_full_scale(&samples, &format!("{groups} groups of v{quiet} then v{loud}"));
    }
}

#[test]
fn one_such_group_in_a_one_bar_cycle_stays_within_full_scale_and_its_loudest_note_pass_after_pass() {
    let samples = heard(&bass_line(quiet_touching_then_loud_overlapping(1, 1, 127), 1), 16);
    assert_within_full_scale(&samples, "eight passes of the cycle");
    let held_alone = peak(&heard(&bass_line(vec![Note::new(A1, 0, BAR, 127)], 1), 16));
    let line = peak(&samples);
    assert!(line <= AS_LOUD_ALLOWING_THE_FILTER_OPENING_AGAIN * held_alone, "a peak of {line} against {held_alone} held alone");
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

const AS_LOUD_ALLOWING_THE_FILTER_OPENING_AGAIN: f32 = 1.25;

#[test]
fn a_bass_line_of_quieter_notes_taken_over_and_louder_ones_gliding_in_is_never_louder_than_its_loudest_note_held_alone() {
    for (groups, quiet, loud) in [(1, 1, 127), (3, 1, 127), (8, 60, 120), (24, 60, 120)] {
        let bars = (EIGHTH + groups * 2 * EIGHTH).div_ceil(BAR);
        let line = peak(&heard(&bass_line(quiet_touching_then_loud_overlapping(groups, quiet, loud), bars), 4));
        let held_alone = peak(&heard(&bass_line(vec![Note::new(A1, 0, bars * BAR, loud)], bars), 4));
        assert!(
            line <= AS_LOUD_ALLOWING_THE_FILTER_OPENING_AGAIN * held_alone,
            "{groups} groups of v{quiet} then v{loud}: a peak of {line} against {held_alone} for v{loud} held alone"
        );
    }
}

#[test]
fn a_mix_of_more_tracks_than_full_scale_holds_reaches_the_output_held_at_full_scale() {
    let mut p = bass_line(vec![Note::new(A1, 0, BAR, 127)], 1);
    for n in 0..8 {
        let clip = p.add_clip(Clip::midi(BAR, vec![Note::new(A1, 0, BAR, 127)]));
        let track = p.add_track_playing(&format!("Bass {n}"), Sound::Bass);
        p.place_clip(track, clip, 0);
    }
    let samples = heard(&p, 1);
    assert_within_full_scale(&samples, "nine loud bass tracks");
    assert_eq!(peak(&samples), FULL_SCALE, "the mix is loud enough to reach full scale");
}
