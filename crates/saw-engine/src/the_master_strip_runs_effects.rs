use saw_core::{Automated, Command, CurveEdit, MASTER_AT_REST, Pad, Project, Sound, TrackId, level_of_the_master};

use crate::each_track_on_its_own_strip::{
    A_QUARTER_SECOND, C4, HALF_A_SECOND, HEARD, LOUD, ROUNDING, SAMPLE_RATE, apart, looping_two_bars, on_two_channels, peak, sequence_of, two_tracks,
};
use crate::effect::{Effect, HeardLater, ScaledAndRaised};
use crate::stereo::Stereo;
use crate::{AudioProcessor, CHAINS_AT_ONCE, EngineHandle, FADE_SECONDS, KeyEvent, Metronome, Moment, OutputTimestamp, WhenHeard, create_engine};

const HALVED: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.5, then_raised_by: 0.0 };
const ONLY_A_QUARTER: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.0, then_raised_by: 0.25 };
const ONLY_EIGHT_TIMES_FULL_SCALE: ScaledAndRaised = ScaledAndRaised { scaled_by: 0.0, then_raised_by: 8.0 };
const HALF_WAY: u8 = 50;
const HALF_WAY_LEVEL: f32 = 0.25;
const FULL_SCALE: f32 = 1.0;
const A_FADE: usize = (FADE_SECONDS * SAMPLE_RATE as f32) as usize;
const NONE: &[ScaledAndRaised] = &[];
const A_LOOKAHEAD: usize = 2_000;
const A_CALL: usize = 512;
const CHANNELS: usize = 2;
const NOW: Moment = Moment::from_nanos(1_000_000_000);
const THE_LOOPS_TICKS: u64 = 7_680;
const THE_LOOPS_FRAMES: usize = 4 * SAMPLE_RATE as usize;
const NEARLY_AT_REST_PERCENT: f32 = 90.0;

fn chain(effects: &[ScaledAndRaised]) -> Vec<Box<dyn Effect>> {
    effects.iter().map(|&effect| Box::new(effect) as Box<dyn Effect>).collect()
}

fn with_the_master_at(mut p: Project, percent: u8) -> Project {
    p.apply(Command::SetMasterVolume { percent }).unwrap();
    p
}

fn engine_through_the_master(p: &Project, effects: &[ScaledAndRaised], then: impl FnOnce(&mut EngineHandle)) -> (EngineHandle, AudioProcessor) {
    engine_through_the_master_chain(p, chain(effects), then)
}

fn engine_through_the_master_chain(p: &Project, effects: Vec<Box<dyn Effect>>, then: impl FnOnce(&mut EngineHandle)) -> (EngineHandle, AudioProcessor) {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.put_switched_effects_on_master(effects, &[]);
    handle.load(sequence_of(p));
    then(&mut handle);
    processor.apply_pending_commands();
    (handle, processor)
}

fn played_through_the_master(p: &Project, effects: &[ScaledAndRaised]) -> (EngineHandle, AudioProcessor) {
    engine_through_the_master(p, effects, |handle| {
        handle.play();
    })
}

fn heard(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    on_two_channels(processor, frames)
}

fn assert_halved(heard: &[Stereo], dry: &[Stereo]) {
    assert!(peak(dry.iter().copied()) > HEARD, "the dry mix is heard");
    for (at, (heard, dry)) in heard.iter().zip(dry).enumerate() {
        assert!(apart(*heard, *dry * 0.5) < ROUNDING, "frame {at}: {heard:?} against half of {dry:?}");
    }
}

fn largest_step(heard: &[Stereo]) -> f32 {
    heard.windows(2).map(|two| apart(two[0], two[1])).fold(0.0, f32::max)
}

#[test]
fn a_master_effect_is_heard_on_the_whole_mix() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);

    let dry = heard(&mut played_through_the_master(&p, NONE).1, HALF_A_SECOND);
    let through_it = heard(&mut played_through_the_master(&p, &[HALVED]).1, HALF_A_SECOND);

    assert_halved(&through_it, &dry);
}

#[test]
fn the_master_effects_come_before_the_master_fader() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let (_, mut processor) = played_through_the_master(&with_the_master_at(p, HALF_WAY), &[ONLY_A_QUARTER]);

    let settled = heard(&mut processor, HALF_A_SECOND).split_off(A_QUARTER_SECOND);

    let the_effect_turned_down = Stereo::centred(0.25 * HALF_WAY_LEVEL);
    assert!(settled.iter().all(|&out| apart(out, the_effect_turned_down) < ROUNDING), "{:?}", &settled[..4]);
}

#[test]
fn the_master_meter_reads_after_the_effects_and_the_fader_and_what_is_heard_is_then_held_within_full_scale() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let (handle, mut processor) = played_through_the_master(&with_the_master_at(p, HALF_WAY), &[ONLY_EIGHT_TIMES_FULL_SCALE]);
    heard(&mut processor, A_QUARTER_SECOND);
    handle.take_master_level();

    let out = heard(&mut processor, A_QUARTER_SECOND);
    let metered = handle.take_master_level();

    let past_the_fader = 8.0 * HALF_WAY_LEVEL;
    assert!((metered.left - past_the_fader).abs() < ROUNDING && (metered.right - past_the_fader).abs() < ROUNDING, "{metered:?}");
    assert!(peak(out.iter().copied()) <= FULL_SCALE, "the limiter holds what is heard within full scale");
    assert!(out.iter().all(|out| (out.left - FULL_SCALE).abs() < 1e-3), "{:?}", &out[..4]);
}

#[test]
fn a_pad_preview_passes_through_the_master_effects() {
    let (mut handle, mut processor) = engine_through_the_master(&looping_two_bars(), &[HALVED], |_| {});
    handle.audition(Pad::Snare, LOUD);
    processor.apply_pending_commands();

    let mut previews = Vec::new();
    for at in 0..A_QUARTER_SECOND {
        let out = processor.next_frame();
        let preview = processor.auditioned_strips.mixed();
        assert!(apart(out, preview * 0.5) < ROUNDING, "frame {at}");
        previews.push(preview);
    }
    assert!(peak(previews.into_iter()) > HEARD, "the preview is heard");
}

fn a_key_played_while_stopped(effects: &[ScaledAndRaised]) -> Vec<Stereo> {
    let mut p = looping_two_bars();
    let track = p.add_track_playing("Keys", Sound::Synth);
    let (mut handle, mut processor) = engine_through_the_master(&p, effects, |_| {});
    let mut keys = handle.take_live_keys().expect("the live keys are handed out once");
    keys.key(track, KeyEvent::Down { pitch: C4, velocity: LOUD });
    processor.apply_pending_commands();
    heard(&mut processor, A_QUARTER_SECOND)
}

#[test]
fn a_key_played_passes_through_the_master_effects() {
    assert_halved(&a_key_played_while_stopped(&[HALVED]), &a_key_played_while_stopped(NONE));
}

fn the_click_of_the_first_beat(effects: &[ScaledAndRaised]) -> Vec<Stereo> {
    let (_, mut processor) = engine_through_the_master(&looping_two_bars(), effects, |handle| {
        handle.metronome(Metronome::On);
        handle.play();
    });
    heard(&mut processor, A_QUARTER_SECOND)
}

#[test]
fn the_click_passes_through_the_master_effects() {
    assert_halved(&the_click_of_the_first_beat(&[HALVED]), &the_click_of_the_first_beat(NONE));
}

#[test]
fn a_master_effect_switched_off_fades_out_with_no_jump_and_leaves_the_master_dry() {
    let (mut handle, mut processor) = engine_through_the_master(&looping_two_bars(), &[ONLY_A_QUARTER], |_| {});
    let before = heard(&mut processor, A_FADE);
    assert!(before.iter().all(|&out| apart(out, Stereo::centred(0.25)) < ROUNDING), "the effect is heard over silence");

    handle.switch_master_effect(0, false);
    processor.apply_pending_commands();
    let after = heard(&mut processor, 3 * A_FADE);

    assert!(largest_step(&after) <= 0.25 / A_FADE as f32 + ROUNDING, "{}", largest_step(&after));
    assert!(after[A_FADE + 1..].iter().all(|&out| out == Stereo::SILENCE), "dry once faded");
}

#[test]
fn the_master_effects_are_heard_with_every_place_for_a_tracks_effects_taken() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let dry = heard(&mut played_through_the_master(&p, NONE).1, HALF_A_SECOND);

    let (mut handle, mut processor) = engine_through_the_master(&p, NONE, |handle| {
        handle.play();
    });
    for track in 0..=CHAINS_AT_ONCE as u32 {
        handle.put_effects_on(TrackId(u32::MAX - track), chain(&[HALVED]));
        processor.apply_pending_commands();
    }
    handle.put_switched_effects_on_master(chain(&[HALVED]), &[]);
    processor.apply_pending_commands();

    assert_halved(&heard(&mut processor, HALF_A_SECOND), &dry);
}

#[test]
fn taking_the_master_effects_off_leaves_the_mix_as_it_was() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let dry = heard(&mut played_through_the_master(&p, NONE).1, HALF_A_SECOND);

    let (_, mut processor) = engine_through_the_master(&p, &[HALVED], |handle| {
        handle.put_switched_effects_on_master(Vec::new(), &[]);
        handle.play();
    });

    assert_eq!(heard(&mut processor, HALF_A_SECOND), dry);
}

fn the_playhead_published_through_the_master(effects: Vec<Box<dyn Effect>>) -> Option<WhenHeard> {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let (handle, mut processor) = engine_through_the_master_chain(&p, effects, |handle| {
        handle.play();
    });
    processor.process_heard_at(&mut vec![0.0; A_CALL * CHANNELS], CHANNELS, OutputTimestamp { callback: NOW, playback: NOW });
    handle.when_heard()
}

#[test]
fn a_latent_master_effect_publishes_the_playhead_heard_that_much_later() {
    let dry = the_playhead_published_through_the_master(Vec::new());
    let latent = the_playhead_published_through_the_master(vec![Box::new(HeardLater::by(A_LOOKAHEAD))]);

    assert_eq!(dry, Some(WhenHeard { at: NOW, frame: 0, sample_rate: SAMPLE_RATE }));
    assert_eq!(latent, Some(WhenHeard { at: NOW.after_samples(A_LOOKAHEAD as u64, SAMPLE_RATE), frame: 0, sample_rate: SAMPLE_RATE }));
}

#[test]
fn a_latent_master_effect_put_on_in_the_callback_that_plays_through_it_publishes_the_playhead_heard_that_much_later() {
    let (p, _) = two_tracks(Sound::Synth, Sound::Strings);
    let (mut handle, mut processor) = played_through_the_master(&p, NONE);
    handle.put_switched_effects_on_master(vec![Box::new(HeardLater::by(A_LOOKAHEAD))], &[]);

    processor.process_heard_at(&mut vec![0.0; A_CALL * CHANNELS], CHANNELS, OutputTimestamp { callback: NOW, playback: NOW });

    assert_eq!(handle.when_heard().map(|heard| heard.at), Some(NOW.after_samples(A_LOOKAHEAD as u64, SAMPLE_RATE)));
}

fn the_master_turned_up_over_the_loop() -> Project {
    let mut p = looping_two_bars();
    for (tick, value) in [(0, 0.0), (THE_LOOPS_TICKS, f32::from(MASTER_AT_REST))] {
        p.apply(Command::EditCurve { of: Automated::MasterVolume, edit: CurveEdit::Add { tick, value } }).unwrap();
    }
    p
}

fn heard_call_by_call(frames: usize, mut call: impl FnMut(&mut [f32])) -> Vec<Stereo> {
    let mut out = vec![0.0; A_CALL * CHANNELS];
    let each_call = (0..frames.div_ceil(A_CALL)).flat_map(|_| {
        call(&mut out);
        out.chunks(CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect::<Vec<_>>()
    });
    each_call.take(frames).collect()
}

fn assert_the_loops_last_frames_are_heard_at_the_level_drawn_for_them(heard: &[Stereo]) {
    let nearly_at_rest = ONLY_A_QUARTER.then_raised_by * level_of_the_master(NEARLY_AT_REST_PERCENT);
    let quietest = heard[THE_LOOPS_FRAMES..].iter().map(|frame| frame.left).fold(f32::INFINITY, f32::min);
    assert!(quietest > nearly_at_rest, "the loop's last frames are heard at {quietest} at the quietest, under {nearly_at_rest}");
}

fn the_loop_played_behind_a_lookahead() -> AudioProcessor {
    the_loop_played_behind_a_lookahead_by_its_handle().1
}

fn the_loop_played_behind_a_lookahead_by_its_handle() -> (EngineHandle, AudioProcessor) {
    let a_quarter_behind_the_lookahead: Vec<Box<dyn Effect>> = vec![Box::new(HeardLater::by(A_LOOKAHEAD)), Box::new(ONLY_A_QUARTER)];
    engine_through_the_master_chain(&the_master_turned_up_over_the_loop(), a_quarter_behind_the_lookahead, |handle| {
        handle.play();
    })
}

#[test]
fn past_the_loops_end_a_latent_master_effect_hands_out_the_loops_last_frames_at_the_level_drawn_for_them() {
    let mut processor = the_loop_played_behind_a_lookahead();

    let heard = heard_call_by_call(THE_LOOPS_FRAMES + A_LOOKAHEAD, |out| processor.process_heard_at(out, CHANNELS, OutputTimestamp { callback: NOW, playback: NOW }));

    assert_the_loops_last_frames_are_heard_at_the_level_drawn_for_them(&heard);
}

#[test]
fn past_the_loops_end_a_latent_master_effect_hands_out_the_loops_last_frames_at_their_level_in_calls_told_no_output_time() {
    let mut processor = the_loop_played_behind_a_lookahead();

    let heard = heard_call_by_call(THE_LOOPS_FRAMES + A_LOOKAHEAD, |out| processor.process(out, CHANNELS));

    assert_the_loops_last_frames_are_heard_at_the_level_drawn_for_them(&heard);
}

#[test]
fn the_song_reloaded_just_past_the_loops_end_still_hands_out_the_loops_last_frames_at_their_level_behind_a_latent_master_effect() {
    let (mut handle, mut processor) = the_loop_played_behind_a_lookahead_by_its_handle();
    let mut calls = 0;

    let heard = heard_call_by_call(THE_LOOPS_FRAMES + A_LOOKAHEAD, |out| {
        if calls == THE_LOOPS_FRAMES / A_CALL + 1 {
            handle.load(sequence_of(&the_master_turned_up_over_the_loop()));
        }
        calls += 1;
        processor.process(out, CHANNELS);
    });

    assert_the_loops_last_frames_are_heard_at_the_level_drawn_for_them(&heard);
}
