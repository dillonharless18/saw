use saw_core::{Clip, Command, Lyric, Note, PADS, PADS_BEFORE_THE_RIM_AND_CYMBALS, Pad, Position, Project, Sound, TimeSignature, TrackId, TrackSetting};
use saw_engine::{AudioProcessor, EngineHandle, KeyEvent, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const SECOND: usize = SAMPLE_RATE as usize;
const LONGER_THAN_A_STOPS_FADE: usize = SECOND / 10;
const SIXTEENTH: u64 = 240;
const SIXTEENTH_FRAMES_AT_120_BPM: usize = SECOND / 8;
const TWO_BAR_LOOP_TICKS: u64 = 7_680;
const FULL: u8 = 127;
const INAUDIBLE: f32 = 1e-3;
const FIRST_50_MS: usize = SECOND / 20;
const A_BAR: u64 = 3_840;
const A_BEAT: u64 = 960;

type StartTick = u64;
type DrawnLength = u64;
type Hit = (Pad, StartTick, DrawnLength);

fn hit(pad: Pad, start_tick: u64) -> Hit {
    (pad, start_tick, SIXTEENTH)
}

fn no_tracks_at_120_bpm_looping_two_bars() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)).unwrap());
    p
}

fn add_drums_at_full_velocity(p: &mut Project, name: &str, hits: &[Hit]) -> TrackId {
    let notes = hits.iter().map(|(pad, start, length)| Note::new(pad.pitch(), *start, *length, FULL)).collect();
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, notes));
    let track = p.add_track_playing(name, Sound::DrumKit);
    p.place_clip(track, clip, 0);
    track
}

fn drums(hits: &[Hit]) -> (Project, TrackId) {
    let mut p = no_tracks_at_120_bpm_looping_two_bars();
    let track = add_drums_at_full_velocity(&mut p, "Drums", hits);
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

fn zero_crossings(samples: &[f32]) -> usize {
    samples.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
}

fn max_step(samples: &[f32]) -> f32 {
    samples.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))
}

fn one_hit_for_half_a_second(pad: Pad) -> Vec<f32> {
    played_from_its_start(&drums(&[hit(pad, 0)]).0, SECOND / 2)
}

#[test]
fn every_pad_sounds_and_none_is_too_loud() {
    for pad in PADS {
        let heard = peak(&one_hit_for_half_a_second(pad));
        assert!(heard > 0.04, "{} is too quiet to hear: {heard}", pad.name());
        assert!(heard < 0.35, "{} is too loud: {heard}", pad.name());
    }
}

#[test]
fn a_full_downbeat_leaves_half_the_headroom_for_everything_else() {
    let (kick_snare_and_hat_as_hard_as_can_be, _) = drums(&[hit(Pad::Kick, 0), hit(Pad::Snare, 0), hit(Pad::ClosedHat, 0)]);

    let heard = peak(&played_from_its_start(&kick_snare_and_hat_as_hard_as_can_be, SECOND / 2));

    assert!(heard < 0.5, "nothing limits the engine's output, so the kit must not use it all up: {heard}");
}

fn one_pole_low_pass(samples: &[f32], hz: f32) -> Vec<f32> {
    let coeff = 1.0 - (-std::f32::consts::TAU * hz / SAMPLE_RATE as f32).exp();
    let mut held = 0.0;
    samples
        .iter()
        .map(|sample| {
            held += coeff * (sample - held);
            held
        })
        .collect()
}

#[test]
fn a_hat_is_all_sizzle_with_next_to_nothing_low_in_it() {
    for hat in [Pad::ClosedHat, Pad::OpenHat] {
        let heard = one_hit_for_half_a_second(hat);
        let low = peak(&one_pole_low_pass(&heard, 1_000.0));
        assert!(low < 0.1 * peak(&heard), "{}: {low} of {} is below 1 kHz", hat.name(), peak(&heard));
    }
}

#[test]
fn a_clap_is_a_band_of_noise_not_the_whole_of_it() {
    let brightness = |pad| zero_crossings(&one_hit_for_half_a_second(pad)[..FIRST_50_MS]);

    let (clap, snare, tom) = (brightness(Pad::Clap), brightness(Pad::Snare), brightness(Pad::HighTom));
    assert!(
        clap < snare / 2 && clap > 3 * tom,
        "far fewer crossings than the snare's wide noise, far more than a tom's tone: clap {clap}, snare {snare}, high tom {tom}"
    );
}

#[test]
fn every_pad_is_a_sound_of_its_own() {
    for (i, a) in PADS.iter().enumerate() {
        for b in &PADS[i + 1..] {
            assert_ne!(one_hit_for_half_a_second(*a), one_hit_for_half_a_second(*b), "{} and {} sound the same", a.name(), b.name());
        }
    }
}

#[test]
fn the_kick_is_the_lowest_the_toms_rise_and_the_hats_are_the_highest() {
    let while_every_pad_still_sounds = FIRST_50_MS;
    let brightness = |pad| zero_crossings(&one_hit_for_half_a_second(pad)[..while_every_pad_still_sounds]);

    let [kick, low, mid, high] = [Pad::Kick, Pad::LowTom, Pad::MidTom, Pad::HighTom].map(brightness);
    assert!(kick < low && low < mid && mid < high, "kick {kick}, toms {low} {mid} {high}");
    for bright in [Pad::Snare, Pad::Clap, Pad::ClosedHat, Pad::OpenHat] {
        assert!(brightness(bright) > high, "{} is no brighter than a tom", bright.name());
    }
}

#[test]
fn a_closed_hat_is_over_quickly_and_an_open_hat_rings() {
    let later = SECOND / 5..SECOND / 4;

    assert!(peak(&one_hit_for_half_a_second(Pad::ClosedHat)[later.clone()]) < INAUDIBLE);
    assert!(peak(&one_hit_for_half_a_second(Pad::OpenHat)[later]) > 10.0 * INAUDIBLE);
}

const LONGER_THAN_A_CRASH_RINGS: usize = 6 * SECOND;
const CYMBALS: [Pad; 4] = [Pad::Crash, Pad::Ride, Pad::China, Pad::Splash];

fn one_hit_left_to_ring(pad: Pad) -> Vec<f32> {
    let mut p = no_tracks_at_120_bpm_looping_two_bars();
    p.set_loop(0, p.tick_at(Position::new(5, 1, 0)).unwrap());
    add_drums_at_full_velocity(&mut p, "Drums", &[hit(pad, 0)]);
    played_from_its_start(&p, LONGER_THAN_A_CRASH_RINGS + SECOND)
}

#[test]
fn every_pad_dies_away_to_nothing() {
    for pad in PADS {
        let long = one_hit_left_to_ring(pad);
        let over_by = if CYMBALS.contains(&pad) { LONGER_THAN_A_CRASH_RINGS } else { 2 * SECOND };
        assert_eq!(peak(&long[over_by..]), 0.0, "{} never ends", pad.name());
    }
}

fn seconds_until_the_last_sample_heard(samples: &[f32]) -> f32 {
    samples.iter().rposition(|sample| sample.abs() > INAUDIBLE).unwrap_or(0) as f32 / SECOND as f32
}

fn heard_for_seconds(pad: Pad) -> f32 {
    seconds_until_the_last_sample_heard(&one_hit_left_to_ring(pad))
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

fn share_below(samples: &[f32], hz: f32) -> f32 {
    let low = rms(&one_pole_low_pass(samples, hz));
    (low * low) / (rms(samples) * rms(samples))
}

#[test]
fn a_rim_is_a_click_heard_for_under_0_15_s_brighter_than_a_tom_and_darker_than_a_hat() {
    let brightness = |pad| zero_crossings(&one_hit_for_half_a_second(pad)[..FIRST_50_MS]);

    let heard = heard_for_seconds(Pad::Rim);
    let (rim, tom, hat) = (brightness(Pad::Rim), brightness(Pad::HighTom), brightness(Pad::ClosedHat));

    assert!(heard < 0.15, "the rim is heard for {heard} s");
    assert!(rim > 3 * tom && 3 * rim < hat, "rim {rim}, high tom {tom}, closed hat {hat}");
    assert!(share_below(&one_hit_for_half_a_second(Pad::Rim)[..FIRST_50_MS], 200.0) < 0.1, "a rim has next to no low end");
}

#[test]
fn the_splash_dies_first_then_the_china_the_ride_and_the_crash_which_rings_for_seconds() {
    let [crash, ride, china, splash] = CYMBALS.map(heard_for_seconds);

    assert!(splash < china && china < ride && ride < crash, "splash {splash} s, china {china} s, ride {ride} s, crash {crash} s");
    assert!(splash < 1.2 && crash > 2.5, "splash {splash} s, crash {crash} s");
    assert!(splash > heard_for_seconds(Pad::OpenHat), "even a splash rings longer than an open hat");
}

#[test]
fn a_crash_swells_after_it_is_struck_and_the_other_cymbals_fall_from_the_strike() {
    for pad in CYMBALS {
        let heard = one_hit_left_to_ring(pad);
        let (strike, after) = (rms(&heard[..FIRST_50_MS]), rms(&heard[SECOND / 4..SECOND / 2]));
        let swells = after > strike;
        assert_eq!(swells, pad == Pad::Crash, "{}: {strike} at the strike, {after} a quarter of a second on", pad.name());
    }
}

#[test]
fn a_cymbal_has_little_below_1_khz_and_the_ride_is_darkest_then_the_china_the_crash_and_the_splash() {
    let brightness = |pad| zero_crossings(&one_hit_for_half_a_second(pad)[..FIRST_50_MS]);

    for pad in CYMBALS {
        let low = share_below(&one_hit_for_half_a_second(pad)[..FIRST_50_MS], 1_000.0);
        assert!(low < 0.15, "{}: {low} of its energy is below 1 kHz", pad.name());
    }
    let [crash, ride, china, splash] = CYMBALS.map(brightness);
    assert!(ride < china && china < crash && crash < splash, "ride {ride}, china {china}, crash {crash}, splash {splash}");
    assert!(ride > 3 * brightness(Pad::HighTom));
}

#[test]
fn the_ride_rings_with_a_ping_in_the_middle_more_than_the_crash_does() {
    let middle_share = |pad| {
        let first = &one_hit_for_half_a_second(pad)[..FIRST_50_MS];
        share_below(first, 4_000.0) - share_below(first, 1_000.0)
    };

    let (ride, crash) = (middle_share(Pad::Ride), middle_share(Pad::Crash));

    assert!(ride > 2.0 * crash, "between 1 and 4 kHz: ride {ride}, crash {crash}");
}

#[test]
fn how_long_a_hit_is_drawn_does_not_change_how_it_sounds() {
    for pad in PADS {
        let short = played_from_its_start(&drums(&[(pad, 0, 10)]).0, SECOND);
        let long = played_from_its_start(&drums(&[(pad, 0, TWO_BAR_LOOP_TICKS)]).0, SECOND);
        assert_eq!(short, long, "{}", pad.name());
    }
}

#[test]
fn a_harder_hit_is_louder() {
    let at = |velocity: u8| {
        let mut p = no_tracks_at_120_bpm_looping_two_bars();
        let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(Pad::Snare.pitch(), 0, SIXTEENTH, velocity)]));
        let track = p.add_track_playing("Drums", Sound::DrumKit);
        p.place_clip(track, clip, 0);
        peak(&played_from_its_start(&p, SECOND / 4))
    };

    assert!(at(127) > 1.5 * at(64));
}

fn ring_after_the_closed_hat(project: &Project) -> f32 {
    let heard = played_from_its_start(project, SECOND / 2);
    let once_a_closed_hat_a_sixteenth_later_is_over = SIXTEENTH_FRAMES_AT_120_BPM + SECOND / 5;
    peak(&heard[once_a_closed_hat_a_sixteenth_later_is_over..])
}

#[test]
fn a_closed_hat_cuts_off_an_open_hat_that_is_still_ringing() {
    let open_alone = ring_after_the_closed_hat(&drums(&[hit(Pad::OpenHat, 0)]).0);
    let cut = ring_after_the_closed_hat(&drums(&[hit(Pad::OpenHat, 0), hit(Pad::ClosedHat, SIXTEENTH)]).0);

    assert!(open_alone > 10.0 * INAUDIBLE, "the open hat rings on by itself: {open_alone}");
    assert!(cut < INAUDIBLE, "the closed hat cut it: {cut}");
}

#[test]
fn a_closed_hat_leaves_the_other_pads_and_another_tracks_open_hat_ringing() {
    let (mut two_kits, _) = drums(&[hit(Pad::OpenHat, 0)]);
    add_drums_at_full_velocity(&mut two_kits, "Drums 2", &[hit(Pad::ClosedHat, SIXTEENTH)]);
    let open_alone = ring_after_the_closed_hat(&drums(&[hit(Pad::OpenHat, 0)]).0);

    assert!(ring_after_the_closed_hat(&two_kits) > 0.9 * open_alone);

    let kick_alone = ring_after_the_closed_hat(&drums(&[hit(Pad::Kick, 0)]).0);
    let kick_and_hat = ring_after_the_closed_hat(&drums(&[hit(Pad::Kick, 0), hit(Pad::ClosedHat, SIXTEENTH)]).0);
    assert!(kick_alone > INAUDIBLE && kick_and_hat > 0.9 * kick_alone);
}

#[test]
fn an_open_hat_struck_with_a_closed_hat_at_the_same_moment_still_rings() {
    let together = ring_after_the_closed_hat(&drums(&[hit(Pad::OpenHat, SIXTEENTH), hit(Pad::ClosedHat, SIXTEENTH)]).0);

    assert!(together > 10.0 * INAUDIBLE);
}

#[test]
fn a_pad_struck_again_while_it_rings_starts_afresh_without_a_click() {
    for pad in [Pad::Kick, Pad::LowTom, Pad::OpenHat] {
        let away_from_the_fade_in_at_the_start = SIXTEENTH;
        let alone = played_from_its_start(&drums(&[hit(pad, away_from_the_fade_in_at_the_start)]).0, SECOND / 2);
        let after_another = played_from_its_start(&drums(&[hit(pad, 0), hit(pad, away_from_the_fade_in_at_the_start)]).0, SECOND / 2);

        let second = SIXTEENTH_FRAMES_AT_120_BPM..SIXTEENTH_FRAMES_AT_120_BPM + SECOND / 20;
        assert!(
            peak(&after_another[second.clone()]) > 0.9 * peak(&alone[second]),
            "{} struck again is as loud as by itself",
            pad.name()
        );
        let (steepest, own) = (max_step(&after_another), max_step(&alone));
        assert!(steepest <= 1.3 * own, "{} clicks when struck again: {steepest} against {own}", pad.name());
    }
}

#[test]
fn two_drum_tracks_striking_the_same_pad_are_both_heard() {
    let (mut two_kits, _) = drums(&[hit(Pad::Kick, 0)]);
    add_drums_at_full_velocity(&mut two_kits, "Drums 2", &[hit(Pad::Kick, 0)]);

    let one_kit = peak(&one_hit_for_half_a_second(Pad::Kick));
    let both = peak(&played_from_its_start(&two_kits, SECOND / 2));

    assert!((both / one_kit - 2.0).abs() < 0.01, "{both} against {one_kit}");
}

#[test]
fn a_drum_track_is_heard_at_its_level_muted_or_turned_down() {
    let (mut p, track) = drums(&[hit(Pad::Snare, 0)]);
    let full = peak(&played_from_its_start(&p, SECOND / 4));

    p.set_track_setting(track, TrackSetting::Volume(0.5)).unwrap();
    let half_way_down = peak(&played_from_its_start(&p, SECOND / 4));
    assert!((half_way_down / full - 0.25).abs() < 0.01, "{half_way_down} against {full}");

    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    assert_eq!(peak(&played_from_its_start(&p, SECOND / 4)), 0.0);
}

#[test]
fn a_hit_struck_while_its_track_was_muted_is_not_heard_when_the_track_is_unmuted() {
    let (mut p, track) = drums(&[hit(Pad::OpenHat, 0)]);
    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let while_the_open_hat_would_still_ring_had_it_been_struck = SECOND / 20;
    render_left(&mut processor, while_the_open_hat_would_still_ring_had_it_been_struck);

    p.set_track_setting(track, TrackSetting::Muted(false)).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));

    assert_eq!(peak(&render_left(&mut processor, SECOND / 10)), 0.0);
}

#[test]
fn a_hit_already_past_is_not_struck_when_playback_starts_inside_its_note() {
    let (p, _) = drums(&[(Pad::ClosedHat, 0, A_BAR)]);
    let (mut handle, mut processor) = engine_with(&p);
    let a_beat_into_it = SECOND as u64 / 2;

    handle.seek(a_beat_into_it);
    handle.play();

    assert_eq!(peak(&render_left(&mut processor, SECOND / 2)), 0.0);
}

#[test]
fn an_edit_elsewhere_does_not_strike_a_hit_again() {
    let (mut p, track) = drums(&[(Pad::ClosedHat, 0, A_BAR)]);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let inside_the_first_hits_note = SECOND / 2;
    render_left(&mut processor, inside_the_first_hits_note);

    let the_next_bar = A_BAR;
    p.apply(Command::AddNote {
        track,
        pitch: Pad::Kick.pitch(),
        start_tick: the_next_bar,
        duration_ticks: SIXTEENTH,
        velocity: FULL,
        lyric: Lyric::NONE,
    })
    .unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));

    assert_eq!(peak(&render_left(&mut processor, SECOND / 4)), 0.0);
}

#[test]
fn a_hit_rings_on_over_the_loops_end() {
    let loop_frames = 4 * SECOND;
    let (p, _) = drums(&[hit(Pad::OpenHat, TWO_BAR_LOOP_TICKS - SIXTEENTH)]);

    let heard = played_from_its_start(&p, loop_frames + SECOND / 10);

    let second_time_round_where_no_hit_starts = loop_frames;
    assert!(peak(&heard[second_time_round_where_no_hit_starts..]) > 10.0 * INAUDIBLE);
}

#[test]
fn stopping_silences_the_kit_and_it_plays_the_same_the_next_time() {
    let (p, _) = drums(&[hit(Pad::OpenHat, 0), hit(Pad::Snare, SIXTEENTH)]);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let first = render_left(&mut processor, SECOND / 4);

    handle.stop();
    render_left(&mut processor, LONGER_THAN_A_STOPS_FADE);
    assert_eq!(peak(&render_left(&mut processor, LONGER_THAN_A_STOPS_FADE)), 0.0);
    handle.play();
    let again = render_left(&mut processor, SECOND / 4);

    assert_eq!(first, again, "the second time has the same fade-in at the start as the first");
}

#[test]
fn a_deleted_drum_tracks_hit_dies_away_and_is_not_cut() {
    let (mut p, track) = drums(&[hit(Pad::OpenHat, 0)]);
    let _another_so_the_drums_can_be_deleted = p.add_track("Synth");
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render_left(&mut processor, SECOND / 20);

    p.apply(Command::RemoveTrack { track }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));

    assert!(peak(&render_left(&mut processor, SECOND / 20)) > 10.0 * INAUDIBLE);
}

#[test]
fn a_synth_track_beside_the_drums_plays_as_it_always_did() {
    let synth_alone = {
        let mut p = no_tracks_at_120_bpm_looping_two_bars();
        let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, vec![Note::new(69, 0, TWO_BAR_LOOP_TICKS, 100)]));
        let track = p.add_track("Synth");
        p.place_clip(track, clip, 0);
        p
    };
    let mut with_silent_drums = synth_alone.clone();
    add_drums_at_full_velocity(&mut with_silent_drums, "Drums", &[]);

    assert_eq!(played_from_its_start(&synth_alone, SECOND / 2), played_from_its_start(&with_silent_drums, SECOND / 2));
}

#[test]
fn a_pad_can_be_heard_by_itself_while_stopped() {
    let (p, _) = drums(&[]);
    let (mut handle, mut processor) = engine_with(&p);

    handle.audition(Pad::Snare, FULL);
    let heard = render_left(&mut processor, SECOND / 4);

    let in_the_music = one_hit_for_half_a_second(Pad::Snare);
    assert!(
        peak(&heard) > 0.9 * peak(&in_the_music),
        "as loud as in the music, with no fade-in since nothing but the pad is starting: {} against {}",
        peak(&heard),
        peak(&in_the_music)
    );
    assert_eq!(handle.playhead_frame(), 0, "the transport has not moved");
}

#[test]
fn a_pad_heard_by_itself_is_added_to_the_music_and_leaves_it_as_it_was() {
    let (p, _) = drums(&[hit(Pad::Kick, 0)]);
    let music = played_from_its_start(&p, SECOND / 2);

    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let before = render_left(&mut processor, SECOND / 4);
    handle.audition(Pad::OpenHat, FULL);
    let with_the_pad = render_left(&mut processor, SECOND / 4);

    assert_eq!(before, music[..SECOND / 4]);
    assert_ne!(with_the_pad, music[SECOND / 4..]);
    handle.stop();
    render_left(&mut processor, LONGER_THAN_A_STOPS_FADE);
    assert!(peak(&render_left(&mut processor, SECOND / 20)) > INAUDIBLE, "stopping the music does not cut the pad short");
    render_left(&mut processor, 2 * SECOND);
    assert_eq!(peak(&render_left(&mut processor, SECOND / 10)), 0.0, "and the pad dies away");
}

#[test]
fn a_muted_drum_tracks_pad_is_still_heard_by_itself() {
    let (mut p, track) = drums(&[]);
    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    let (mut handle, mut processor) = engine_with(&p);

    handle.audition(Pad::Kick, FULL);

    assert!(peak(&render_left(&mut processor, SECOND / 4)) > 0.1);
}

#[test]
fn a_ringing_hit_keeps_its_tracks_level_when_a_track_before_it_is_removed() {
    let with_an_empty_track_first = || {
        let mut p = no_tracks_at_120_bpm_looping_two_bars();
        let empty = add_drums_at_full_velocity(&mut p, "Empty", &[]);
        add_drums_at_full_velocity(&mut p, "Drums", &[hit(Pad::OpenHat, 0)]);
        (p, empty)
    };
    let (mut p, empty) = with_an_empty_track_first();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let (unchanged, _) = with_an_empty_track_first();
    let (mut reloaded, mut played_unchanged) = engine_with(&unchanged);
    reloaded.play();
    assert_eq!(render_left(&mut processor, SECOND / 50), render_left(&mut played_unchanged, SECOND / 50));

    p.apply(Command::RemoveTrack { track: empty }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    reloaded.load(Sequence::from_project(&unchanged, SAMPLE_RATE));
    let ringing_on = render_left(&mut processor, SECOND / 10);

    assert!(peak(&ringing_on) > 10.0 * INAUDIBLE);
    assert_eq!(ringing_on, render_left(&mut played_unchanged, SECOND / 10));
}

const RENDER_OF_A_BEAT_ON_THE_EIGHT_PADS_SINCE_BUGS_340_AND_341: u64 = 8_354_993_270_890_098_682;

fn fnv1a_of_the_bits(samples: &[f32]) -> u64 {
    samples.iter().flat_map(|sample| sample.to_bits().to_le_bytes()).fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

fn a_beat_striking_each_in_turn(pads: &[Pad]) -> Project {
    let mut p = no_tracks_at_120_bpm_looping_two_bars();
    let notes = (0..32u64)
        .flat_map(|step| {
            let pad = pads[(step * 3 % pads.len() as u64) as usize];
            let velocity = 40 + (step * 29 % 88) as u8;
            let under = if step % 4 == 0 { vec![Note::new(Pad::Kick.pitch(), step * SIXTEENTH, SIXTEENTH, FULL)] } else { Vec::new() };
            under.into_iter().chain([Note::new(pad.pitch(), step * SIXTEENTH, SIXTEENTH, velocity)])
        })
        .collect();
    let clip = p.add_clip(Clip::midi(TWO_BAR_LOOP_TICKS, notes));
    let track = p.add_track_playing("Drums", Sound::DrumKit);
    p.place_clip(track, clip, 0);
    p
}

fn rendered_for_five_seconds(project: &Project) -> Vec<f32> {
    saw_engine::render_offline(Sequence::from_project(project, SAMPLE_RATE), SAMPLE_RATE, 5 * SECOND)
}

#[test]
fn a_beat_made_before_the_rim_and_cymbals_renders_to_the_very_bit_as_it_did() {
    let rendered = rendered_for_five_seconds(&a_beat_striking_each_in_turn(&PADS_BEFORE_THE_RIM_AND_CYMBALS));

    assert!(peak(&rendered) > 0.1, "the beat is heard: {}", peak(&rendered));
    assert_eq!(fnv1a_of_the_bits(&rendered), RENDER_OF_A_BEAT_ON_THE_EIGHT_PADS_SINCE_BUGS_340_AND_341, "recorded on this Mac once a replaced hit faded on its own strip (bugs 340 and 341): a mismatch is a change to the eight old pads' sound, or another machine's maths library");
}

const PADS_BEFORE_THE_HAND_PERCUSSION: [Pad; 13] = [
    Pad::Kick,
    Pad::Rim,
    Pad::Snare,
    Pad::Clap,
    Pad::LowTom,
    Pad::MidTom,
    Pad::HighTom,
    Pad::ClosedHat,
    Pad::OpenHat,
    Pad::Crash,
    Pad::Ride,
    Pad::China,
    Pad::Splash,
];
const RENDER_OF_A_BEAT_ON_THE_THIRTEEN_PADS_SINCE_BUGS_340_AND_341: u64 = 15_950_920_994_360_648_687;

#[test]
fn a_beat_made_before_the_hand_percussion_renders_to_the_very_bit_as_it_did() {
    let rendered = rendered_for_five_seconds(&a_beat_striking_each_in_turn(&PADS_BEFORE_THE_HAND_PERCUSSION));

    assert!(peak(&rendered) > 0.1, "the beat is heard: {}", peak(&rendered));
    assert_eq!(fnv1a_of_the_bits(&rendered), RENDER_OF_A_BEAT_ON_THE_THIRTEEN_PADS_SINCE_BUGS_340_AND_341, "recorded on this Mac once a replaced hit faded on its own strip (bugs 340 and 341): a mismatch is a change to the thirteen earlier pads' sound, or another machine's maths library");
}

fn every_pad_added_since_the_first_eight() -> Vec<Pad> {
    PADS.into_iter().filter(|pad| !PADS_BEFORE_THE_RIM_AND_CYMBALS.contains(pad)).collect()
}

#[test]
fn a_key_on_a_keyboard_at_a_new_pads_general_midi_note_plays_that_pad_on_a_drum_track() {
    for pad in every_pad_added_since_the_first_eight() {
        let (p, drums) = drums(&[]);
        let (mut handle, mut processor) = engine_with(&p);
        let mut keys = handle.take_live_keys().unwrap();

        keys.key(drums, KeyEvent::Down { pitch: pad.pitch(), velocity: FULL });
        let heard = render_left(&mut processor, SECOND / 2);

        let from_the_editor = one_hit_for_half_a_second(pad);
        assert!(peak(&heard) > 0.04, "{} is heard from a key: {}", pad.name(), peak(&heard));
        let (keyed, edited) = (zero_crossings(&heard[..FIRST_50_MS]), zero_crossings(&from_the_editor[..FIRST_50_MS]));
        assert!(keyed.abs_diff(edited) * 10 < edited, "{} from a key is as bright as from the editor: {keyed} and {edited}", pad.name());
    }
}

#[test]
fn a_new_pad_is_in_the_mix_file_and_its_tracks_stem_as_it_is_heard_playing() {
    let the_second_beat = SECOND / 2..SECOND;
    for pad in every_pad_added_since_the_first_eight() {
        let (p, drums) = drums(&[hit(pad, A_BEAT)]);
        let left_of = |render: saw_engine::Render| -> Vec<f32> { render.frames[the_second_beat.clone()].iter().map(|frame| frame.left).collect() };

        let (mix, stem) = (left_of(saw_engine::render_to_the_end(&p, &[])), left_of(saw_engine::render_stem(&p, drums, &[])));

        let playing = &played_from_its_start(&p, SECOND)[the_second_beat.clone()];
        assert!(peak(playing) > 0.04, "{}", pad.name());
        assert_eq!(mix, playing, "{} in the mix file", pad.name());
        assert_eq!(stem, playing, "{} in the stem", pad.name());
    }
}

fn power_at(samples: &[f32], hz: f32) -> f32 {
    let turn = std::f32::consts::TAU * hz / SAMPLE_RATE as f32;
    let (with, against) = samples.iter().enumerate().fold((0.0f64, 0.0f64), |(with, against), (at, sample)| {
        let angle = f64::from(turn) * at as f64;
        (with + f64::from(*sample) * angle.cos(), against + f64::from(*sample) * angle.sin())
    });
    ((with * with + against * against) / (samples.len() as f64).powi(2)) as f32
}

fn loudest_hz_between(samples: &[f32], low: u32, high: u32) -> f32 {
    (low..=high).map(|hz| hz as f32).max_by(|a, b| power_at(samples, *a).total_cmp(&power_at(samples, *b))).unwrap_or(0.0)
}

fn power_between(samples: &[f32], low: u32, high: u32) -> f32 {
    (low..=high).step_by(10).map(|hz| power_at(samples, hz as f32)).sum()
}

const MS: usize = SECOND / 1_000;

fn one_hit_clear_of_the_fade_in(pad: Pad) -> Vec<f32> {
    let the_second_beat = SECOND / 2;
    played_from_its_start(&drums(&[hit(pad, A_BEAT)]).0, the_second_beat + SECOND)[the_second_beat..].to_vec()
}

fn heard_clear_of_the_fade_in_for_seconds(pad: Pad) -> f32 {
    seconds_until_the_last_sample_heard(&one_hit_clear_of_the_fade_in(pad))
}

fn share_above_1_khz(samples: &[f32]) -> f32 {
    1.0 - share_below(samples, 1_000.0)
}

fn no_further_than(hz_apart: f32, measured_hz: f32, expected_hz: f32) -> bool {
    (measured_hz - expected_hz).abs() <= hz_apart
}

fn the_hand_percussion() -> Vec<Pad> {
    PADS.into_iter().filter(|pad| !PADS_BEFORE_THE_HAND_PERCUSSION.contains(pad)).collect()
}

#[test]
fn each_hand_percussion_pad_struck_clear_of_the_fade_in_is_heard_and_is_about_as_loud_as_a_tom_at_most() {
    let tom = peak(&one_hit_clear_of_the_fade_in(Pad::HighTom));
    for pad in the_hand_percussion() {
        let heard = peak(&one_hit_clear_of_the_fade_in(pad));
        assert!(heard > 0.1 && heard < 1.1 * tom, "{}: {heard}, a high tom {tom}", pad.name());
    }
}

#[test]
fn the_cowbells_two_tones_are_within_3_hz_of_587_and_845_hz_the_higher_the_louder() {
    let heard = one_hit_clear_of_the_fade_in(Pad::Cowbell);
    let ring = &heard[..SECOND / 4];

    let (lower, higher) = (loudest_hz_between(ring, 400, 700), loudest_hz_between(ring, 701, 1_200));

    assert!(no_further_than(3.0, lower, 587.0) && no_further_than(3.0, higher, 845.0), "the cowbell's tones are at {lower} and {higher} Hz");
    assert!(power_at(ring, 845.0) > power_at(ring, 587.0), "a little more of the higher tone gives the clank");
    assert!(power_at(ring, 700.0) < 0.01 * power_at(ring, 587.0), "nothing sounds between the two tones");
    assert!(power_at(ring, 3.0 * 845.0) > 0.1 * power_at(ring, 845.0), "the band at 2.64 kHz lifts the overtones near it");
}

#[test]
fn a_cowbell_is_a_loud_impact_then_a_quieter_tail_that_rings_a_third_of_a_second() {
    let heard = one_hit_clear_of_the_fade_in(Pad::Cowbell);

    let (impact, soon_after, later) = (peak(&heard[..5 * MS]), peak(&heard[20 * MS..30 * MS]), peak(&heard[40 * MS..50 * MS]));
    let seconds = heard_clear_of_the_fade_in_for_seconds(Pad::Cowbell);

    assert!(impact > 2.5 * soon_after, "the impact stands well above the tail: {impact} then {soon_after}");
    assert!(soon_after < 1.6 * later, "and the tail falls slowly: {soon_after} then {later}");
    assert!(seconds > 0.25 && seconds < 0.5, "the cowbell is heard for {seconds} s");
}

#[test]
fn a_clave_is_one_steady_tone_at_2_5_khz_gone_in_under_a_fifth_of_a_second() {
    let heard = one_hit_clear_of_the_fade_in(Pad::Clave);

    let tone = loudest_hz_between(&heard[..FIRST_50_MS], 1_000, 5_000);
    let crossings_in_20_ms = zero_crossings(&heard[5 * MS..25 * MS]);
    let seconds = heard_clear_of_the_fade_in_for_seconds(Pad::Clave);

    assert!(no_further_than(10.0, tone, 2_500.0), "the clave sounds at {tone} Hz");
    assert!(crossings_in_20_ms.abs_diff(100) <= 2, "a tone at 2.5 kHz with nothing else in it crosses zero 100 times in 20 ms: {crossings_in_20_ms}");
    assert!(seconds > 0.08 && seconds < 0.2, "the clave is heard for {seconds} s");
    assert!(seconds < heard_clear_of_the_fade_in_for_seconds(Pad::Cowbell), "shorter than the cowbell");
}

const ONE_HEADED_DRUMS_AND_THEIR_NOTES: [(Pad, f32); 6] =
    [(Pad::LowConga, 190.0), (Pad::HighConga, 280.0), (Pad::LowBongo, 390.0), (Pad::HighBongo, 520.0), (Pad::LowTimbale, 235.0), (Pad::HighTimbale, 350.0)];

fn note_ringing(heard: &[f32], near: f32) -> f32 {
    loudest_hz_between(heard, (0.8 * near) as u32, (1.25 * near) as u32)
}

#[test]
fn each_conga_bongo_and_timbale_rings_at_its_own_note() {
    for (pad, hz) in ONE_HEADED_DRUMS_AND_THEIR_NOTES {
        let heard = one_hit_clear_of_the_fade_in(pad);
        let settled = note_ringing(&heard[50 * MS..150 * MS], hz);
        assert!(no_further_than(0.01 * hz, settled, hz), "{} settles at {settled} Hz, not {hz}", pad.name());
        assert_eq!(loudest_hz_between(&heard[50 * MS..150 * MS], 100, 1_500), settled, "{}'s loudest tone is its note", pad.name());
    }
}

#[test]
fn the_low_drum_of_each_pair_rings_lower_than_its_high_one_and_both_bongos_ring_above_both_congas() {
    let settled = |(pad, hz): (Pad, f32)| note_ringing(&one_hit_clear_of_the_fade_in(pad)[50 * MS..150 * MS], hz);

    let [low_conga, high_conga, low_bongo, high_bongo, low_timbale, high_timbale] = ONE_HEADED_DRUMS_AND_THEIR_NOTES.map(settled);

    assert!(low_conga < high_conga && low_bongo < high_bongo && low_timbale < high_timbale, "{low_conga} {high_conga} {low_bongo} {high_bongo} {low_timbale} {high_timbale}");
    assert!(high_conga < low_bongo, "{high_conga} {low_bongo}");
}

#[test]
fn a_conga_or_bongo_starts_sharp_and_settles_more_than_a_timbale_does() {
    let sharp_at_the_strike = |pad: Pad, hz: f32| {
        let heard = one_hit_clear_of_the_fade_in(pad);
        note_ringing(&heard[..25 * MS], hz) / note_ringing(&heard[50 * MS..150 * MS], hz)
    };

    let [low_conga, high_conga, low_bongo, high_bongo, low_timbale, high_timbale] = ONE_HEADED_DRUMS_AND_THEIR_NOTES.map(|(pad, hz)| sharp_at_the_strike(pad, hz));

    for hand_drum in [low_conga, high_conga, low_bongo, high_bongo] {
        assert!(hand_drum > 1.02 && hand_drum < 1.06, "about half a semitone sharp over the first 25 ms: {hand_drum}");
    }
    for timbale in [low_timbale, high_timbale] {
        assert!(timbale > 1.005 && timbale < 1.02, "a timbale barely moves: {timbale}");
    }
}

#[test]
fn bongos_are_over_first_then_congas_then_timbales_and_the_low_drum_of_a_pair_rings_longer() {
    let [low_conga, high_conga, low_bongo, high_bongo, low_timbale, high_timbale] = ONE_HEADED_DRUMS_AND_THEIR_NOTES.map(|(pad, _)| heard_clear_of_the_fade_in_for_seconds(pad));

    assert!(
        high_bongo < low_bongo && low_bongo < high_conga && high_conga < low_conga && low_conga < high_timbale && high_timbale < low_timbale,
        "bongos {high_bongo} {low_bongo} s, congas {high_conga} {low_conga} s, timbales {high_timbale} {low_timbale} s"
    );
    assert!(high_bongo > 0.1 && low_timbale < heard_clear_of_the_fade_in_for_seconds(Pad::HighTom), "from {high_bongo} s to {low_timbale} s, none as long as a tom");
}

#[test]
fn a_conga_bongo_or_timbale_opens_with_a_burst_brighter_than_its_ring() {
    for (pad, _) in ONE_HEADED_DRUMS_AND_THEIR_NOTES {
        let heard = one_hit_clear_of_the_fade_in(pad);
        let (strike, ring) = (share_above_1_khz(&heard[..5 * MS]), share_above_1_khz(&heard[30 * MS..60 * MS]));
        assert!(strike > 1.5 * ring, "{}: {strike} of the strike is above 1 kHz, {ring} of the ring", pad.name());
    }
}

#[test]
fn a_timbale_rings_with_the_skins_own_overtone_at_1_59_times_its_note_far_more_than_a_conga_does() {
    let overtone = |pad: Pad, hz: f32| {
        let heard = one_hit_clear_of_the_fade_in(pad);
        let ring = &heard[20 * MS..120 * MS];
        let note = note_ringing(ring, hz);
        power_at(ring, 1.59 * note) / power_at(ring, note)
    };

    let [low_conga, high_conga, low_bongo, high_bongo, low_timbale, high_timbale] = ONE_HEADED_DRUMS_AND_THEIR_NOTES.map(|(pad, hz)| overtone(pad, hz));

    for hand_drum in [low_conga, high_conga, low_bongo, high_bongo] {
        assert!(hand_drum > 0.003 && hand_drum < 0.03, "a hand drum's overtone is there and faint: {hand_drum}");
    }
    for timbale in [low_timbale, high_timbale] {
        assert!(timbale > 0.1 && timbale > 10.0 * low_conga.max(high_conga), "a timbale's overtone rings on: {timbale}");
    }
}

#[test]
fn a_shaker_swells_for_a_moment_before_it_falls_and_is_gone_in_a_fifth_of_a_second() {
    let heard = one_hit_clear_of_the_fade_in(Pad::Shaker);

    let (at_the_start, a_moment_on, later) = (rms(&heard[..2 * MS]), rms(&heard[8 * MS..16 * MS]), rms(&heard[40 * MS..50 * MS]));
    let seconds = heard_clear_of_the_fade_in_for_seconds(Pad::Shaker);

    assert!(a_moment_on > 3.0 * at_the_start, "the beans arrive over a few ms: {at_the_start} then {a_moment_on}");
    assert!(later < 0.5 * a_moment_on, "then it falls: {later}");
    assert!(seconds > 0.08 && seconds < 0.2, "the shaker is heard for {seconds} s");
}

#[test]
fn a_shaker_is_noise_around_3_2_khz_with_little_below_2_or_above_5() {
    let heard = one_hit_clear_of_the_fade_in(Pad::Shaker);
    let ring = &heard[..100 * MS];

    let (below, around, above) = (power_between(ring, 500, 2_000), power_between(ring, 2_600, 3_800), power_between(ring, 5_000, 12_000));

    assert!(around > 5.0 * below && around > 5.0 * above, "below 2 kHz {below}, around 3.2 kHz {around}, above 5 kHz {above}");
    let loudest_bin = power_at(ring, loudest_hz_between(ring, 2_600, 3_800));
    assert!(loudest_bin < 0.1 * around, "noise, not a tone: its loudest 10 Hz holds {loudest_bin} of {around}");
}

#[test]
fn a_tambourine_is_struck_at_once_rings_longer_than_a_shaker_and_is_far_brighter() {
    let (tambourine, shaker) = (one_hit_clear_of_the_fade_in(Pad::Tambourine), one_hit_clear_of_the_fade_in(Pad::Shaker));

    let (at_the_start, a_moment_on) = (rms(&tambourine[..5 * MS]), rms(&tambourine[8 * MS..16 * MS]));
    let (seconds, shakers) = (heard_clear_of_the_fade_in_for_seconds(Pad::Tambourine), heard_clear_of_the_fade_in_for_seconds(Pad::Shaker));
    let brightness = |heard: &[f32]| zero_crossings(&heard[5 * MS..45 * MS]);

    assert!(at_the_start > 0.7 * a_moment_on, "no swell: {at_the_start} then {a_moment_on}");
    assert!(seconds > shakers && seconds > 0.15 && seconds < 0.35, "the tambourine is heard for {seconds} s, the shaker {shakers} s");
    assert!(brightness(&tambourine) > 2 * brightness(&shaker), "tambourine {}, shaker {}", brightness(&tambourine), brightness(&shaker));
}

#[test]
fn a_tambourines_jingles_ring_around_5_6_and_8_1_khz_each_smeared_wider_than_one_steady_ring_over_a_faint_knock_of_the_frame() {
    let heard = one_hit_clear_of_the_fade_in(Pad::Tambourine);
    let ring = &heard[..100 * MS];

    let (lower, between, higher) = (power_between(ring, 5_300, 5_900), power_between(ring, 6_400, 7_200), power_between(ring, 7_700, 8_500));
    let frame = power_between(ring, 2_000, 2_600);
    let (lower_centre, higher_centre) = (power_between(ring, 5_530, 5_670), power_between(ring, 8_000, 8_200));

    assert!(lower > 20.0 * between && higher > 20.0 * between, "jingles {lower} and {higher}, between them {between}");
    assert!(lower_centre < 0.6 * lower && higher_centre < 0.6 * higher, "retuned at each collision, a jingle spreads past its own width: {lower_centre} of {lower}, {higher_centre} of {higher}");
    assert!(frame > 0.002 * higher && frame < 0.1 * higher, "the frame is faint under the jingles: {frame} against {higher}");
}

#[test]
fn known_bug_429_the_rim_struck_clear_of_the_fade_in_is_louder_than_the_ceiling_the_kit_is_held_to() {
    let rim = peak(&one_hit_clear_of_the_fade_in(Pad::Rim));

    assert!(rim > 0.35, "the rim under the fade-in at the start passes every_pad_sounds_and_none_is_too_loud; clear of it, it peaks at {rim}");
}

