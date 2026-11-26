//! The drum kit, heard through the engine's control-and-render interface:
//! a drum track's notes are hits on the kit's pads.

use saw_core::{Clip, Command, Note, PADS, Pad, Position, Project, Sound, TimeSignature, TrackId, TrackSetting};
use saw_engine::{AudioProcessor, EngineHandle, Sequence, create_engine};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const SECOND: usize = SAMPLE_RATE as usize;
/// Long enough for a stop's fade to finish.
const SETTLE_FRAMES: usize = SECOND / 10;
/// A 1/16 at 120 bpm, in ticks and in frames.
const SIXTEENTH: u64 = 240;
const SIXTEENTH_FRAMES: usize = SECOND / 8;
/// The two bars that loop, in ticks.
const LOOP_TICKS: u64 = 7_680;
const FULL: u8 = 127;
/// Quieter than this is as good as silent.
const INAUDIBLE: f32 = 1e-3;

/// A hit: the pad, where it starts, and how long its note is drawn.
type Hit = (Pad, u64, u64);

fn hit(pad: Pad, start_tick: u64) -> Hit {
    (pad, start_tick, SIXTEENTH)
}

/// A 120 bpm 4/4 project looping two bars, with no tracks yet.
fn empty_project() -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.set_loop(0, p.tick_at(Position::new(3, 1, 0)));
    p
}

/// Add a drum track called `name` playing `hits` at full velocity.
fn add_drums(p: &mut Project, name: &str, hits: &[Hit]) -> TrackId {
    let notes = hits.iter().map(|(pad, start, length)| Note::new(pad.pitch(), *start, *length, FULL)).collect();
    let clip = p.add_clip(Clip::midi(LOOP_TICKS, notes));
    let track = p.add_track_playing(name, Sound::DrumKit);
    p.place_clip(track, clip, 0);
    track
}

fn drums(hits: &[Hit]) -> (Project, TrackId) {
    let mut p = empty_project();
    let track = add_drums(&mut p, "Drums", hits);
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

/// Number of sign changes: more of them is a higher or noisier sound.
fn zero_crossings(samples: &[f32]) -> usize {
    samples.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
}

fn max_step(samples: &[f32]) -> f32 {
    samples.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))
}

/// One hit on `pad` at the start, played for half a second.
fn one(pad: Pad) -> Vec<f32> {
    played(&drums(&[hit(pad, 0)]).0, SECOND / 2)
}

#[test]
fn every_pad_sounds_and_none_is_too_loud() {
    for pad in PADS {
        let heard = peak(&one(pad));
        assert!(heard > 0.04, "{} is too quiet to hear: {heard}", pad.name());
        assert!(heard < 0.35, "{} is too loud: {heard}", pad.name());
    }
}

#[test]
fn a_full_downbeat_leaves_half_the_headroom_for_everything_else() {
    // Kick, snare and a hat together, as hard as they can be hit. Nothing
    // limits the engine's output, so the kit must not use it all up.
    let (p, _) = drums(&[hit(Pad::Kick, 0), hit(Pad::Snare, 0), hit(Pad::ClosedHat, 0)]);

    let heard = peak(&played(&p, SECOND / 2));

    assert!(heard < 0.5, "{heard}");
}

/// `samples` with what lies above `hz` taken away (a plain one-pole filter: enough to tell low from high).
fn below(samples: &[f32], hz: f32) -> Vec<f32> {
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
        let heard = one(hat);
        let low = peak(&below(&heard, 1_000.0));
        assert!(low < 0.1 * peak(&heard), "{}: {low} of {} is below 1 kHz", hat.name(), peak(&heard));
    }
}

#[test]
fn a_clap_is_a_band_of_noise_not_the_whole_of_it() {
    // Over the first 50 ms: far fewer crossings than the snare's wide noise, far more than a tom's tone.
    let brightness = |pad| zero_crossings(&one(pad)[..SECOND / 20]);

    let (clap, snare, tom) = (brightness(Pad::Clap), brightness(Pad::Snare), brightness(Pad::HighTom));
    assert!(clap < snare / 2 && clap > 3 * tom, "clap {clap}, snare {snare}, high tom {tom}");
}

#[test]
fn every_pad_is_a_sound_of_its_own() {
    for (i, a) in PADS.iter().enumerate() {
        for b in &PADS[i + 1..] {
            assert_ne!(one(*a), one(*b), "{} and {} sound the same", a.name(), b.name());
        }
    }
}

#[test]
fn the_kick_is_the_lowest_the_toms_rise_and_the_hats_are_the_highest() {
    // Over the first 50 ms, while every pad is still sounding.
    let brightness = |pad| zero_crossings(&one(pad)[..SECOND / 20]);

    let [kick, low, mid, high] = [Pad::Kick, Pad::LowTom, Pad::MidTom, Pad::HighTom].map(brightness);
    assert!(kick < low && low < mid && mid < high, "kick {kick}, toms {low} {mid} {high}");
    for bright in [Pad::Snare, Pad::Clap, Pad::ClosedHat, Pad::OpenHat] {
        assert!(brightness(bright) > high, "{} is no brighter than a tom", bright.name());
    }
}

#[test]
fn a_closed_hat_is_over_quickly_and_an_open_hat_rings() {
    let later = SECOND / 5..SECOND / 4;

    assert!(peak(&one(Pad::ClosedHat)[later.clone()]) < INAUDIBLE);
    assert!(peak(&one(Pad::OpenHat)[later]) > 10.0 * INAUDIBLE);
}

#[test]
fn every_pad_dies_away_to_nothing() {
    for pad in PADS {
        let long = played(&drums(&[hit(pad, 0)]).0, 3 * SECOND);
        assert_eq!(peak(&long[2 * SECOND..]), 0.0, "{} never ends", pad.name());
    }
}

#[test]
fn how_long_a_hit_is_drawn_does_not_change_how_it_sounds() {
    for pad in PADS {
        let short = played(&drums(&[(pad, 0, 10)]).0, SECOND);
        let long = played(&drums(&[(pad, 0, LOOP_TICKS)]).0, SECOND);
        assert_eq!(short, long, "{}", pad.name());
    }
}

#[test]
fn a_harder_hit_is_louder() {
    let at = |velocity: u8| {
        let mut p = empty_project();
        let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(Pad::Snare.pitch(), 0, SIXTEENTH, velocity)]));
        let track = p.add_track_playing("Drums", Sound::DrumKit);
        p.place_clip(track, clip, 0);
        peak(&played(&p, SECOND / 4))
    };

    assert!(at(127) > 1.5 * at(64));
}

/// What is heard of the open hat's ring once a closed hat, a 1/16 after it, would itself be over.
fn ring_after_the_closed_hat(project: &Project) -> f32 {
    let heard = played(project, SECOND / 2);
    peak(&heard[SIXTEENTH_FRAMES + SECOND / 5..])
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
    add_drums(&mut two_kits, "Drums 2", &[hit(Pad::ClosedHat, SIXTEENTH)]);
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
        // The second hit by itself (away from the start, where playback fades in), and after a first.
        let alone = played(&drums(&[hit(pad, SIXTEENTH)]).0, SECOND / 2);
        let after_another = played(&drums(&[hit(pad, 0), hit(pad, SIXTEENTH)]).0, SECOND / 2);

        // It is heard: as loud as it is by itself.
        let second = SIXTEENTH_FRAMES..SIXTEENTH_FRAMES + SECOND / 20;
        assert!(peak(&after_another[second.clone()]) > 0.9 * peak(&alone[second]), "{}", pad.name());
        // And is hardly more abrupt than it is by itself. (Cut dead, the
        // first hit would leave a step tens of times a kick's own.)
        let (steepest, own) = (max_step(&after_another), max_step(&alone));
        assert!(steepest <= 1.3 * own, "{} clicks when struck again: {steepest} against {own}", pad.name());
    }
}

#[test]
fn two_drum_tracks_striking_the_same_pad_are_both_heard() {
    let (mut two_kits, _) = drums(&[hit(Pad::Kick, 0)]);
    add_drums(&mut two_kits, "Drums 2", &[hit(Pad::Kick, 0)]);

    let one_kit = peak(&one(Pad::Kick));
    let both = peak(&played(&two_kits, SECOND / 2));

    assert!((both / one_kit - 2.0).abs() < 0.01, "{both} against {one_kit}");
}

#[test]
fn a_drum_track_is_heard_at_its_level_muted_or_turned_down() {
    let (mut p, track) = drums(&[hit(Pad::Snare, 0)]);
    let full = peak(&played(&p, SECOND / 4));

    p.set_track_setting(track, TrackSetting::Volume(0.5)).unwrap();
    let half_way_down = peak(&played(&p, SECOND / 4));
    assert!((half_way_down / full - 0.25).abs() < 0.01, "{half_way_down} against {full}");

    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    assert_eq!(peak(&played(&p, SECOND / 4)), 0.0);
}

#[test]
fn a_hit_struck_while_its_track_was_muted_is_not_heard_when_the_track_is_unmuted() {
    let (mut p, track) = drums(&[hit(Pad::OpenHat, 0)]);
    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render(&mut processor, SECOND / 20);

    // The open hat would still be ringing, had it been struck.
    p.set_track_setting(track, TrackSetting::Muted(false)).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));

    assert_eq!(peak(&render(&mut processor, SECOND / 10)), 0.0);
}

#[test]
fn a_hit_already_past_is_not_struck_when_playback_starts_inside_its_note() {
    // A hit drawn a bar long: playback starts a beat into it.
    let (p, _) = drums(&[(Pad::ClosedHat, 0, 3_840)]);
    let (mut handle, mut processor) = engine_with(&p);

    handle.seek(SECOND as u64 / 2);
    handle.play();

    assert_eq!(peak(&render(&mut processor, SECOND / 2)), 0.0);
}

#[test]
fn an_edit_elsewhere_does_not_strike_a_hit_again() {
    let (mut p, track) = drums(&[(Pad::ClosedHat, 0, 3_840)]);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render(&mut processor, SECOND / 2);

    // A hit is added in the next bar, while the playhead is inside the first one's note.
    p.apply(Command::AddNote {
        track,
        pitch: Pad::Kick.pitch(),
        start_tick: 3_840,
        duration_ticks: SIXTEENTH,
        velocity: FULL,
    })
    .unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));

    assert_eq!(peak(&render(&mut processor, SECOND / 4)), 0.0);
}

#[test]
fn a_hit_rings_on_over_the_loops_end() {
    let loop_frames = 4 * SECOND;
    let (p, _) = drums(&[hit(Pad::OpenHat, LOOP_TICKS - SIXTEENTH)]);

    let heard = played(&p, loop_frames + SECOND / 10);

    // The first tenth of a second of the second time round: no hit starts there.
    assert!(peak(&heard[loop_frames..]) > 10.0 * INAUDIBLE);
}

#[test]
fn stopping_silences_the_kit_and_it_plays_the_same_the_next_time() {
    let (p, _) = drums(&[hit(Pad::OpenHat, 0), hit(Pad::Snare, SIXTEENTH)]);
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let first = render(&mut processor, SECOND / 4);

    handle.stop();
    render(&mut processor, SETTLE_FRAMES);
    assert_eq!(peak(&render(&mut processor, SETTLE_FRAMES)), 0.0);
    handle.play();
    // Past the start's fade-in, which the first time had too.
    let again = render(&mut processor, SECOND / 4);

    assert_eq!(first, again);
}

#[test]
fn a_deleted_drum_tracks_hit_dies_away_and_is_not_cut() {
    let (mut p, track) = drums(&[hit(Pad::OpenHat, 0)]);
    // Another track, so that the drums can be deleted.
    p.add_track("Synth");
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    render(&mut processor, SECOND / 20);

    p.apply(Command::RemoveTrack { track }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));

    assert!(peak(&render(&mut processor, SECOND / 20)) > 10.0 * INAUDIBLE);
}

#[test]
fn a_synth_track_beside_the_drums_plays_as_it_always_did() {
    let synth_alone = {
        let mut p = empty_project();
        let clip = p.add_clip(Clip::midi(LOOP_TICKS, vec![Note::new(69, 0, LOOP_TICKS, 100)]));
        let track = p.add_track("Synth");
        p.place_clip(track, clip, 0);
        p
    };
    let mut with_silent_drums = synth_alone.clone();
    add_drums(&mut with_silent_drums, "Drums", &[]);

    assert_eq!(played(&synth_alone, SECOND / 2), played(&with_silent_drums, SECOND / 2));
}

#[test]
fn a_pad_can_be_heard_by_itself_while_stopped() {
    let (p, _) = drums(&[]);
    let (mut handle, mut processor) = engine_with(&p);

    handle.audition(Pad::Snare, FULL);
    let heard = render(&mut processor, SECOND / 4);

    // As loud as the pad is in the music, with no fade-in: nothing is starting but the pad.
    let in_the_music = one(Pad::Snare);
    assert!(peak(&heard) > 0.9 * peak(&in_the_music), "{} against {}", peak(&heard), peak(&in_the_music));
    // And the transport has not moved.
    assert_eq!(handle.playhead_frame(), 0);
}

#[test]
fn a_pad_heard_by_itself_is_added_to_the_music_and_leaves_it_as_it_was() {
    let (p, _) = drums(&[hit(Pad::Kick, 0)]);
    let music = played(&p, SECOND / 2);

    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let before = render(&mut processor, SECOND / 4);
    handle.audition(Pad::OpenHat, FULL);
    let with_the_pad = render(&mut processor, SECOND / 4);

    assert_eq!(before, music[..SECOND / 4]);
    assert_ne!(with_the_pad, music[SECOND / 4..]);
    // Stopping the music does not cut the pad short, and it dies away.
    handle.stop();
    render(&mut processor, SETTLE_FRAMES);
    assert!(peak(&render(&mut processor, SECOND / 20)) > INAUDIBLE);
    render(&mut processor, 2 * SECOND);
    assert_eq!(peak(&render(&mut processor, SECOND / 10)), 0.0);
}

#[test]
fn a_muted_drum_tracks_pad_is_still_heard_by_itself() {
    let (mut p, track) = drums(&[]);
    p.set_track_setting(track, TrackSetting::Muted(true)).unwrap();
    let (mut handle, mut processor) = engine_with(&p);

    handle.audition(Pad::Kick, FULL);

    assert!(peak(&render(&mut processor, SECOND / 4)) > 0.1);
}

#[test]
fn a_ringing_hit_keeps_its_tracks_level_when_a_track_before_it_is_removed() {
    let with_an_empty_track_first = || {
        let mut p = empty_project();
        let empty = add_drums(&mut p, "Empty", &[]);
        add_drums(&mut p, "Drums", &[hit(Pad::OpenHat, 0)]);
        (p, empty)
    };
    let (mut p, empty) = with_an_empty_track_first();
    let (mut handle, mut processor) = engine_with(&p);
    handle.play();
    let (unchanged, _) = with_an_empty_track_first();
    let (mut reloaded, mut played_unchanged) = engine_with(&unchanged);
    reloaded.play();
    assert_eq!(render(&mut processor, SECOND / 50), render(&mut played_unchanged, SECOND / 50));

    p.apply(Command::RemoveTrack { track: empty }).unwrap();
    handle.load(Sequence::from_project(&p, SAMPLE_RATE));
    reloaded.load(Sequence::from_project(&unchanged, SAMPLE_RATE));
    let ringing_on = render(&mut processor, SECOND / 10);

    assert!(peak(&ringing_on) > 10.0 * INAUDIBLE);
    assert_eq!(ringing_on, render(&mut played_unchanged, SECOND / 10));
}
