//! The sounds for pitched notes, heard through the engine's
//! control-and-render interface: every one the core lists, and then the
//! bass, which is made for the low octaves.

use saw_core::{Clip, Command, Note, Position, Project, SOUNDS, Sound, TimeSignature, TrackId};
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
const A3: u8 = 57;
const A3_HZ: f32 = 220.0;
const A4: u8 = 69;
const VELOCITY: u8 = 100;
const SOFT: u8 = 50;
const HARD: u8 = 127;
/// A single note is no louder than this: a chord of several must still leave room.
const LOUDEST_NOTE: f32 = 0.3;
/// And no quieter than this: every sound is heard beside the others.
const QUIETEST_NOTE: f32 = 0.08;
/// A sound that matches itself this well at half a delay, against how well
/// it does at the whole one, repeats at the half.
const AS_ALIKE: f32 = 0.95;
/// How near the pitch heard must be to the note's, as a share of it: under a fifth of a semitone.
const IN_TUNE: f32 = 0.01;
/// Slower than this to come in, in seconds, is slow; quicker than `AT_ONCE` is at once.
const SLOWLY: f32 = 0.1;
const AT_ONCE: f32 = 0.03;
/// Less than this left of a held note, against its start, and it has died away.
const DIED_AWAY: f32 = 0.02;
/// Below this a sound is hollow (see `fullness`); above `FULL` it is full.
const HOLLOW: f32 = 0.2;
const FULL: f32 = 0.5;
/// A beat and two beats in, at 120 bpm, in ticks and in frames.
const TWO_BEATS: u64 = 2 * BEAT;
const THREE_BEATS: u64 = 3 * BEAT;
const BEAT_FRAMES: usize = SECOND / 2;
/// A moment, in ticks (a hundredth of a second at 120 bpm): well inside the time the synth takes to die away.
const JUST_AFTER: u64 = 20;
/// Every voice the engine has, and so as many notes as fill them.
const EVERY_VOICE: u8 = 16;
/// Two renders this near each other, sample for sample, are the same sound.
const THE_SAME: f32 = 1e-4;
/// Two sounds are clearly different when something measured of them differs by this many times.
const CLEARLY: f32 = 1.5;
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
    holding_struck(sound, pitch, VELOCITY)
}

/// As `holding`, the note struck this hard.
fn holding_struck(sound: Sound, pitch: u8, velocity: u8) -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)));
    let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(pitch, 0, LOOP_TICKS, velocity)]));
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

/// Every sound whose notes are pitches.
fn pitched() -> Vec<Sound> {
    SOUNDS.into_iter().filter(|sound| !sound.is_kit()).collect()
}

/// A second and a half of `sound` holding A3.
fn a3_held(sound: Sound) -> Vec<f32> {
    played(&holding(sound, A3).0, SECOND * 3 / 2)
}

/// The pitch heard, in Hz, looked for within most of an octave either side
/// of `near`: the delay at which the sound best matches itself is one
/// cycle. Unless it matches itself as well at half that delay: then it is
/// the octave above, two of whose cycles were found.
fn pitch_hz(samples: &[f32], near: f32) -> f32 {
    let rate = SAMPLE_RATE as f32;
    let (shortest, longest) = ((rate / (near * 1.8)) as usize, (rate / (near / 1.8)) as usize);
    let alike = |lag: usize| -> f32 { samples[lag..].iter().zip(samples).map(|(a, b)| a * b).sum() };
    let found = (shortest..=longest).max_by(|a, b| alike(*a).total_cmp(&alike(*b))).unwrap();
    let cycle = if alike(found / 2) >= AS_ALIKE * alike(found) { found / 2 } else { found };
    rate / cycle as f32
}

/// How long the sound takes to come in: the seconds until it first reaches half its loudest.
fn comes_in(samples: &[f32]) -> f32 {
    let half = peak(samples) / 2.0;
    samples.iter().position(|s| s.abs() >= half).unwrap() as f32 / SAMPLE_RATE as f32
}

/// How much of the sound is left a second into a held note, against how strong it was soon after it began.
fn left_while_held(samples: &[f32]) -> f32 {
    rms(samples[SECOND..SECOND * 6 / 5].iter().copied()) / rms(samples[SECOND / 20..SECOND / 4].iter().copied())
}

/// How far the sound is from a hollow one, whose second half-cycle is its
/// first upside down (a square wave: odd harmonics only). 0 is hollow.
fn fullness(samples: &[f32], hz: f32) -> f32 {
    let half_cycle = (SAMPLE_RATE as f32 / hz / 2.0).round() as usize;
    let settled = &samples[SECOND / 2..SECOND];
    rms(settled[half_cycle..].iter().zip(settled).map(|(a, b)| a + b)) / rms(settled.iter().copied())
}

/// What is measured of a sound to tell it from another, each with its name.
fn measures(samples: &[f32]) -> [(&'static str, f32); 4] {
    [
        ("brightness", brightness(&samples[SECOND / 10..SECOND / 4])),
        ("seconds to come in", comes_in(samples)),
        ("left while held", left_while_held(samples)),
        ("fullness", fullness(samples, A3_HZ)),
    ]
}

#[test]
fn every_pitched_sound_is_heard_at_the_pitch_of_its_note() {
    for sound in pitched() {
        let heard = pitch_hz(&a3_held(sound)[SECOND / 20..SECOND * 3 / 10], A3_HZ);

        assert!((heard - A3_HZ).abs() < A3_HZ * IN_TUNE, "{sound:?} plays A3 ({A3_HZ} Hz) at {heard} Hz");
    }
}

#[test]
fn every_pitched_sound_is_loud_enough_to_hear_and_leaves_room_for_the_rest() {
    for sound in pitched() {
        let loudest = peak(&a3_held(sound));

        assert!((QUIETEST_NOTE..LOUDEST_NOTE).contains(&loudest), "{sound:?} peaks at {loudest}");
    }
}

#[test]
fn every_two_pitched_sounds_are_clearly_different() {
    let measured: Vec<_> = pitched().into_iter().map(|sound| (sound, measures(&a3_held(sound)))).collect();

    for (n, (one, of_one)) in measured.iter().enumerate() {
        for (other, of_other) in &measured[n + 1..] {
            let apart = of_one.iter().zip(of_other).any(|((_, a), (_, b))| a.max(*b) > CLEARLY * a.min(*b));
            assert!(apart, "{one:?} {of_one:?} against {other:?} {of_other:?}");
        }
    }
}

#[test]
fn every_pitched_sound_starts_from_nothing_and_dies_away_after_its_note() {
    for sound in pitched() {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.set_loop(0, LOOP_TICKS);
        let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(A3, 0, BEAT, VELOCITY)]));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);

        let heard = played(&p, SECOND * 2);

        // The first half a thousandth of a second is far below the loudest: it does not begin with a click.
        let opening = peak(&heard[..SECOND / 2_000]);
        assert!(opening < 0.25 * peak(&heard), "{sound:?} opens at {opening} of a peak of {}", peak(&heard));
        assert!(peak(&heard[SECOND * 3 / 2..]) < INAUDIBLE, "{sound:?} has died away a second after its note");
    }
}

#[test]
fn the_electric_piano_is_brighter_struck_hard_not_only_louder() {
    let struck = |velocity: u8| played(&holding_struck(Sound::ElectricPiano, A3, velocity).0, SECOND / 4);
    let (soft, hard) = (struck(SOFT), struck(HARD));

    assert!(peak(&hard) > CLEARLY * peak(&soft), "louder: {} against {}", peak(&hard), peak(&soft));
    assert!(
        brightness(&hard) > CLEARLY * brightness(&soft),
        "brighter: {} against {}",
        brightness(&hard),
        brightness(&soft)
    );
}

#[test]
fn the_electric_piano_rings_on_and_fades_while_its_note_is_held() {
    let left = left_while_held(&a3_held(Sound::ElectricPiano));

    assert!((0.05..0.7).contains(&left), "{left} of it is left after a second");
}

#[test]
fn the_warm_pad_comes_in_slowly_and_the_others_at_once() {
    for sound in pitched() {
        let seconds = comes_in(&a3_held(sound));
        if sound == Sound::WarmPad {
            assert!(seconds > SLOWLY, "the pad comes in over {seconds} s");
        } else {
            assert!(seconds < AT_ONCE, "{sound:?} comes in over {seconds} s");
        }
    }
}

#[test]
fn the_pluck_has_died_away_a_second_into_a_held_note() {
    let left = left_while_held(&a3_held(Sound::Pluck));

    assert!(left < DIED_AWAY, "{left} of it is left");
}

#[test]
fn the_pitch_measure_tells_a_note_from_the_octave_above() {
    let heard = pitch_hz(&a3_held(Sound::Synth)[SECOND / 20..SECOND * 3 / 10], A3_HZ / 2.0);

    assert!((heard - A3_HZ).abs() < A3_HZ * IN_TUNE, "looking near the octave below, A3 is still heard at {heard} Hz");
}

#[test]
fn plucks_that_have_faded_out_give_up_their_voices_before_a_note_that_is_dying_away() {
    // On a synth track: one note for a beat, and another starting just after it ends, while the first is still dying away.
    let two_notes = || {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.set_loop(0, LOOP_TICKS);
        let notes = vec![Note::new(A3, TWO_BEATS, BEAT, VELOCITY), Note::new(A4, THREE_BEATS + JUST_AFTER, BEAT, VELOCITY)];
        let clip = p.add_clip(Clip::midi(LOOP_TICKS, notes));
        let track = p.add_track_playing("Synth", Sound::Synth);
        p.place_clip(track, clip, 0);
        p
    };
    // And the same beside a pluck track holding a long note on every voice, all faded out by the second beat.
    let mut beside_plucks = two_notes();
    let held = (0..EVERY_VOICE).map(|n| Note::new(A1 + n, 0, LOOP_TICKS, VELOCITY)).collect();
    let clip = beside_plucks.add_clip(Clip::midi(LOOP_TICKS, held));
    let plucks = beside_plucks.add_track_playing("Pluck", Sound::Pluck);
    beside_plucks.place_clip(plucks, clip, 0);

    let from_the_second_beat = |p: &Project| played(p, 4 * BEAT_FRAMES)[2 * BEAT_FRAMES..].to_vec();
    let (alone, beside) = (from_the_second_beat(&two_notes()), from_the_second_beat(&beside_plucks));

    let furthest = alone.iter().zip(&beside).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(furthest < THE_SAME, "the synth's notes are heard as they are without the plucks ({furthest} apart)");
}

#[test]
fn the_lead_is_a_hollow_sound_and_the_synth_a_full_one() {
    let (lead, synth) = (fullness(&a3_held(Sound::Lead), A3_HZ), fullness(&a3_held(Sound::Synth), A3_HZ));

    assert!(lead < HOLLOW, "the lead's second half-cycle is its first upside down ({lead})");
    assert!(synth > FULL, "the synth's is not ({synth})");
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
