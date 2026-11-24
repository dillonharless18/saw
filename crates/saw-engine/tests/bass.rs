//! The bass, heard through the engine's control-and-render interface: a
//! second sound for pitched notes, made for the low octaves.

use saw_core::{Clip, Command, Note, Position, Project, Sound, TimeSignature, TrackId};
use saw_engine::{AudioProcessor, EngineHandle, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const SECOND: usize = SAMPLE_RATE as usize;
/// The two bars that loop, in ticks.
const LOOP_TICKS: u64 = 7_680;
/// The bass guitar's lowest note, 41.2 Hz, and the A above it, 55 Hz.
const E1: u8 = 28;
const A1: u8 = 33;
const A1_HZ: usize = 55;
const A4: u8 = 69;
const VELOCITY: u8 = 100;
/// A beat, in ticks.
const BEAT: u64 = 960;
/// Quieter than this is as good as silent.
const INAUDIBLE: f32 = 1e-3;
/// A step between samples this big, in a sound this low, is a click: a
/// sine as loud as the bass at 2 kHz steps about 0.07 a sample at this rate.
const CLICK: f32 = 0.05;
/// More notes than half the engine's voices: held, then restarted in a new
/// sound, they need more voices than there are.
const MANY_NOTES: u8 = 10;
/// Louder than this is clipping once a kit and a synth play too.
const ROOM_LEFT_FOR_THE_REST: f32 = 0.5;

/// A 120 bpm 4/4 project looping two bars, one track playing `sound` holding `pitch` throughout.
fn holding(sound: Sound, pitch: u8) -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)));
    let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(pitch, 0, LOOP_TICKS, VELOCITY)]));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    (p, track)
}

fn engine_with(project: &Project) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    (handle, processor)
}

/// One channel of the next `frames` frames.
fn render(processor: &mut AudioProcessor, frames: usize) -> Vec<f32> {
    let mut buffer = vec![f32::NAN; frames * CHANNELS];
    processor.process(&mut buffer, CHANNELS);
    buffer.iter().step_by(CHANNELS).copied().collect()
}

/// The first `frames` frames of `project` played from its start.
fn played(project: &Project, frames: usize) -> Vec<f32> {
    let (mut handle, mut processor) = engine_with(project);
    handle.play();
    render(&mut processor, frames)
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

/// Upward zero crossings: one for each cycle of a sound with a strong fundamental.
fn cycles(samples: &[f32]) -> usize {
    samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

fn rms(samples: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = samples.fold((0.0, 0usize), |(sum, count), s| (sum + s * s, count + 1));
    (sum / count as f32).sqrt()
}

/// How much of the sound is in its upper harmonics: the strength of the
/// steps from one sample to the next (which grow with frequency) against
/// the strength of the sound.
fn brightness(samples: &[f32]) -> f32 {
    rms(samples.windows(2).map(|w| w[1] - w[0])) / rms(samples.iter().copied())
}

/// The largest step between neighbouring samples.
fn max_step(samples: &[f32]) -> f32 {
    samples.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn a_bass_track_is_heard_at_the_pitch_of_its_note() {
    let (p, _) = holding(Sound::Bass, A1);

    let second = played(&p, SECOND);

    assert!(peak(&second) > 0.1, "the bass is heard ({})", peak(&second));
    let heard = cycles(&second);
    assert!(heard.abs_diff(A1_HZ) <= 1, "{heard} cycles in a second of a {A1_HZ} Hz note");
}

#[test]
fn the_bass_is_not_the_synth_playing_low() {
    let (bass, _) = holding(Sound::Bass, A1);
    let (synth, _) = holding(Sound::Synth, A1);

    // Once each has settled: the bass is the rounder of the two.
    let settled = |p: &Project| played(p, SECOND)[SECOND / 2..].to_vec();
    let (bass, synth) = (settled(&bass), settled(&synth));

    assert!(
        brightness(&bass) < 0.5 * brightness(&synth),
        "bass {} against synth {}",
        brightness(&bass),
        brightness(&synth)
    );
}

#[test]
fn the_bass_opens_bright_and_settles_rounder() {
    let (p, _) = holding(Sound::Bass, A1);

    let second = played(&p, SECOND);
    let (opening, settled) = (&second[SECOND / 100..SECOND / 20], &second[SECOND / 2..]);

    assert!(brightness(opening) > 1.5 * brightness(settled), "{} then {}", brightness(opening), brightness(settled));
}

#[test]
fn the_bass_is_as_strong_on_its_lowest_note_and_leaves_room_for_the_rest() {
    let (low, _) = holding(Sound::Bass, E1);
    let (higher, _) = holding(Sound::Bass, A1);

    let (low, higher) = (peak(&played(&low, SECOND)), peak(&played(&higher, SECOND)));

    assert!(low > 0.8 * higher, "E1 at {low} against A1 at {higher}");
    assert!(low < ROOM_LEFT_FOR_THE_REST && higher < ROOM_LEFT_FOR_THE_REST, "{low}, {higher}");
}

#[test]
fn a_bass_note_starts_and_ends_without_a_click() {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, LOOP_TICKS);
    let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(A1, 0, BEAT, VELOCITY)]));
    let track = p.add_track_playing("Bass", Sound::Bass);
    p.place_clip(track, clip, 0);

    let second = played(&p, SECOND);

    assert!(max_step(&second) < CLICK, "largest step {}", max_step(&second));
    assert!(peak(&second[SECOND * 3 / 4..]) < INAUDIBLE, "the note has died away after its end");
}

#[test]
fn changing_a_tracks_sound_is_heard_while_its_note_is_held() {
    let (mut p, track) = holding(Sound::Synth, A4);
    let (as_bass, _) = holding(Sound::Bass, A4);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let before = render(&mut processor, SECOND / 2);

    p.apply(Command::SetTrackSound { track, sound: Sound::Bass }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    let change = render(&mut processor, SECOND / 2);
    let after = render(&mut processor, SECOND / 4);

    let as_bass = played(&as_bass, SECOND * 5 / 4);
    let ratio = brightness(&after) / brightness(&as_bass[SECOND..]);
    assert!((0.8..1.25).contains(&ratio), "after the change it is as round as a bass ({ratio})");
    // While the synth's note dies away under the bass's, the two saws' edges can meet: no step is steeper than that.
    let (steepest, both_saws) = (max_step(&change), max_step(&before) + max_step(&as_bass));
    assert!(steepest < both_saws, "and the change did not click ({steepest} against {both_saws})");
}

#[test]
fn a_synth_and_a_bass_holding_the_same_note_are_both_heard() {
    let (mut p, _) = holding(Sound::Synth, A1);
    let alone = peak(&played(&p, SECOND)[SECOND / 2..]);
    let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(A1, 0, LOOP_TICKS, VELOCITY)]));
    let bass = p.add_track_playing("Bass", Sound::Bass);
    p.place_clip(bass, clip, 0);

    let both = peak(&played(&p, SECOND)[SECOND / 2..]);

    assert!(both > 1.5 * alone, "{both} with the bass against {alone} without");
}

#[test]
fn every_note_of_a_big_chord_is_still_heard_after_its_sound_changes() {
    let chord = |sound: Sound| {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.set_loop(0, p.tick_at(Position::new(3, 1, 0)));
        // Whole tones up from A1, so that no two notes are the same.
        let notes = (0..MANY_NOTES).map(|n| Note::new(A1 + 2 * n, 0, LOOP_TICKS, VELOCITY)).collect();
        let clip = p.add_clip(Clip::midi(LOOP_TICKS, notes));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);
        (p, track)
    };
    let (mut p, track) = chord(Sound::Synth);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render(&mut processor, SECOND / 2);

    p.apply(Command::SetTrackSound { track, sound: Sound::Bass }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    render(&mut processor, SECOND / 2);
    let after = render(&mut processor, SECOND / 2);

    let always_bass = played(&chord(Sound::Bass).0, SECOND * 3 / 2)[SECOND..].to_vec();
    let ratio = rms(after.iter().copied()) / rms(always_bass.iter().copied());
    assert!((0.95..1.05).contains(&ratio), "as strong as the same chord always on a bass ({ratio})");
}
