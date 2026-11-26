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
/// Slower than this to come in, in seconds, is slow.
const SLOWLY: f32 = 0.1;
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
/// Coming in sooner than this, in seconds, cannot be told from coming in at once.
const SOONEST_HEARD: f32 = 0.01;
/// Less than this of a sound being something other than its note repeating, and there is no breath in it to hear.
const NO_BREATH: f32 = 0.1;
/// Each sax is at least this many times as bright as the next bigger one.
const DARKER: f32 = 1.2;
/// A pitch that goes up and down by more than this share of itself, in time with a vibrato, wavers. (Measured
/// with the engine's vibrato taken out, the breathiest sound, the flute, reads 0.0006; with it in, 0.0038.)
const WAVERS: f32 = 0.002;
/// About how many times a second the engine's vibrato goes up and down.
const VIBRATO_HZ: f32 = 5.2;
/// Within this of 1, what is left of a held note is all of it: the sound is steady.
const STEADY: f32 = 0.05;
/// With less than this left a second in, a held note is fading.
const FADING: f32 = 0.7;
/// Sooner than this, in seconds, is at once.
const AT_ONCE: f32 = 0.03;
/// A high note, 2093 Hz, and how many samples fourteen of its cycles take (321.07).
const C7: u8 = 96;
const FOURTEEN_CYCLES_OF_C7: usize = 321;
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

/// The pitch heard, finer than one sample of delay: as `pitch_hz` finds it, then placed between the delays
/// either side of the best by how well the sound matches itself at each.
fn fine_pitch_hz(samples: &[f32], near: f32) -> f32 {
    let rate = SAMPLE_RATE as f32;
    let alike = |lag: usize| -> f32 { samples[lag..].iter().zip(samples).map(|(a, b)| a * b).sum() };
    let best = (rate / pitch_hz(samples, near)).round() as usize;
    let (before, at, after) = (alike(best - 1), alike(best), alike(best + 1));
    // The top of the curve through the three.
    let cycle = best as f32 + 0.5 * (before - after) / (before - 2.0 * at + after);
    rate / cycle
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

/// How much brighter the sound is as it starts than once it has settled: over 1 for a pluck, under 1 for a swell.
fn bright_at_first(samples: &[f32]) -> f32 {
    brightness(&samples[SECOND / 200..SECOND / 30]) / brightness(&samples[SECOND * 3 / 20..SECOND * 3 / 10])
}

/// How much of the sound is not its note repeating: how far it is from itself one cycle on, early in the note
/// (before much vibrato has come in). Breath is; so, less, are two saws drifting against each other, and
/// anything bright, the cycle being no whole number of samples.
fn breathiness(samples: &[f32], hz: f32) -> f32 {
    let cycle = (SAMPLE_RATE as f32 / hz).round() as usize;
    let early = &samples[SECOND / 20..SECOND * 3 / 20];
    rms(early[cycle..].iter().zip(early).map(|(a, b)| a - b)) / rms(early.iter().copied())
}

/// What is measured of a sound to tell it from another, each with its name. A measure too small to hear a
/// difference in is counted as its floor, so that two sounds with next to none of something are alike in it.
fn measures(samples: &[f32]) -> [(&'static str, f32); 6] {
    [
        ("brightness", brightness(&samples[SECOND / 10..SECOND / 4])),
        ("seconds to come in", comes_in(samples).max(SOONEST_HEARD)),
        ("left while held", left_while_held(samples).max(DIED_AWAY)),
        ("fullness", fullness(samples, A3_HZ).max(HOLLOW)),
        ("bright at first", bright_at_first(samples)),
        ("breathiness", breathiness(samples, A3_HZ).max(NO_BREATH)),
    ]
}

/// How far the pitch of a stretch of sound wavers at about the rate of a vibrato, as a share of the pitch:
/// the pitch is read over one short stretch after another, each a little on from the last, and the part of
/// those readings that goes up and down `VIBRATO_HZ` times a second is measured. Breath makes each reading
/// a little off, but not in time with anything.
fn waver_of(samples: &[f32]) -> f32 {
    let (stretch, on) = (SECOND / 25, SECOND / 100);
    let readings: Vec<f32> = samples.windows(stretch).step_by(on).map(|w| fine_pitch_hz(w, A3_HZ)).collect();
    let mean = readings.iter().sum::<f32>() / readings.len() as f32;
    let turn = |n: usize| std::f32::consts::TAU * VIBRATO_HZ * (n * on) as f32 / SAMPLE_RATE as f32;
    let (with_sin, with_cos) = readings.iter().enumerate().fold((0.0, 0.0), |(s, c), (n, hz)| {
        (s + (hz - mean) * turn(n).sin(), c + (hz - mean) * turn(n).cos())
    });
    2.0 * with_sin.hypot(with_cos) / readings.len() as f32 / A3_HZ
}

/// How far `sound` wavers once a held note's vibrato has come in.
fn waver(sound: Sound) -> f32 {
    waver_of(&a3_held(sound)[SECOND * 3 / 4..])
}

/// The saxes, biggest last: one instrument in three sizes.
const SAXES: [Sound; 3] = [Sound::AltoSax, Sound::TenorSax, Sound::BaritoneSax];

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
fn every_two_instruments_are_clearly_different() {
    let measured: Vec<_> = pitched().into_iter().map(|sound| (sound, measures(&a3_held(sound)))).collect();

    for (n, (one, of_one)) in measured.iter().enumerate() {
        for (other, of_other) in &measured[n + 1..] {
            // The saxes are one instrument: see the test of how they differ.
            if SAXES.contains(one) && SAXES.contains(other) {
                continue;
            }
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
fn the_warm_pad_comes_in_slowly_and_every_other_sound_clearly_sooner() {
    let pad = comes_in(&a3_held(Sound::WarmPad));
    assert!(pad > SLOWLY, "the pad comes in over {pad} s");

    for sound in pitched().into_iter().filter(|sound| *sound != Sound::WarmPad) {
        let seconds = comes_in(&a3_held(sound));
        assert!(CLEARLY * seconds < pad, "{sound:?} comes in over {seconds} s, the pad over {pad} s");
    }
}

#[test]
fn the_saxes_are_darker_the_bigger_they_are() {
    let bright: Vec<f32> = SAXES.iter().map(|sax| brightness(&a3_held(*sax)[SECOND / 2..])).collect();

    assert!(bright[0] > DARKER * bright[1], "alto {} against tenor {}", bright[0], bright[1]);
    assert!(bright[1] > DARKER * bright[2], "tenor {} against baritone {}", bright[1], bright[2]);
}

#[test]
fn the_flute_and_the_saxes_have_breath_in_them_and_the_synth_none() {
    let breath = |sound: Sound| breathiness(&a3_held(sound), A3_HZ);

    for sound in [Sound::Flute, Sound::AltoSax, Sound::TenorSax, Sound::BaritoneSax] {
        assert!(breath(sound) > CLEARLY * NO_BREATH, "{sound:?}: {}", breath(sound));
    }
    assert!(breath(Sound::Synth) < NO_BREATH, "the synth: {}", breath(Sound::Synth));
}

#[test]
fn a_note_with_breath_in_it_is_played_the_same_every_time() {
    assert_eq!(a3_held(Sound::Flute), a3_held(Sound::Flute));
}

#[test]
fn the_brass_swells_open_and_the_pluck_closes() {
    let (brass, pluck) = (bright_at_first(&a3_held(Sound::Brass)), bright_at_first(&a3_held(Sound::Pluck)));

    assert!(CLEARLY * brass < 1.0, "the brass is darker as it starts ({brass} of its settled brightness)");
    assert!(pluck > CLEARLY, "the pluck is brighter as it starts ({pluck})");
}

#[test]
fn the_organ_is_steady_while_held_and_the_bell_rings_down() {
    let (organ, bell) = (left_while_held(&a3_held(Sound::Organ)), left_while_held(&a3_held(Sound::Bell)));

    assert!((organ - 1.0).abs() < STEADY, "the organ a second in is as it began ({organ})");
    assert!((DIED_AWAY..FADING).contains(&bell), "the bell is fading but not gone ({bell})");
}

#[test]
fn the_organ_is_on_at_once_and_off_at_once_with_harmonics_stacked_on_its_note() {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, LOOP_TICKS);
    let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(A3, 0, BEAT, VELOCITY)]));
    let track = p.add_track_playing("Organ", Sound::Organ);
    p.place_clip(track, clip, 0);
    let heard = played(&p, SECOND);

    assert!(comes_in(&heard) < AT_ONCE, "on within {} s", comes_in(&heard));
    let after = &heard[BEAT_FRAMES + (AT_ONCE * SECOND as f32) as usize..];
    assert!(peak(after) < INAUDIBLE, "off within {AT_ONCE} s of its note's end ({} left)", peak(after));
    let (organ, sub) = (brightness(&a3_held(Sound::Organ)[SECOND / 2..]), brightness(&a3_held(Sound::SubBass)[SECOND / 20..SECOND / 4]));
    assert!(organ > CLEARLY * sub, "more than its note alone: {organ} against a plain tone's {sub}");
}

#[test]
fn the_strings_are_the_pads_kind_of_sound_brighter_and_quicker_to_come_in() {
    let (strings, pad) = (a3_held(Sound::Strings), a3_held(Sound::WarmPad));

    assert!(
        brightness(&strings[SECOND..]) > CLEARLY * brightness(&pad[SECOND..]),
        "brighter: {} against {}",
        brightness(&strings[SECOND..]),
        brightness(&pad[SECOND..])
    );
    assert!(CLEARLY * comes_in(&strings) < comes_in(&pad), "quicker: {} against {}", comes_in(&strings), comes_in(&pad));
    assert!(fullness(&strings, A3_HZ) > FULL, "and full, as two saws are");
}

#[test]
fn the_sub_bass_is_a_plain_tone_that_booms_on_after_a_short_note_and_dies_away_held() {
    let held = played(&holding(Sound::SubBass, A1).0, SECOND * 3 / 2);
    let heard = cycles(&held[..SECOND]);
    assert!(heard.abs_diff(A1_HZ) <= 1, "{heard} cycles in a second of a {A1_HZ} Hz note: one crossing a cycle, as a plain tone has");
    let (sub, bass) = (brightness(&held[SECOND / 20..SECOND / 4]), brightness(&played(&holding(Sound::Bass, A1).0, SECOND / 4)[SECOND / 20..]));
    assert!(CLEARLY * sub < bass, "plainer than the bass on the same low note: {sub} against {bass}");
    let left = left_while_held(&held);
    assert!((DIED_AWAY..FADING).contains(&left), "dying away while held ({left} left after a second)");

    // A sixteenth of a beat's note is over in 30 ms; the boom is still there a fifth of a second on.
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, LOOP_TICKS);
    let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(A1, 0, BEAT / 16, VELOCITY)]));
    let track = p.add_track_playing("Sub", Sound::SubBass);
    p.place_clip(track, clip, 0);
    let short = played(&p, SECOND);
    assert!(peak(&short[SECOND / 5..]) > 10.0 * INAUDIBLE, "it booms on after a short note");
}

#[test]
fn the_flute_and_the_saxes_waver_in_pitch_and_what_has_no_vibrato_does_not() {
    for sound in [Sound::Flute, Sound::AltoSax, Sound::TenorSax, Sound::BaritoneSax] {
        assert!(waver(sound) > WAVERS, "{sound:?}: {}", waver(sound));
    }
    for sound in [Sound::Organ, Sound::Synth, Sound::Lead] {
        assert!(waver(sound) < WAVERS / CLEARLY, "{sound:?}: {}", waver(sound));
    }
}

#[test]
fn a_high_bell_keeps_to_its_note() {
    // Fourteen cycles of C7 are 321 samples very nearly, so a sound made only of C7 and its harmonics is the
    // same 321 samples on. Tones folded down from above the highest the engine can play are not.
    let heard = played(&holding(Sound::Bell, C7).0, SECOND / 5);
    let early = &heard[SECOND / 20..SECOND * 3 / 20];
    let strays = rms(early[FOURTEEN_CYCLES_OF_C7..].iter().zip(early).map(|(a, b)| a - b)) / rms(early.iter().copied());

    assert!(strays < NO_BREATH, "{strays} of it is not C7");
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

#[test]
fn a_held_note_whose_track_becomes_the_drum_kit_dies_away_and_is_not_struck_as_a_hit() {
    let kick = saw_core::Pad::Kick.pitch();
    let (synth, synth_track) = holding(Sound::Synth, kick);
    let (drums, drum_track) = holding(Sound::DrumKit, kick);
    assert_eq!(synth_track, drum_track);
    let (mut handle, mut processor) = engine_with(&synth);
    handle.play();
    render(&mut processor, SECOND / 2);

    handle.load(Sequence::from_project(&drums, SAMPLE_RATE));
    let dying_away = render(&mut processor, SECOND / 5);
    let after = render(&mut processor, SECOND / 2);

    assert!(peak(&dying_away[..SECOND / 1000]) > INAUDIBLE);
    assert_eq!(peak(&after), 0.0);
}
