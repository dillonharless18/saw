use std::time::{Duration, Instant};

use saw_core::{Clip, Note, PluginRef, Project, Sound, TrackId};
use saw_engine::{AudioProcessor, Effect, EngineHandle, Instrument, NoteEvent, Sequence, Stereo, create_engine};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN};
use saw_plugin_host::Deadline;
use saw_plugin_host::fake::SLOW_RENDER_SHARE_OF_A_RUN;
use saw_plugin_host::link::Helper;

use crate::common::{A4, BEAT, BLOCK_FRAMES, LOUD, SAMPLE_RATE, TWO_BARS, TWO_CHANNELS, first_sounding, in_a_helper_with, played_back, project_playing, the_fake_helper, the_fake_tone_in_this_process};

const SLOW_PLUGIN: &str = "fake:slow";
const SLOW_EFFECT: &str = "fake:slow-through";
const SLOW_TRACKS: usize = 3;
const CALLBACKS: usize = 40;
const TRIES_ON_A_BUSY_MACHINE: usize = 3;
const EVERY_TRACK_SOUNDING_WITHIN: f32 = 0.99;

fn a_run() -> Duration {
    Duration::from_secs_f64(BLOCK_FRAMES as f64 / f64::from(SAMPLE_RATE))
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

fn the_quickest_of_the_tries(try_once: impl Fn() -> Duration) -> Duration {
    (0..TRIES_ON_A_BUSY_MACHINE).map(|_| try_once()).min().unwrap_or(Duration::MAX)
}

fn three_tracks_playing_a4() -> (Project, Vec<TrackId>) {
    let (mut project, first) = project_playing(vec![Note::new(A4, 0, BEAT, LOUD)]);
    let clip = project.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4, 0, BEAT, LOUD)]));
    let others: Vec<_> = (1..SLOW_TRACKS).map(|_| project.add_track_playing("Slow", Sound::Synth)).collect();
    for &track in &others {
        project.place_clip(track, clip, 0);
    }
    (project, std::iter::once(first).chain(others).collect())
}

fn loudest(frames: &[Stereo]) -> f32 {
    frames.iter().fold(0.0, |loudest, frame| loudest.max(frame.left.abs()).max(frame.right.abs()))
}

fn every_track_in_this_process_at_its_loudest() -> f32 {
    let (project, tracks) = three_tracks_playing_a4();
    let through: Vec<(TrackId, Box<dyn Instrument>)> = tracks.into_iter().map(|track| (track, Box::new(the_fake_tone_in_this_process()) as Box<dyn Instrument>)).collect();
    loudest(&played_back(&project, through, CALLBACKS * BLOCK_FRAMES))
}

fn a_callback_with_slow_plugins_on_several_tracks(every_track_sounding: f32) -> Duration {
    let (project, tracks) = three_tracks_playing_a4();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let _helpers: Vec<_> = tracks
        .into_iter()
        .map(|track| {
            let (helper, instrument) = in_a_helper_with(SLOW_PLUGIN, Deadline::SharedInEachCallback);
            handle.play_through(track, Box::new(instrument) as Box<dyn Instrument>);
            helper
        })
        .collect();
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();

    let mut block = [0.0; BLOCK_FRAMES * TWO_CHANNELS];
    let mut heard = 0.0_f32;
    let times = (0..CALLBACKS)
        .map(|_| {
            let started = Instant::now();
            processor.process(&mut block, TWO_CHANNELS);
            let took = started.elapsed();
            heard = block.iter().fold(heard, |loudest, sample| loudest.max(sample.abs()));
            took
        })
        .collect();
    if heard < every_track_sounding * EVERY_TRACK_SOUNDING_WITHIN { Duration::MAX } else { median(times) }
}

#[test]
fn slow_plugins_on_several_tracks_share_the_callback_so_it_ends_in_time_and_every_track_sounds() {
    assert!(SLOW_RENDER_SHARE_OF_A_RUN * SLOW_TRACKS as f64 > 1.0, "the slow plugins together take longer than a run");
    let every_track_sounding = every_track_in_this_process_at_its_loudest();

    let took = the_quickest_of_the_tries(|| a_callback_with_slow_plugins_on_several_tracks(every_track_sounding));

    assert!(took < a_run(), "a callback took {took:?} of a {:?} run with {SLOW_TRACKS} slow helpers, or a track was not heard", a_run());
}

fn slow_plugins_told_their_run_ahead() -> Duration {
    let mut slow: Vec<_> = (0..SLOW_TRACKS).map(|_| in_a_helper_with(SLOW_PLUGIN, Deadline::SharedInEachCallback)).collect();
    let mut blocks = vec![[Stereo::SILENCE; BLOCK_FRAMES]; SLOW_TRACKS];

    let started = Instant::now();
    for (_helper, instrument) in &mut slow {
        instrument.hear(NoteEvent::On { pitch: A4, velocity: LOUD });
        instrument.will_process(BLOCK_FRAMES);
    }
    for ((_helper, instrument), block) in slow.iter_mut().zip(&mut blocks) {
        instrument.process(block);
    }
    let took = started.elapsed();

    if blocks.iter().all(|block| first_sounding(block).is_some()) { took } else { Duration::MAX }
}

#[test]
fn slow_plugins_told_their_run_ahead_render_it_side_by_side_and_all_sound() {
    let took = the_quickest_of_the_tries(slow_plugins_told_their_run_ahead);

    assert!(took < a_run(), "the slow plugins took {took:?} of a {:?} run, or one did not answer in time", a_run());
}

fn a_slow_effect() -> (Helper, Box<dyn Effect>) {
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::SharedInEachCallback, starts_within: PLUGINS_START_WITHIN };
    let (helper, effect) = start.started_effect(&PluginRef { id: SLOW_EFFECT.to_string(), state: Vec::new() }).expect("the helper starts and loads the effect");
    (helper, Box::new(effect))
}

fn callbacks_in_which_the_track_was_silent(handle: &mut EngineHandle, processor: &mut AudioProcessor, track: TrackId) -> usize {
    let mut block = [0.0; BLOCK_FRAMES * TWO_CHANNELS];
    (0..CALLBACKS)
        .filter(|_| {
            processor.process(&mut block, TWO_CHANNELS);
            let peak = handle.take_levels().iter().filter(|level| level.track == track).fold(0.0_f32, |loudest, level| loudest.max(level.peak));
            peak == 0.0
        })
        .count()
}

fn the_last_track_silent_with_a_slow_effect_on_every_track() -> usize {
    let (project, tracks) = three_tracks_playing_a4();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut helpers = Vec::new();
    for &track in &tracks {
        let (helper, effect) = a_slow_effect();
        handle.put_effects_on(track, vec![effect]);
        helpers.push(helper);
    }
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();
    callbacks_in_which_the_track_was_silent(&mut handle, &mut processor, tracks[SLOW_TRACKS - 1])
}

#[test]
fn slow_plugin_effects_on_several_tracks_render_side_by_side_so_the_last_track_sounds_in_every_callback() {
    assert!(SLOW_RENDER_SHARE_OF_A_RUN * SLOW_TRACKS as f64 > 1.0, "the slow effects together take longer than a run");

    let silent = (0..TRIES_ON_A_BUSY_MACHINE).map(|_| the_last_track_silent_with_a_slow_effect_on_every_track()).min().unwrap_or(CALLBACKS);

    assert_eq!(silent, 0, "the last track was silent in {silent} of {CALLBACKS} callbacks");
}

fn slow_effects_told_their_run_ahead() -> Duration {
    let mut slow: Vec<_> = (0..SLOW_TRACKS).map(|_| a_slow_effect()).collect();
    let sounding = [Stereo { left: 0.5, right: -0.25 }; BLOCK_FRAMES];
    let mut blocks = vec![sounding; SLOW_TRACKS];

    let started = Instant::now();
    for ((_helper, effect), block) in slow.iter_mut().zip(&blocks) {
        effect.will_process(block);
    }
    for ((_helper, effect), block) in slow.iter_mut().zip(&mut blocks) {
        effect.process(block);
    }
    let took = started.elapsed();

    if blocks.iter().all(|block| *block == sounding) { took } else { Duration::MAX }
}

#[test]
fn slow_effects_told_their_run_ahead_render_it_side_by_side_and_all_pass_it_through() {
    let took = the_quickest_of_the_tries(slow_effects_told_their_run_ahead);

    assert!(took < a_run(), "the slow effects took {took:?} of a {:?} run, or one did not answer in time", a_run());
}

#[test]
fn known_bug_134_a_slow_effect_after_a_slow_plugin_instrument_on_another_track_is_skipped_in_every_callback() {
    let (mut project, instrument_track) = project_playing(vec![Note::new(A4, 0, BEAT, LOUD)]);
    let clip = project.add_clip(Clip::midi(TWO_BARS, vec![Note::new(A4, 0, BEAT, LOUD)]));
    let effect_track = project.add_track_playing("Slow effect", Sound::Synth);
    project.place_clip(effect_track, clip, 0);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let (_instrument_helper, instrument) = in_a_helper_with(SLOW_PLUGIN, Deadline::SharedInEachCallback);
    handle.play_through(instrument_track, Box::new(instrument));
    let (_effect_helper, effect) = a_slow_effect();
    handle.put_effects_on(effect_track, vec![effect]);
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();

    let silent = callbacks_in_which_the_track_was_silent(&mut handle, &mut processor, effect_track);

    assert!(silent > CALLBACKS / 2, "the track behind the slow effect was silent in only {silent} of {CALLBACKS} callbacks");
}
