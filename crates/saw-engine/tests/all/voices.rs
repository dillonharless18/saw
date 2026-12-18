use saw_core::{Clip, Command, GlideTime, Note, Position, Project, SOUNDS, Sound, TimeSignature, TrackId};
use saw_engine::{AudioProcessor, EngineHandle, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const SECOND: usize = SAMPLE_RATE as usize;
const A_SECOND_AND_A_HALF: usize = SECOND * 3 / 2;
const TWO_BAR_LOOP_TICKS: u64 = 7_680;
const E1_THE_BASS_GUITARS_LOWEST: u8 = 28;
const A1: u8 = 33;
const A1_HZ: usize = 55;
const A3: u8 = 57;
const A3_HZ: f32 = 220.0;
const A4: u8 = 69;
const VELOCITY: u8 = 100;
const SOFT: u8 = 50;
const HARD: u8 = 127;
const LOUDEST_NOTE_LEAVING_ROOM_FOR_A_CHORD: f32 = 0.3;
const QUIETEST_NOTE_HEARD_BESIDE_THE_OTHERS: f32 = 0.08;
const REPEATS_AT_HALF_THE_DELAY_WHEN_AS_ALIKE: f32 = 0.95;
const IN_TUNE: f32 = 0.01;
const SLOW_TO_COME_IN_SECONDS: f32 = 0.1;
const DIED_AWAY: f32 = 0.02;
const HOLLOW: f32 = 0.2;
const FULL: f32 = 0.5;
const FULL_SCALE: f32 = 1.0;
const TWO_BEATS: u64 = 2 * BEAT;
const THREE_BEATS: u64 = 3 * BEAT;
const BEAT_FRAMES: usize = SECOND / 2;
const JUST_AFTER_WHILE_THE_SYNTH_DIES_AWAY: u64 = 20;
const EVERY_VOICE: u8 = 16;
const THE_SAME: f32 = 1e-4;
const SOONEST_HEARD: f32 = 0.01;
const NO_BREATH: f32 = 0.1;
const QUIETEST_BREATH_HEARD: f32 = 0.005;
const WELL_UNDER_THE_NOTE: f32 = 0.1;
const TWO_UNRELATED_BREATHS_ADD_UP_TO: f32 = std::f32::consts::SQRT_2;
const DARKER: f32 = 1.2;
const WAVERS: f32 = 0.002;
const VIBRATO_HZ: f32 = 5.2;
const STEADY: f32 = 0.05;
const FADING: f32 = 0.7;
const AT_ONCE: f32 = 0.03;
const C7: u8 = 96;
const C7_HZ: f32 = 2093.0;
const FOURTEEN_CYCLES_OF_C7: usize = 321;
const CLEARLY: f32 = 1.5;
const BEAT: u64 = 960;
const INAUDIBLE: f32 = 1e-3;
const CLICK: f32 = 0.05;
const MANY_NOTES: u8 = 10;
const ROOM_LEFT_FOR_THE_REST: f32 = 0.5;
const C_SHARP_2: u8 = 37;
const D2: u8 = 38;
const D2_HZ: f32 = 73.42;
const E2: u8 = 40;
const C_SHARP_4: u8 = 61;
const E4: u8 = 64;
const REPEATS_AS_ONE_NOTE: f32 = 0.9;
const A_RELEASE_TAIL_IN: u64 = BEAT / 50;
const FADED_AFTER_ITS_RELEASE: usize = SECOND / 10;

type NamedMeasure = (&'static str, f32);

fn holding(sound: Sound, pitch: u8) -> (Project, TrackId) {
    holding_struck(sound, pitch, VELOCITY)
}

fn holding_struck(sound: Sound, pitch: u8, velocity: u8) -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)).unwrap());
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(pitch, 0, TWO_BAR_LOOP_TICKS, velocity)]));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    (p, track)
}

fn engine_with(project: &Project) -> (EngineHandle, AudioProcessor) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    (handle, processor)
}

fn render_left(processor: &mut AudioProcessor, frames: usize) -> Vec<f32> {
    let mut buffer = vec![f32::NAN; frames * CHANNELS];
    processor.process(&mut buffer, CHANNELS);
    buffer.iter().step_by(CHANNELS).copied().collect()
}

fn played_from_its_start(project: &Project, frames: usize) -> Vec<f32> {
    let (mut handle, mut processor) = engine_with(project);
    handle.play();
    render_left(&mut processor, frames)
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

fn upward_zero_crossings(samples: &[f32]) -> usize {
    samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

fn rms(samples: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = samples.fold((0.0, 0usize), |(sum, count), s| (sum + s * s, count + 1));
    (sum / count as f32).sqrt()
}

fn brightness(samples: &[f32]) -> f32 {
    let steps_which_grow_with_frequency = rms(samples.windows(2).map(|w| w[1] - w[0]));
    let strength_of_the_sound = rms(samples.iter().copied());
    steps_which_grow_with_frequency / strength_of_the_sound
}

fn max_step(samples: &[f32]) -> f32 {
    samples.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

fn pitched() -> Vec<Sound> {
    SOUNDS.into_iter().filter(|sound| !sound.is_kit()).collect()
}

fn a3_held(sound: Sound) -> Vec<f32> {
    played_from_its_start(&holding(sound, A3).0, A_SECOND_AND_A_HALF)
}

fn how_alike_one_delay_on(samples: &[f32], delay: usize) -> f32 {
    samples[delay..].iter().zip(samples).map(|(a, b)| a * b).sum()
}

fn delays_most_of_an_octave_either_side(near: f32) -> (usize, usize) {
    let rate = SAMPLE_RATE as f32;
    ((rate / (near * 1.8)) as usize, (rate / (near / 1.8)) as usize)
}

fn pitch_hz(samples: &[f32], near: f32) -> f32 {
    let rate = SAMPLE_RATE as f32;
    let (shortest, longest) = delays_most_of_an_octave_either_side(near);
    let alike = |delay: usize| how_alike_one_delay_on(samples, delay);
    let best_match_one_cycle = (shortest..=longest).max_by(|a, b| alike(*a).total_cmp(&alike(*b))).unwrap();
    let two_cycles_of_the_octave_above_were_found =
        alike(best_match_one_cycle / 2) >= REPEATS_AT_HALF_THE_DELAY_WHEN_AS_ALIKE * alike(best_match_one_cycle);
    let cycle = if two_cycles_of_the_octave_above_were_found { best_match_one_cycle / 2 } else { best_match_one_cycle };
    rate / cycle as f32
}

fn top_of_the_curve_through(before: f32, at: f32, after: f32) -> f32 {
    0.5 * (before - after) / (before - 2.0 * at + after)
}

fn fine_pitch_hz(samples: &[f32], near: f32) -> f32 {
    let rate = SAMPLE_RATE as f32;
    let alike = |delay: usize| how_alike_one_delay_on(samples, delay);
    let best = (rate / pitch_hz(samples, near)).round() as usize;
    let (before, at, after) = (alike(best - 1), alike(best), alike(best + 1));
    let cycle = best as f32 + top_of_the_curve_through(before, at, after);
    rate / cycle
}

fn comes_in(samples: &[f32]) -> f32 {
    let half_its_loudest = peak(samples) / 2.0;
    samples.iter().position(|s| s.abs() >= half_its_loudest).unwrap() as f32 / SAMPLE_RATE as f32
}

fn left_while_held(samples: &[f32]) -> f32 {
    let a_second_in = rms(samples[SECOND..SECOND * 6 / 5].iter().copied());
    let soon_after_it_began = rms(samples[SECOND / 20..SECOND / 4].iter().copied());
    a_second_in / soon_after_it_began
}

fn fullness(samples: &[f32], hz: f32) -> f32 {
    let half_cycle = (SAMPLE_RATE as f32 / hz / 2.0).round() as usize;
    let settled = &samples[SECOND / 2..SECOND];
    let what_a_hollow_sound_cancels_to_nothing = settled[half_cycle..].iter().zip(settled).map(|(a, b)| a + b);
    rms(what_a_hollow_sound_cancels_to_nothing) / rms(settled.iter().copied())
}

fn bright_at_first(samples: &[f32]) -> f32 {
    let as_it_starts = brightness(&samples[SECOND / 200..SECOND / 30]);
    let once_settled = brightness(&samples[SECOND * 3 / 20..SECOND * 3 / 10]);
    as_it_starts / once_settled
}

fn breathiness(samples: &[f32], hz: f32) -> f32 {
    let cycle = (SAMPLE_RATE as f32 / hz).round() as usize;
    let early_before_much_vibrato = &samples[SECOND / 20..SECOND * 3 / 20];
    let not_the_note_repeating = early_before_much_vibrato[cycle..].iter().zip(early_before_much_vibrato).map(|(a, b)| a - b);
    rms(not_the_note_repeating) / rms(early_before_much_vibrato.iter().copied())
}

fn a3_held_on_a_second_track(sound: Sound) -> Vec<f32> {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)).unwrap());
    p.add_track_playing("Empty", sound);
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(A3, 0, TWO_BAR_LOOP_TICKS, VELOCITY)]));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    played_from_its_start(&p, A_SECOND_AND_A_HALF)
}

fn breath_against_the_note(sound: Sound) -> f32 {
    breath_between(&a3_held(sound), &a3_held_on_a_second_track(sound))
}

fn breath_between(once: &[f32], on_another_track: &[f32]) -> f32 {
    let held = SECOND / 2..SECOND;
    let (once, on_another_track) = (&once[held.clone()], &on_another_track[held]);
    let only_the_breath_differs = once.iter().zip(on_another_track).map(|(a, b)| (a - b) / TWO_UNRELATED_BREATHS_ADD_UP_TO);
    rms(only_the_breath_differs) / rms(once.iter().copied())
}

fn measures_each_floored_where_too_small_to_hear(sound: Sound) -> [NamedMeasure; 7] {
    let samples = &a3_held(sound);
    [
        ("brightness", brightness(&samples[SECOND / 10..SECOND / 4])),
        ("seconds to come in", comes_in(samples).max(SOONEST_HEARD)),
        ("left while held", left_while_held(samples).max(DIED_AWAY)),
        ("fullness", fullness(samples, A3_HZ).max(HOLLOW)),
        ("bright at first", bright_at_first(samples)),
        ("breathiness", breathiness(samples, A3_HZ).max(NO_BREATH)),
        ("breath against the note", breath_between(samples, &a3_held_on_a_second_track(sound)).max(QUIETEST_BREATH_HEARD)),
    ]
}

fn waver_of(samples: &[f32]) -> f32 {
    let (short_stretch, each_a_little_on) = (SECOND / 25, SECOND / 100);
    let readings: Vec<f32> = samples.windows(short_stretch).step_by(each_a_little_on).map(|w| fine_pitch_hz(w, A3_HZ)).collect();
    let mean = readings.iter().sum::<f32>() / readings.len() as f32;
    let vibrato_turn = |n: usize| std::f32::consts::TAU * VIBRATO_HZ * (n * each_a_little_on) as f32 / SAMPLE_RATE as f32;
    let (with_sin, with_cos) = readings.iter().enumerate().fold((0.0, 0.0), |(s, c), (n, hz)| {
        (s + (hz - mean) * vibrato_turn(n).sin(), c + (hz - mean) * vibrato_turn(n).cos())
    });
    2.0 * with_sin.hypot(with_cos) / readings.len() as f32 / A3_HZ
}

fn waver(sound: Sound) -> f32 {
    let once_the_vibrato_has_come_in = SECOND * 3 / 4;
    waver_of(&a3_held(sound)[once_the_vibrato_has_come_in..])
}

const SAXES_SMALLEST_TO_BIGGEST: [Sound; 3] = [Sound::AltoSax, Sound::TenorSax, Sound::BaritoneSax];
const WOODWINDS: [Sound; 4] = [Sound::Flute, Sound::AltoSax, Sound::TenorSax, Sound::BaritoneSax];

#[test]
fn in_tune_is_under_a_fifth_of_a_semitone() {
    assert!(1.0 + IN_TUNE < 2.0f32.powf(1.0 / 5.0 / 12.0));
}

#[test]
fn fourteen_cycles_of_c7_take_very_nearly_a_whole_number_of_samples() {
    let samples = 14.0 * SAMPLE_RATE as f32 / C7_HZ;

    assert!((samples - FOURTEEN_CYCLES_OF_C7 as f32).abs() < 0.1, "{samples}");
}

#[test]
fn a_square_wave_has_odd_harmonics_only_and_so_no_fullness() {
    let half_cycle = 100;
    let square: Vec<f32> = (0..SECOND).map(|n| if n % (2 * half_cycle) < half_cycle { 1.0 } else { -1.0 }).collect();
    let hz = SAMPLE_RATE as f32 / (2 * half_cycle) as f32;

    assert_eq!(fullness(&square, hz), 0.0);
}

#[test]
fn many_notes_are_more_than_half_the_voices_so_restarted_in_a_new_sound_they_need_more_than_there_are() {
    const { assert!(2 * MANY_NOTES > EVERY_VOICE) };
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

        assert!((QUIETEST_NOTE_HEARD_BESIDE_THE_OTHERS..LOUDEST_NOTE_LEAVING_ROOM_FOR_A_CHORD).contains(&loudest), "{sound:?} peaks at {loudest}");
    }
}

#[test]
fn every_two_instruments_are_clearly_different() {
    let measured: Vec<_> = pitched().into_iter().map(|sound| (sound, measures_each_floored_where_too_small_to_hear(sound))).collect();

    for (n, (one, of_one)) in measured.iter().enumerate() {
        for (other, of_other) in &measured[n + 1..] {
            let saxes_are_one_instrument_told_apart_by_size = SAXES_SMALLEST_TO_BIGGEST.contains(one) && SAXES_SMALLEST_TO_BIGGEST.contains(other);
            if saxes_are_one_instrument_told_apart_by_size {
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
        p.set_loop(0, TWO_BAR_LOOP_TICKS);
        let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(A3, 0, BEAT, VELOCITY)]));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);

        let heard = played_from_its_start(&p, SECOND * 2);

        let opening = peak(&heard[..SECOND / 2_000]);
        assert!(opening < 0.25 * peak(&heard), "{sound:?} opens with a click at {opening} of a peak of {}", peak(&heard));
        assert!(peak(&heard[SECOND * 3 / 2..]) < INAUDIBLE, "{sound:?} has died away a second after its note");
    }
}

#[test]
fn the_electric_piano_is_brighter_struck_hard_not_only_louder() {
    let struck = |velocity: u8| played_from_its_start(&holding_struck(Sound::ElectricPiano, A3, velocity).0, SECOND / 4);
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
    assert!(pad > SLOW_TO_COME_IN_SECONDS, "the pad comes in over {pad} s");

    for sound in pitched().into_iter().filter(|sound| *sound != Sound::WarmPad) {
        let seconds = comes_in(&a3_held(sound));
        assert!(CLEARLY * seconds < pad, "{sound:?} comes in over {seconds} s, the pad over {pad} s");
    }
}

#[test]
fn the_saxes_are_darker_the_bigger_they_are() {
    let bright: Vec<f32> = SAXES_SMALLEST_TO_BIGGEST.iter().map(|sax| brightness(&a3_held(*sax)[SECOND / 2..])).collect();

    assert!(bright[0] > DARKER * bright[1], "alto {} against tenor {}", bright[0], bright[1]);
    assert!(bright[1] > DARKER * bright[2], "tenor {} against baritone {}", bright[1], bright[2]);
}

#[test]
fn the_flute_and_the_saxes_have_breath_in_them_and_the_synth_none() {
    for sound in WOODWINDS {
        let breath = breath_against_the_note(sound);
        assert!(breath > QUIETEST_BREATH_HEARD, "{sound:?}: {breath}");
    }
    assert_eq!(breath_against_the_note(Sound::Synth), 0.0);
}

#[test]
fn the_breath_of_the_flute_and_the_saxes_is_well_under_their_note() {
    for sound in WOODWINDS {
        let breath = breath_against_the_note(sound);
        assert!(breath < WELL_UNDER_THE_NOTE, "{sound:?}: {breath} of its note");
    }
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
    p.set_loop(0, TWO_BAR_LOOP_TICKS);
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(A3, 0, BEAT, VELOCITY)]));
    let track = p.add_track_playing("Organ", Sound::Organ);
    p.place_clip(track, clip, 0);
    let heard = played_from_its_start(&p, SECOND);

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
    let held = played_from_its_start(&holding(Sound::SubBass, A1).0, SECOND * 3 / 2);
    let heard = upward_zero_crossings(&held[..SECOND]);
    assert!(heard.abs_diff(A1_HZ) <= 1, "{heard} cycles in a second of a {A1_HZ} Hz note: one crossing a cycle, as a plain tone has");
    let (sub, bass) = (brightness(&held[SECOND / 20..SECOND / 4]), brightness(&played_from_its_start(&holding(Sound::Bass, A1).0, SECOND / 4)[SECOND / 20..]));
    assert!(CLEARLY * sub < bass, "plainer than the bass on the same low note: {sub} against {bass}");
    let left = left_while_held(&held);
    assert!((DIED_AWAY..FADING).contains(&left), "dying away while held ({left} left after a second)");

    let over_in_30_ms = BEAT / 16;
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BAR_LOOP_TICKS);
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(A1, 0, over_in_30_ms, VELOCITY)]));
    let track = p.add_track_playing("Sub", Sound::SubBass);
    p.place_clip(track, clip, 0);
    let short = played_from_its_start(&p, SECOND);
    let a_fifth_of_a_second_on = SECOND / 5;
    assert!(peak(&short[a_fifth_of_a_second_on..]) > 10.0 * INAUDIBLE, "it booms on after a short note");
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
    let heard = played_from_its_start(&holding(Sound::Bell, C7).0, SECOND / 5);
    let early = &heard[SECOND / 20..SECOND * 3 / 20];
    let strays = rms(early[FOURTEEN_CYCLES_OF_C7..].iter().zip(early).map(|(a, b)| a - b)) / rms(early.iter().copied());

    assert!(strays < NO_BREATH, "{strays} of it is not C7 or its harmonics, which repeat 321 samples on");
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
    let two_synth_notes = || {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.set_loop(0, TWO_BAR_LOOP_TICKS);
        let notes = vec![Note::new(A3, TWO_BEATS, BEAT, VELOCITY), Note::new(A4, THREE_BEATS + JUST_AFTER_WHILE_THE_SYNTH_DIES_AWAY, BEAT, VELOCITY)];
        let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, notes));
        let track = p.add_track_playing("Synth", Sound::Synth);
        p.place_clip(track, clip, 0);
        p
    };
    let mut beside_plucks = two_synth_notes();
    let held_on_every_voice_all_faded_by_the_second_beat = (0..EVERY_VOICE).map(|n| Note::new(A1 + n, 0, TWO_BAR_LOOP_TICKS, VELOCITY)).collect();
    let clip = beside_plucks.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, held_on_every_voice_all_faded_by_the_second_beat));
    let plucks = beside_plucks.add_track_playing("Pluck", Sound::Pluck);
    beside_plucks.place_clip(plucks, clip, 0);

    let from_the_second_beat = |p: &Project| played_from_its_start(p, 4 * BEAT_FRAMES)[2 * BEAT_FRAMES..].to_vec();
    let (alone, beside) = (from_the_second_beat(&two_synth_notes()), from_the_second_beat(&beside_plucks));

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

    let second = played_from_its_start(&p, SECOND);

    assert!(peak(&second) > 0.1, "the bass is heard ({})", peak(&second));
    let heard = upward_zero_crossings(&second);
    assert!(heard.abs_diff(A1_HZ) <= 1, "{heard} cycles in a second of a {A1_HZ} Hz note");
}

#[test]
fn the_bass_is_not_the_synth_playing_low() {
    let (bass, _) = holding(Sound::Bass, A1);
    let (synth, _) = holding(Sound::Synth, A1);

    let settled = |p: &Project| played_from_its_start(p, SECOND)[SECOND / 2..].to_vec();
    let (bass, synth) = (settled(&bass), settled(&synth));

    assert!(
        brightness(&bass) < 0.5 * brightness(&synth),
        "once each has settled the bass is the rounder: bass {} against synth {}",
        brightness(&bass),
        brightness(&synth)
    );
}

#[test]
fn the_bass_opens_bright_and_settles_rounder() {
    let (p, _) = holding(Sound::Bass, A1);

    let second = played_from_its_start(&p, SECOND);
    let (opening, settled) = (&second[SECOND / 100..SECOND / 20], &second[SECOND / 2..]);

    assert!(brightness(opening) > 1.5 * brightness(settled), "{} then {}", brightness(opening), brightness(settled));
}

#[test]
fn the_bass_is_as_strong_on_its_lowest_note_and_leaves_room_for_the_rest() {
    let (low, _) = holding(Sound::Bass, E1_THE_BASS_GUITARS_LOWEST);
    let (higher, _) = holding(Sound::Bass, A1);

    let (low, higher) = (peak(&played_from_its_start(&low, SECOND)), peak(&played_from_its_start(&higher, SECOND)));

    assert!(low > 0.8 * higher, "E1 at {low} against A1 at {higher}");
    assert!(low < ROOM_LEFT_FOR_THE_REST && higher < ROOM_LEFT_FOR_THE_REST, "{low}, {higher}");
}

#[test]
fn a_bass_note_starts_and_ends_without_a_click() {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BAR_LOOP_TICKS);
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(A1, 0, BEAT, VELOCITY)]));
    let track = p.add_track_playing("Bass", Sound::Bass);
    p.place_clip(track, clip, 0);

    let second = played_from_its_start(&p, SECOND);

    assert!(max_step(&second) < CLICK, "largest step {}", max_step(&second));
    assert!(peak(&second[SECOND * 3 / 4..]) < INAUDIBLE, "the note has died away after its end");
}

#[test]
fn changing_a_tracks_sound_is_heard_while_its_note_is_held() {
    let (mut p, track) = holding(Sound::Synth, A4);
    let (as_bass, _) = holding(Sound::Bass, A4);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let before = render_left(&mut processor, SECOND / 2);

    p.apply(Command::SetTrackSound { track, sound: Sound::Bass }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    let change = render_left(&mut processor, SECOND / 2);
    let after = render_left(&mut processor, SECOND / 4);

    let as_bass = played_from_its_start(&as_bass, SECOND * 5 / 4);
    let ratio = brightness(&after) / brightness(&as_bass[SECOND..]);
    assert!((0.8..1.25).contains(&ratio), "after the change it is as round as a bass ({ratio})");
    let (steepest, both_saws_edges_meeting) = (max_step(&change), max_step(&before) + max_step(&as_bass));
    assert!(
        steepest < both_saws_edges_meeting,
        "the synth dies away under the bass and the change did not click ({steepest} against {both_saws_edges_meeting})"
    );
}

#[test]
fn a_synth_and_a_bass_holding_the_same_note_are_both_heard() {
    let (mut p, _) = holding(Sound::Synth, A1);
    let alone = peak(&played_from_its_start(&p, SECOND)[SECOND / 2..]);
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(A1, 0, TWO_BAR_LOOP_TICKS, VELOCITY)]));
    let bass = p.add_track_playing("Bass", Sound::Bass);
    p.place_clip(bass, clip, 0);

    let both = peak(&played_from_its_start(&p, SECOND)[SECOND / 2..]);

    assert!(both > 1.5 * alone, "{both} with the bass against {alone} without");
}

#[test]
fn every_note_of_a_big_chord_is_still_heard_after_its_sound_changes() {
    let chord = |sound: Sound| {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.set_loop(0, p.tick_at(Position::new(3, 1, 0)).unwrap());
        let whole_tones_up_from_a1_so_none_is_the_same = |n: u8| A1 + 2 * n;
        let notes = (0..MANY_NOTES).map(|n| Note::new(whole_tones_up_from_a1_so_none_is_the_same(n), 0, TWO_BAR_LOOP_TICKS, VELOCITY)).collect();
        let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, notes));
        let track = p.add_track_playing("Track", sound);
        p.place_clip(track, clip, 0);
        (p, track)
    };
    let (mut p, track) = chord(Sound::Synth);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_left(&mut processor, SECOND / 2);

    p.apply(Command::SetTrackSound { track, sound: Sound::Organ }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    render_left(&mut processor, SECOND / 2);
    let after = render_left(&mut processor, SECOND / 2);

    let always_organ = played_from_its_start(&chord(Sound::Organ).0, SECOND * 3 / 2)[SECOND..].to_vec();
    let ratio = rms(after.iter().copied()) / rms(always_organ.iter().copied());
    assert!((0.95..1.05).contains(&ratio), "as strong as the same chord always on an organ ({ratio})");
}

#[test]
fn a_held_note_whose_track_becomes_the_drum_kit_dies_away_and_is_not_struck_as_a_hit() {
    let kick = saw_core::Pad::Kick.pitch();
    let (synth, synth_track) = holding(Sound::Synth, kick);
    let (drums, drum_track) = holding(Sound::DrumKit, kick);
    assert_eq!(synth_track, drum_track);
    let (mut handle, mut processor) = engine_with(&synth);
    handle.play();
    render_left(&mut processor, SECOND / 2);

    handle.load(Sequence::from_project(&drums, SAMPLE_RATE));
    let dying_away = render_left(&mut processor, SECOND / 5);
    let after = render_left(&mut processor, SECOND / 2);

    assert!(peak(&dying_away[..SECOND / 1000]) > INAUDIBLE);
    assert_eq!(peak(&after), 0.0);
}

fn playing(sound: Sound, notes: Vec<Note>) -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BAR_LOOP_TICKS);
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, notes));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    p
}

fn furthest_apart(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

fn how_alike_one_cycle_on(samples: &[f32], hz: f32) -> f32 {
    let cycle = (SAMPLE_RATE as f32 / hz).round() as usize;
    how_alike_one_delay_on(samples, cycle) / how_alike_one_delay_on(samples, 0)
}

fn frame_of(tick: u64) -> usize {
    tick as usize * BEAT_FRAMES / BEAT as usize
}

fn assert_a_chord_is_heard_as_its_lowest_note_alone(sound: Sound) {
    let chord = vec![Note::new(E2, 0, BEAT, VELOCITY), Note::new(A1, 0, BEAT, VELOCITY), Note::new(C_SHARP_2, 0, BEAT, VELOCITY)];

    let heard = played_from_its_start(&playing(sound, chord), SECOND);

    let lowest_alone = played_from_its_start(&playing(sound, vec![Note::new(A1, 0, BEAT, VELOCITY)]), SECOND);
    assert!(peak(&heard) > 0.1, "the chord is heard ({})", peak(&heard));
    let apart = furthest_apart(&heard, &lowest_alone);
    assert!(apart < THE_SAME, "the chord is A1 alone ({apart} apart)");
}

#[test]
fn a_chord_on_a_bass_track_is_heard_as_its_lowest_note_alone() {
    assert_a_chord_is_heard_as_its_lowest_note_alone(Sound::Bass);
}

#[test]
fn a_chord_on_a_sub_bass_track_is_heard_as_its_lowest_note_alone() {
    assert_a_chord_is_heard_as_its_lowest_note_alone(Sound::SubBass);
}

#[test]
fn a_bass_note_that_starts_while_another_sounds_takes_over_and_the_track_is_silent_once_it_ends() {
    let (first_written_to, second_ends) = (THREE_BEATS, TWO_BEATS);
    let notes = vec![Note::new(A1, 0, first_written_to, VELOCITY), Note::new(D2, BEAT, second_ends - BEAT, VELOCITY)];

    let heard = played_from_its_start(&playing(Sound::Bass, notes), frame_of(first_written_to) + SECOND / 2);

    let once_taken_over = &heard[frame_of(BEAT) + SECOND / 20..frame_of(second_ends)];
    let pitch = pitch_hz(once_taken_over, D2_HZ);
    assert!((pitch - D2_HZ).abs() < D2_HZ * IN_TUNE, "the second note is heard at its own pitch ({pitch} Hz)");
    let alike = how_alike_one_cycle_on(once_taken_over, D2_HZ);
    assert!(alike > REPEATS_AS_ONE_NOTE, "only the second note is heard: it repeats every cycle of D2 ({alike})");
    let before_it_was_written_to_end = &heard[frame_of(second_ends) + FADED_AFTER_ITS_RELEASE..frame_of(first_written_to)];
    assert!(peak(before_it_was_written_to_end) < INAUDIBLE, "the first note does not come back ({})", peak(before_it_was_written_to_end));
}

#[test]
fn two_notes_held_together_on_the_synth_are_both_heard_which_the_takeover_test_tells_apart() {
    let notes = vec![Note::new(A1, 0, THREE_BEATS, VELOCITY), Note::new(D2, BEAT, BEAT, VELOCITY)];

    let heard = played_from_its_start(&playing(Sound::Synth, notes), frame_of(TWO_BEATS));

    let both = &heard[frame_of(BEAT) + SECOND / 20..frame_of(TWO_BEATS)];
    let alike = how_alike_one_cycle_on(both, D2_HZ);
    assert!(alike < REPEATS_AS_ONE_NOTE, "two notes do not repeat every cycle of one ({alike})");
}

#[test]
fn two_bass_tracks_each_holding_a_note_are_both_heard() {
    let (mut p, _) = holding(Sound::Bass, A1);
    let alone = peak(&played_from_its_start(&p, SECOND)[SECOND / 2..]);
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(A1, 0, TWO_BAR_LOOP_TICKS, VELOCITY)]));
    let second_bass = p.add_track_playing("Second bass", Sound::Bass);
    p.place_clip(second_bass, clip, 0);

    let both = peak(&played_from_its_start(&p, SECOND)[SECOND / 2..]);

    assert!(both > 1.5 * alone, "{both} with the second bass against {alone} without");
}

#[test]
fn a_bass_note_beside_a_chord_on_every_synth_voice_is_heard_and_so_is_every_note_of_the_chord() {
    let with = |chord: bool, bass: bool| {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.set_loop(0, TWO_BAR_LOOP_TICKS);
        let on_every_voice = (0..EVERY_VOICE).map(|n| Note::new(A3 + n, 0, TWO_BAR_LOOP_TICKS, SOFT));
        let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, if chord { on_every_voice.collect() } else { Vec::new() }));
        let synth = p.add_track_playing("Synth", Sound::Synth);
        p.place_clip(synth, clip, 0);
        let line = if bass { vec![Note::new(A1, 0, TWO_BAR_LOOP_TICKS, VELOCITY)] } else { Vec::new() };
        let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, line));
        let bass_track = p.add_track_playing("Bass", Sound::Bass);
        p.place_clip(bass_track, clip, 0);
        played_from_its_start(&p, SECOND)
    };
    let (together, chord_alone, bass_alone) = (with(true, true), with(true, false), with(false, true));

    let each_alone: Vec<f32> = chord_alone.iter().zip(&bass_alone).map(|(c, b)| c + b).collect();
    assert!(peak(&bass_alone) > 0.1, "the bass alone is heard ({})", peak(&bass_alone));
    assert!(peak(&each_alone) < FULL_SCALE, "the two alone sum within full scale ({})", peak(&each_alone));
    let apart = furthest_apart(&together, &each_alone);
    assert!(apart < THE_SAME, "together they are the chord and the bass each as it is alone ({apart} apart)");
}

#[test]
fn a_bass_note_gliding_in_or_struck_after_another_does_not_click() {
    let alone = |pitch: u8, start: u64, length: u64, velocity: u8, frames: usize| {
        max_step(&played_from_its_start(&playing(Sound::Bass, vec![Note::new(pitch, start, length, velocity)]), frames))
    };
    let cases = [
        ("gliding", BEAT, TWO_BEATS, VELOCITY, VELOCITY),
        ("touching", BEAT, BEAT, VELOCITY, VELOCITY),
        ("in the release tail", BEAT + A_RELEASE_TAIL_IN, BEAT, VELOCITY, VELOCITY),
        ("gliding to a softer note", BEAT, TWO_BEATS, HARD, SOFT),
        ("gliding to a harder note", BEAT, TWO_BEATS, SOFT, HARD),
    ];
    for (how, second_starts, first_length, first_velocity, second_velocity) in cases {
        let frames = frame_of(THREE_BEATS) + SECOND / 2;
        let notes = vec![Note::new(A1, 0, first_length, first_velocity), Note::new(D2, second_starts, BEAT, second_velocity)];

        let steepest = max_step(&played_from_its_start(&playing(Sound::Bass, notes), frames));

        let alone = alone(A1, 0, first_length, first_velocity, frames).max(alone(D2, second_starts, BEAT, second_velocity, frames));
        assert!(steepest <= alone, "{how}: a step of {steepest} against {alone} of one note alone");
    }
}

#[test]
fn a_chord_on_every_other_pitched_sound_sounds_every_note() {
    let chord = [A3, C_SHARP_4, E4];
    for sound in pitched().into_iter().filter(|sound| !sound.plays_one_note_at_a_time()) {
        let heard = played_from_its_start(&playing(sound, chord.map(|pitch| Note::new(pitch, 0, BEAT, VELOCITY)).to_vec()), SECOND);

        let each_alone = chord.map(|pitch| played_from_its_start(&playing(sound, vec![Note::new(pitch, 0, BEAT, VELOCITY)]), SECOND));
        let summed: Vec<f32> = (0..SECOND).map(|n| each_alone.iter().map(|alone| alone[n]).sum()).collect();
        let apart = furthest_apart(&heard, &summed);
        assert!(apart < THE_SAME, "{sound:?}: the chord is its three notes each as it is alone ({apart} apart)");
    }
}

const FIRST_BEAT_AFTER_IT_DIES_AWAY: std::ops::Range<usize> = SECOND / 10..BEAT_FRAMES;
const EMPTY_TRACKS_FILLING_EVERY_LEVEL_SLOT: usize = 64;

#[test]
fn a_bass_played_again_after_a_stop_starts_afresh() {
    let (p, _) = holding(Sound::Bass, A1);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let first = render_left(&mut processor, SECOND / 2);
    handle.stop();
    render_left(&mut processor, SECOND / 10);

    handle.play();
    let again = render_left(&mut processor, SECOND / 2);

    let apart = furthest_apart(&first, &again);
    assert!(apart < THE_SAME, "the second play is the first again ({apart} apart)");
}

#[test]
fn a_bass_note_is_let_go_when_the_playhead_is_moved_back_to_where_nothing_plays() {
    let p = playing(Sound::Bass, vec![Note::new(A1, TWO_BEATS, BEAT, VELOCITY)]);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_left(&mut processor, frame_of(TWO_BEATS) + SECOND / 10);

    handle.seek(0);
    let after = render_left(&mut processor, BEAT_FRAMES);

    assert!(peak(&after[FIRST_BEAT_AFTER_IT_DIES_AWAY]) < INAUDIBLE, "{}", peak(&after[FIRST_BEAT_AFTER_IT_DIES_AWAY]));
}

#[test]
fn a_bass_note_held_past_the_loops_end_is_let_go_where_the_loop_starts_again() {
    let mut p = playing(Sound::Bass, vec![Note::new(A1, THREE_BEATS, TWO_BEATS, VELOCITY)]);
    p.set_loop(0, 4 * BEAT);

    let heard = played_from_its_start(&p, frame_of(4 * BEAT) + BEAT_FRAMES);

    let after_the_wrap = &heard[frame_of(4 * BEAT)..];
    assert!(peak(&heard[frame_of(THREE_BEATS)..frame_of(4 * BEAT)]) > 0.1, "the note is heard before the wrap");
    assert!(peak(&after_the_wrap[FIRST_BEAT_AFTER_IT_DIES_AWAY]) < INAUDIBLE, "{}", peak(&after_the_wrap[FIRST_BEAT_AFTER_IT_DIES_AWAY]));
}

#[test]
fn a_bass_note_deleted_while_it_sounds_dies_away() {
    let (p, _) = holding(Sound::Bass, A1);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_left(&mut processor, SECOND / 2);

    handle.load(Sequence::from_project(&playing(Sound::Bass, Vec::new()), SAMPLE_RATE));
    let after = render_left(&mut processor, BEAT_FRAMES);

    assert!(peak(&after[..SECOND / 1000]) > INAUDIBLE, "it dies away rather than stopping dead");
    assert!(peak(&after[FIRST_BEAT_AFTER_IT_DIES_AWAY]) < INAUDIBLE, "{}", peak(&after[FIRST_BEAT_AFTER_IT_DIES_AWAY]));
}

#[test]
fn two_bass_tracks_past_the_last_level_slot_sharing_it_are_both_heard() {
    let past_every_slot = |basses: usize| {
        let mut p = Project::new(120.0, TimeSignature::new(4, 4));
        p.set_loop(0, TWO_BAR_LOOP_TICKS);
        for _ in 0..EMPTY_TRACKS_FILLING_EVERY_LEVEL_SLOT {
            p.add_track_playing("Empty", Sound::Synth);
        }
        for _ in 0..basses {
            let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(A1, 0, TWO_BAR_LOOP_TICKS, VELOCITY)]));
            let bass = p.add_track_playing("Bass", Sound::Bass);
            p.place_clip(bass, clip, 0);
        }
        peak(&played_from_its_start(&p, SECOND)[SECOND / 2..])
    };

    let (alone, both) = (past_every_slot(1), past_every_slot(2));

    assert!(alone > 0.1, "one is heard ({alone})");
    assert!(both > 1.5 * alone, "{both} with the second bass against {alone} without");
}

#[test]
fn a_softer_bass_note_taking_over_is_not_a_sudden_drop() {
    let notes = vec![Note::new(A1, 0, TWO_BEATS, HARD), Note::new(A1, BEAT, BEAT, SOFT)];

    let heard = played_from_its_start(&playing(Sound::Bass, notes), frame_of(TWO_BEATS));

    let cycle = SAMPLE_RATE as usize / A1_HZ;
    let taken_over = frame_of(BEAT);
    let (before, after) = (rms(heard[taken_over - cycle..taken_over].iter().copied()), rms(heard[taken_over..taken_over + cycle].iter().copied()));
    assert!(after > 0.8 * before, "a cycle after the takeover is {after} against {before} a cycle before");
}

#[test]
fn a_held_chord_whose_track_changes_from_the_synth_to_bass_leaves_its_lowest_note_and_changed_back_brings_every_note_in() {
    let chord_on = |sound: Sound| {
        let notes = [E2, A1, C_SHARP_2].map(|pitch| Note::new(pitch, 0, TWO_BAR_LOOP_TICKS, VELOCITY)).to_vec();
        holding_these(sound, notes)
    };
    let (mut p, track) = chord_on(Sound::Synth);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_left(&mut processor, SECOND / 2);

    p.apply(Command::SetTrackSound { track, sound: Sound::Bass }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    render_left(&mut processor, FADED_AFTER_ITS_RELEASE);
    let on_the_bass = render_left(&mut processor, SECOND / 2);
    p.apply(Command::SetTrackSound { track, sound: Sound::Synth }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    render_left(&mut processor, SECOND / 2);
    let back_on_the_synth = render_left(&mut processor, SECOND / 2);

    assert!(peak(&on_the_bass) > 0.1, "the bass is heard ({})", peak(&on_the_bass));
    let alike = how_alike_one_cycle_on(&on_the_bass, A1_HZ as f32);
    assert!(alike > REPEATS_AS_ONE_NOTE, "only the lowest note, A1, is heard: it repeats every cycle of A1 ({alike})");
    let always_synth = played_from_its_start(&chord_on(Sound::Synth).0, SECOND * 3 / 2)[SECOND..].to_vec();
    let ratio = rms(back_on_the_synth.iter().copied()) / rms(always_synth.iter().copied());
    assert!((0.95..1.05).contains(&ratio), "every note is back: as strong as the chord always on the synth ({ratio})");
    let alike = how_alike_one_cycle_on(&back_on_the_synth, A1_HZ as f32);
    assert!(alike < REPEATS_AS_ONE_NOTE, "more than A1 is heard ({alike})");
}

#[test]
fn a_bass_track_changed_to_the_synth_brings_in_a_longer_note_the_bass_had_taken_over() {
    let a1_taken_over_by_d2 = || vec![Note::new(A1, 0, TWO_BAR_LOOP_TICKS, VELOCITY), Note::new(D2, BEAT, TWO_BAR_LOOP_TICKS - BEAT, VELOCITY)];
    let (mut p, track) = holding_these(Sound::Bass, a1_taken_over_by_d2());
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_left(&mut processor, frame_of(BEAT) + SECOND / 2);

    p.apply(Command::SetTrackSound { track, sound: Sound::Synth }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    render_left(&mut processor, SECOND / 2);
    let on_the_synth = render_left(&mut processor, SECOND / 2);

    let at_the_same_time = frame_of(BEAT) + SECOND;
    let always_synth = &played_from_its_start(&holding_these(Sound::Synth, a1_taken_over_by_d2()).0, at_the_same_time + SECOND / 2)[at_the_same_time..];
    let ratio = rms(on_the_synth.iter().copied()) / rms(always_synth.iter().copied());
    assert!((0.95..1.05).contains(&ratio), "A1 and D2 are both heard: as strong as the two always on the synth ({ratio})");
    let alike = how_alike_one_cycle_on(&on_the_synth, D2_HZ);
    assert!(alike < REPEATS_AS_ONE_NOTE, "more than D2 is heard ({alike})");
}

fn holding_these(sound: Sound, notes: Vec<Note>) -> (Project, TrackId) {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, TWO_BAR_LOOP_TICKS);
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, notes));
    let track = p.add_track_playing("Track", sound);
    p.place_clip(track, clip, 0);
    (p, track)
}

const MS: usize = SECOND / 1000;
const GLIDE_FRAMES: usize = GlideTime::AT_REST.ms() as usize * MS;
const A2: u8 = 45;
const A2_HZ: f32 = 110.0;
const E3: u8 = 52;
const E3_HZ: f32 = 164.81;
const A_SEMITONE: f32 = 1.059_463;
const SEMITONES_AN_OCTAVE: f32 = 12.0;
const HALF_WAY: f32 = 0.5;
const ABOUT: f32 = 0.04;
const NO_JUMP: f32 = 1.25;
const CLEARLY_LOUDER: f32 = 1.2;
const CLEARLY_SOFTER: f32 = 0.85;
const UNTIL_WELL_AFTER_THE_GLIDE: usize = GLIDE_FRAMES + SECOND / 10;

fn from_beat_2_of(sound: Sound, notes: Vec<Note>) -> Vec<f32> {
    played_from_its_start(&playing(sound, notes), frame_of(THREE_BEATS))[frame_of(BEAT)..].to_vec()
}

fn a2_and_on_beat_2_overlapping_it(pitch: u8) -> Vec<Note> {
    vec![Note::new(A2, 0, TWO_BEATS, VELOCITY), Note::new(pitch, BEAT, BEAT, VELOCITY)]
}

fn a2_overlapped_on_beat_2_by(sound: Sound, pitch: u8) -> Vec<f32> {
    from_beat_2_of(sound, a2_and_on_beat_2_overlapping_it(pitch))
}

fn a2_cycle() -> usize {
    (SAMPLE_RATE as f32 / A2_HZ).round() as usize
}

fn a2_cycle_loudness(samples: &[f32], from: usize) -> f32 {
    rms(samples[from..from + a2_cycle()].iter().copied())
}

fn semitones_up_from_a2(hz: f32) -> f32 {
    SEMITONES_AN_OCTAVE * (hz / A2_HZ).log2()
}

fn in_tune(hz: f32, wanted: f32) -> bool {
    (hz - wanted).abs() < wanted * IN_TUNE
}

fn assert_glides_up_an_octave_through_the_pitches_between(sound: Sound) {
    let heard = a2_overlapped_on_beat_2_by(sound, A3);

    let part_way = pitch_hz(&heard[GLIDE_FRAMES / 4..GLIDE_FRAMES * 3 / 4], (A2_HZ * A3_HZ).sqrt());
    assert!(A2_HZ * A_SEMITONE < part_way && part_way < A3_HZ / A_SEMITONE, "part-way it is between A2 and A3 ({part_way} Hz)");
    let after_the_glide = pitch_hz(&heard[GLIDE_FRAMES..UNTIL_WELL_AFTER_THE_GLIDE], A3_HZ);
    assert!(in_tune(after_the_glide, A3_HZ), "after the glide time it is A3 ({after_the_glide} Hz)");
}

#[test]
fn a_bass_note_overlapping_one_an_octave_below_glides_up_to_it_through_the_pitches_between() {
    assert_glides_up_an_octave_through_the_pitches_between(Sound::Bass);
}

#[test]
fn a_sub_bass_note_overlapping_one_an_octave_below_glides_up_to_it_through_the_pitches_between() {
    assert_glides_up_an_octave_through_the_pitches_between(Sound::SubBass);
}

#[test]
fn a_bass_glide_of_a_fifth_takes_as_long_as_one_of_an_octave() {
    for (how, pitch, hz) in [("a fifth", E3, E3_HZ), ("an octave", A3, A3_HZ)] {
        let heard = a2_overlapped_on_beat_2_by(Sound::Bass, pitch);

        let interval = semitones_up_from_a2(hz);
        let part_way = pitch_hz(&heard[GLIDE_FRAMES / 4..GLIDE_FRAMES * 3 / 4], A2_HZ * 2f32.powf(HALF_WAY * interval / SEMITONES_AN_OCTAVE));
        let share = semitones_up_from_a2(part_way) / interval;
        assert!((share - HALF_WAY).abs() < ABOUT, "{how}: half-way through the glide time it is half-way there in semitones ({share} of the way)");
        let late_in_the_glide = pitch_hz(&heard[GLIDE_FRAMES / 2..GLIDE_FRAMES], hz);
        assert!(!in_tune(late_in_the_glide, hz), "{how}: late in the glide time it is not yet there ({late_in_the_glide} Hz)");
        let after_the_glide = pitch_hz(&heard[GLIDE_FRAMES..UNTIL_WELL_AFTER_THE_GLIDE], hz);
        assert!(in_tune(after_the_glide, hz), "{how}: after the glide time it is there ({after_the_glide} Hz)");
    }
}

#[test]
fn a_bass_note_that_only_touches_the_one_before_or_comes_after_a_gap_is_at_its_pitch_at_once() {
    for (how, starts) in [("touching", BEAT), ("after a gap", BEAT + BEAT / 4)] {
        let notes = vec![Note::new(A2, 0, BEAT, VELOCITY), Note::new(A3, starts, BEAT, VELOCITY)];

        let heard = played_from_its_start(&playing(Sound::Bass, notes), frame_of(THREE_BEATS));

        let at_once = pitch_hz(&heard[frame_of(starts)..frame_of(starts) + GLIDE_FRAMES / 2], A3_HZ);
        assert!(in_tune(at_once, A3_HZ), "{how}: in the first half of a glide time it is already A3 ({at_once} Hz)");
    }
    let overlapping = a2_overlapped_on_beat_2_by(Sound::Bass, A3);
    let gliding = pitch_hz(&overlapping[..GLIDE_FRAMES / 2], A3_HZ);
    assert!(!in_tune(gliding, A3_HZ), "the measure tells a glide apart: overlapping, it is not yet A3 ({gliding} Hz)");
}

fn a2_overlapped_by_itself_on_beat_2() -> Project {
    playing(Sound::Bass, vec![Note::new(A2, 0, TWO_BEATS, VELOCITY), Note::new(A2, BEAT, TWO_BEATS, VELOCITY)])
}

fn one_long_a2() -> Project {
    playing(Sound::Bass, vec![Note::new(A2, 0, THREE_BEATS, VELOCITY)])
}

fn heard_through_three_beats_and_their_ring(project: &Project) -> Vec<f32> {
    played_from_its_start(project, frame_of(THREE_BEATS) + SECOND / 2)
}

#[test]
fn a_bass_note_gliding_in_on_the_same_pitch_is_heard_as_one_long_note_neither_struck_nor_plucked_again() {
    let heard = heard_through_three_beats_and_their_ring(&a2_overlapped_by_itself_on_beat_2());

    let one_long_note = heard_through_three_beats_and_their_ring(&one_long_a2());
    assert!(peak(&heard[frame_of(BEAT)..]) > 0.1, "the note is heard after the overlap ({})", peak(&heard[frame_of(BEAT)..]));
    let apart = furthest_apart(&heard, &one_long_note);
    assert!(apart < THE_SAME, "no dip, no second strike and no second pluck: it is one long note ({apart} apart)");
}

#[test]
fn a_harder_bass_note_gliding_in_on_the_same_pitch_eases_to_its_loudness_over_the_glide_time_without_a_click() {
    let long = |velocity: u8| played_from_its_start(&playing(Sound::Bass, vec![Note::new(A2, 0, THREE_BEATS, velocity)]), frame_of(THREE_BEATS));
    let (soft, hard) = (long(SOFT), long(HARD));
    let notes = vec![Note::new(A2, 0, TWO_BEATS, SOFT), Note::new(A2, BEAT, TWO_BEATS, HARD)];

    let heard = played_from_its_start(&playing(Sound::Bass, notes), frame_of(THREE_BEATS));

    let starts = frame_of(BEAT);
    let (before, just_after) = (a2_cycle_loudness(&heard, starts - a2_cycle()), a2_cycle_loudness(&heard, starts));
    assert!(just_after < NO_JUMP * before, "the cycle after it starts is {just_after} against {before} the cycle before: no jump");
    let half_way = starts + GLIDE_FRAMES / 2;
    let [eased, soft_there, hard_there] = [&heard, &soft, &hard].map(|samples| a2_cycle_loudness(samples, half_way));
    assert!(CLEARLY_LOUDER * soft_there < eased && eased < CLEARLY_SOFTER * hard_there, "half-way it is {eased}, between {soft_there} soft and {hard_there} hard");
    let after_the_glide = starts + GLIDE_FRAMES;
    let apart = furthest_apart(&heard[after_the_glide..], &hard[after_the_glide..]);
    assert!(apart < THE_SAME, "after the glide time it is the hard note held all along ({apart} apart)");
    let steepest = max_step(&heard);
    assert!(steepest <= max_step(&hard), "a step of {steepest} against {} of the hard note alone", max_step(&hard));
}

const BASS_SAVED: &str = "\"sound\": \"bass\",";

fn gliding_for(project: &Project, ms: u32) -> Project {
    let text = project.to_file_text();
    assert_eq!(text.matches(BASS_SAVED).count(), 1, "one Bass track: {text}");
    let reopened = Project::from_file_text(&text.replacen(BASS_SAVED, &format!("{BASS_SAVED} \"glide_ms\": {ms},"), 1)).unwrap();
    assert!(reopened.tracks().iter().any(|t| t.sound() == Some(Sound::Bass) && t.glide_time.ms() == ms), "{text}");
    reopened
}

fn from_beat_2_gliding_for(ms: u32, notes: Vec<Note>) -> Vec<f32> {
    played_from_its_start(&gliding_for(&playing(Sound::Bass, notes), ms), frame_of(THREE_BEATS))[frame_of(BEAT)..].to_vec()
}

const A_SECOND_PLUCK: f32 = 1.1;
const CYCLES_OF_A2_IN_100_MS: usize = 12;

fn loudest_cycle_of_a2_in_100_ms_against_the_one_before(heard: &[f32], starts: usize) -> f32 {
    let before = a2_cycle_loudness(heard, starts - a2_cycle());
    (0..CYCLES_OF_A2_IN_100_MS).map(|n| a2_cycle_loudness(heard, starts + n * a2_cycle()) / before).fold(0.0, f32::max)
}

#[test]
fn a_bass_track_with_a_glide_of_0_ms_is_at_an_overlapping_notes_pitch_at_once_without_a_second_pluck() {
    let heard = played_from_its_start(&gliding_for(&playing(Sound::Bass, a2_and_on_beat_2_overlapping_it(A3)), 0), frame_of(THREE_BEATS));

    let starts = frame_of(BEAT);
    let at_once = pitch_hz(&heard[starts..starts + GLIDE_FRAMES / 2], A3_HZ);
    assert!(in_tune(at_once, A3_HZ), "in the first half of a glide at rest it is already A3 ({at_once} Hz)");
    let glided = loudest_cycle_of_a2_in_100_ms_against_the_one_before(&heard, starts);
    assert!(glided < A_SECOND_PLUCK, "the envelope carries on: no cycle is louder than {A_SECOND_PLUCK} of the one before ({glided})");
    let touching = vec![Note::new(A2, 0, BEAT, VELOCITY), Note::new(A3, BEAT, BEAT, VELOCITY)];
    let struck = loudest_cycle_of_a2_in_100_ms_against_the_one_before(&played_from_its_start(&playing(Sound::Bass, touching), frame_of(THREE_BEATS)), starts);
    assert!(struck > A_SECOND_PLUCK, "the measure tells a strike apart: struck, a cycle is {struck} of the one before");
}

#[test]
fn a_bass_note_overlapping_another_on_a_track_with_a_glide_of_0_ms_is_neither_struck_nor_plucked_again() {
    let heard = heard_through_three_beats_and_their_ring(&gliding_for(&a2_overlapped_by_itself_on_beat_2(), 0));

    let one_long_note = heard_through_three_beats_and_their_ring(&one_long_a2());
    let apart = furthest_apart(&heard, &one_long_note);
    assert!(apart < THE_SAME, "the envelope and the pluck carry on: it is one long note ({apart} apart)");
}

const A_LONG_GLIDE_MS: usize = 200;
const HALF_WAY_THROUGH_IT: usize = A_LONG_GLIDE_MS / 2 * MS;
const AFTER_IT: usize = A_LONG_GLIDE_MS * MS;
const A_MEASURE_EITHER_SIDE: usize = GLIDE_FRAMES / 4;

#[test]
fn a_bass_track_with_a_glide_of_200_ms_is_still_between_the_two_notes_100_ms_in_and_there_after_200_ms() {
    let heard = from_beat_2_gliding_for(A_LONG_GLIDE_MS as u32, a2_and_on_beat_2_overlapping_it(A3));

    let around_100_ms = pitch_hz(&heard[HALF_WAY_THROUGH_IT - A_MEASURE_EITHER_SIDE..HALF_WAY_THROUGH_IT + A_MEASURE_EITHER_SIDE], (A2_HZ * A3_HZ).sqrt());
    assert!(A2_HZ * A_SEMITONE < around_100_ms && around_100_ms < A3_HZ / A_SEMITONE, "100 ms in it is between A2 and A3 ({around_100_ms} Hz)");
    let share = semitones_up_from_a2(around_100_ms) / SEMITONES_AN_OCTAVE;
    assert!((share - HALF_WAY).abs() < ABOUT, "100 ms in it is half-way there in semitones ({share} of the way)");
    let after_200_ms = pitch_hz(&heard[AFTER_IT..AFTER_IT + SECOND / 10], A3_HZ);
    assert!(in_tune(after_200_ms, A3_HZ), "after 200 ms it is A3 ({after_200_ms} Hz)");
}

const SOFTEST_HEARD: u8 = 20;
const FIVE_CYCLES_OF_A1: usize = SECOND * 5 / A1_HZ;
const A1_CYCLE: usize = SECOND / A1_HZ;
const CYCLES_OF_A1_IN_100_MS: usize = A1_HZ / 10;
const CLOSE_TO_ITS_OWN_LEVEL: f32 = 0.1;
const A_FADE: usize = SECOND / 50;
const LOUD_NOTE_ENDS: u64 = BEAT / 2;

fn a1_level_at(samples: &[f32], from: usize) -> f32 {
    rms(samples[from..from + FIVE_CYCLES_OF_A1].iter().copied())
}

struct SoftAfterLoud {
    heard: Vec<f32>,
    soft_alone: Vec<f32>,
    loud_alone: Vec<f32>,
    soft_starts: usize,
}

fn a_soft_a1_after_a_loud_one(glide_ms: u32, soft_starts: u64) -> SoftAfterLoud {
    let (loud, soft) = (Note::new(A1, 0, LOUD_NOTE_ENDS, HARD), Note::new(A1, soft_starts, 4 * BEAT, SOFTEST_HEARD));
    let frames = frame_of(soft_starts) + SECOND;
    let heard = |notes: Vec<Note>| played_from_its_start(&gliding_for(&playing(Sound::Bass, notes), glide_ms), frames);
    SoftAfterLoud { heard: heard(vec![loud, soft]), soft_alone: heard(vec![soft]), loud_alone: heard(vec![loud]), soft_starts: frame_of(soft_starts) }
}

impl SoftAfterLoud {
    fn assert_at_its_own_level_at(&self, when: &str, at: usize) {
        let (level, own) = (a1_level_at(&self.heard, at), a1_level_at(&self.soft_alone, at));
        assert!((level / own - 1.0).abs() < CLOSE_TO_ITS_OWN_LEVEL, "{when} it is at {level} against {own} for the soft note alone");
    }

    fn assert_no_steeper_than_either_alone(&self) {
        let steepest = max_step(&self.heard);
        let alone = max_step(&self.soft_alone).max(max_step(&self.loud_alone));
        assert!(steepest <= alone, "a step of {steepest} against {alone} of one note alone");
    }

    fn assert_never_louder_than_just_before(&self) {
        let cycle_at = |from: usize| rms(self.heard[from..from + A1_CYCLE].iter().copied());
        let before = cycle_at(self.soft_starts - A1_CYCLE);
        let loudest = (0..CYCLES_OF_A1_IN_100_MS).map(|n| cycle_at(self.soft_starts + n * A1_CYCLE)).fold(0.0, f32::max);
        assert!(loudest <= before, "a cycle after it starts is {loudest} against {before} the cycle before");
    }
}

#[test]
fn a_soft_bass_note_taking_over_a_loud_one_is_at_its_own_level_after_the_glide_time_without_a_click_or_a_swell() {
    let played = a_soft_a1_after_a_loud_one(GlideTime::AT_REST.ms(), LOUD_NOTE_ENDS);

    played.assert_at_its_own_level_at("after the glide time", played.soft_starts + GLIDE_FRAMES);
    played.assert_at_its_own_level_at("a quarter-second in", played.soft_starts + SECOND / 4);
    played.assert_no_steeper_than_either_alone();
    played.assert_never_louder_than_just_before();
}

#[test]
fn a_soft_bass_note_taking_over_a_loud_ones_release_tail_does_not_swell_above_it() {
    let played = a_soft_a1_after_a_loud_one(GlideTime::AT_REST.ms(), LOUD_NOTE_ENDS + A_RELEASE_TAIL_IN);

    played.assert_never_louder_than_just_before();
    played.assert_no_steeper_than_either_alone();
}

#[test]
fn a_soft_bass_note_taking_over_a_loud_one_on_a_track_with_a_glide_of_0_ms_is_at_its_own_level_after_a_fade_without_a_click() {
    let played = a_soft_a1_after_a_loud_one(0, LOUD_NOTE_ENDS);

    played.assert_at_its_own_level_at("after a fade", played.soft_starts + A_FADE);
    played.assert_no_steeper_than_either_alone();
}
