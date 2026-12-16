use std::{panic, thread};
use std::time::{Duration, Instant};

use saw_core::{Clip, Note, PluginRef, Project, Sound, TrackId};
use saw_engine::{AT_THE_RUNS_START, AudioProcessor, Effect, EngineHandle, Instrument, NoteEvent, ScaledAndRaised, Sequence, Stereo, create_engine};
use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN};
use saw_plugin_host::{Deadline, SHARE_OF_A_CALLBACK, Setup, TimeConstraint, this_thread_is_kept_to_time, this_thread_kept_to, time_constraint_of};
use saw_plugin_host::fake::SLOW_RENDER_SHARE_OF_A_RUN;
use saw_plugin_host::link::Helper;

use crate::common::{A4, BEAT, BLOCK_FRAMES, FAKE_TONE, FRAMES_A_BEAT, LOUD, SAMPLE_RATE, TWO_BARS, TWO_CHANNELS, first_sounding, in_a_helper_with, played_back, project_playing, the_fake_helper, the_fake_tone_in_this_process};

const SLOW_PLUGIN: &str = "fake:slow";
const SLOW_EFFECT: &str = "fake:slow-through";
const SLOW_TRACKS: usize = 3;
const CALLBACKS: usize = 40;
const TRIES_ON_A_BUSY_MACHINE: usize = 3;
const EVERY_TRACK_SOUNDING_WITHIN: f32 = 0.99;

fn a_run() -> Duration {
    Duration::from_secs_f64(BLOCK_FRAMES as f64 / f64::from(SAMPLE_RATE))
}

fn the_audio_threads_time() -> TimeConstraint {
    time_constraint_of(Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: BLOCK_FRAMES })
}

fn as_the_audio_thread<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        scope
            .spawn(|| {
                this_thread_kept_to(the_audio_threads_time()).expect("macOS refused to keep the test's audio thread to real time");
                let done = work();
                assert!(this_thread_is_kept_to_time(), "macOS stopped keeping the test's audio thread to real time");
                done
            })
            .join()
            .unwrap_or_else(|panicked| panic::resume_unwind(panicked))
    })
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

    let (times, heard) = as_the_audio_thread(|| {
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
        (times, heard)
    });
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

    let took = as_the_audio_thread(|| {
        let started = Instant::now();
        for (_helper, instrument) in &mut slow {
            instrument.hear(AT_THE_RUNS_START, NoteEvent::On { pitch: A4, velocity: LOUD });
            instrument.will_process(BLOCK_FRAMES);
        }
        for ((_helper, instrument), block) in slow.iter_mut().zip(&mut blocks) {
            instrument.process(block);
        }
        started.elapsed()
    });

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

fn callbacks_in_which_a_track_was_silent(handle: &mut EngineHandle, processor: &mut AudioProcessor, tracks: &[TrackId]) -> usize {
    as_the_audio_thread(move || {
        let mut block = [0.0; BLOCK_FRAMES * TWO_CHANNELS];
        (0..CALLBACKS)
            .filter(|_| {
                processor.process(&mut block, TWO_CHANNELS);
                let levels = handle.take_levels();
                let peak_of = |track: TrackId| levels.iter().filter(|level| level.track == track).fold(0.0_f32, |loudest, level| loudest.max(level.peak));
                tracks.iter().any(|&track| peak_of(track) == 0.0)
            })
            .count()
    })
}

fn every_track_at_its_loudest_through_the_engines_own_pass_through(project: &Project, tracks: &[TrackId]) -> f32 {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    for &track in tracks {
        handle.put_effects_on(track, vec![Box::new(ScaledAndRaised { scaled_by: 1.0, then_raised_by: 0.0 })]);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    loudest_of_the_callbacks(&mut processor)
}

fn loudest_of_the_callbacks(processor: &mut AudioProcessor) -> f32 {
    as_the_audio_thread(|| {
        let mut block = [0.0; BLOCK_FRAMES * TWO_CHANNELS];
        (0..CALLBACKS).fold(0.0_f32, |loudest, _| {
            processor.process(&mut block, TWO_CHANNELS);
            block.iter().fold(loudest, |loudest, sample| loudest.max(sample.abs()))
        })
    })
}

fn with_a_slow_effect_on_every_track(project: &Project, tracks: &[TrackId]) -> (EngineHandle, AudioProcessor, Vec<Helper>) {
    let (mut handle, processor) = create_engine(SAMPLE_RATE);
    let mut helpers = Vec::new();
    for &track in tracks {
        let (helper, effect) = a_slow_effect();
        handle.put_effects_on(track, vec![effect]);
        helpers.push(helper);
    }
    handle.load(Sequence::from_project(project, SAMPLE_RATE));
    handle.play();
    (handle, processor, helpers)
}

fn callbacks_with_a_track_silent_behind_a_slow_effect_on_every_track() -> usize {
    let (project, tracks) = three_tracks_playing_a4();
    let (mut handle, mut processor, _helpers) = with_a_slow_effect_on_every_track(&project, &tracks);
    callbacks_in_which_a_track_was_silent(&mut handle, &mut processor, &tracks)
}

#[test]
fn slow_plugin_effects_on_several_tracks_render_side_by_side_so_every_track_sounds_in_every_callback() {
    assert!(SLOW_RENDER_SHARE_OF_A_RUN * SLOW_TRACKS as f64 > 1.0, "the slow effects together take longer than a run");

    let silent = (0..TRIES_ON_A_BUSY_MACHINE).map(|_| callbacks_with_a_track_silent_behind_a_slow_effect_on_every_track()).min().unwrap_or(CALLBACKS);

    assert_eq!(silent, 0, "a track was silent in {silent} of {CALLBACKS} callbacks");
}

fn the_mix_through_a_slow_effect_on_every_track_at_its_loudest() -> f32 {
    let (project, tracks) = three_tracks_playing_a4();
    let (_handle, mut processor, _helpers) = with_a_slow_effect_on_every_track(&project, &tracks);
    loudest_of_the_callbacks(&mut processor)
}

#[test]
fn slow_plugin_effects_on_several_tracks_pass_the_mix_through_as_the_engines_own_pass_through_does() {
    let (project, tracks) = three_tracks_playing_a4();
    let through_the_engine = every_track_at_its_loudest_through_the_engines_own_pass_through(&project, &tracks);

    let loudest = (0..TRIES_ON_A_BUSY_MACHINE).map(|_| the_mix_through_a_slow_effect_on_every_track_at_its_loudest()).fold(0.0_f32, f32::max);

    assert!((loudest - through_the_engine).abs() <= through_the_engine * (1.0 - EVERY_TRACK_SOUNDING_WITHIN), "the mix peaked at {loudest}, not {through_the_engine}");
}

fn slow_effects_told_their_run_ahead() -> Duration {
    let mut slow: Vec<_> = (0..SLOW_TRACKS).map(|_| a_slow_effect()).collect();
    let sounding = [Stereo { left: 0.5, right: -0.25 }; BLOCK_FRAMES];
    let mut blocks = vec![sounding; SLOW_TRACKS];

    let took = as_the_audio_thread(|| {
        let started = Instant::now();
        for ((_helper, effect), block) in slow.iter_mut().zip(&blocks) {
            effect.will_process(block);
        }
        for ((_helper, effect), block) in slow.iter_mut().zip(&mut blocks) {
            effect.process(block);
        }
        started.elapsed()
    });

    if blocks.iter().all(|block| *block == sounding) { took } else { Duration::MAX }
}

#[test]
fn slow_effects_told_their_run_ahead_render_it_side_by_side_and_all_pass_it_through() {
    let took = the_quickest_of_the_tries(slow_effects_told_their_run_ahead);

    assert!(took < a_run(), "the slow effects took {took:?} of a {:?} run, or one did not answer in time", a_run());
}

fn callbacks_with_the_slow_effects_track_silent_beside_a_slow_plugin_instrument(instrument_plays: Vec<Note>) -> usize {
    let (mut project, instrument_track) = project_playing(instrument_plays);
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
    callbacks_in_which_a_track_was_silent(&mut handle, &mut processor, &[instrument_track, effect_track])
}

#[test]
fn a_slow_effect_beside_a_slow_plugin_instrument_on_another_track_renders_with_it_so_both_tracks_sound_in_every_callback() {
    const { assert!(SLOW_RENDER_SHARE_OF_A_RUN * 2.0 > SHARE_OF_A_CALLBACK, "the slow instrument and effect together take more than the callback's share") };

    let silent = (0..TRIES_ON_A_BUSY_MACHINE).map(|_| callbacks_with_the_slow_effects_track_silent_beside_a_slow_plugin_instrument(vec![Note::new(A4, 0, BEAT, LOUD)])).min().unwrap_or(CALLBACKS);

    assert_eq!(silent, 0, "a track was silent in {silent} of {CALLBACKS} callbacks");
}

const TICKS_A_NOTE_APART: u64 = 41;
const TICKS_INTO_THE_FIRST_CALLBACK_BEFORE_A_NOTE_STARTS: u64 = 19;
const TICKS_A_NOTE_HELD: u64 = 200;
const PITCHES_TAKEN_IN_TURN: u8 = 12;

fn notes_starting_late_in_most_callbacks() -> Vec<Note> {
    (0..TWO_BARS / TICKS_A_NOTE_APART)
        .map(|nth| Note::new(A4 + u8::try_from(nth % u64::from(PITCHES_TAKEN_IN_TURN)).expect("fewer than 256 pitches"), nth * TICKS_A_NOTE_APART + TICKS_INTO_THE_FIRST_CALLBACK_BEFORE_A_NOTE_STARTS, TICKS_A_NOTE_HELD, LOUD))
        .collect()
}

fn frames_into_its_callback(tick: u64) -> usize {
    let frames = u128::from(tick) * FRAMES_A_BEAT as u128 / u128::from(BEAT);
    usize::try_from(frames % BLOCK_FRAMES as u128).expect("within a callback")
}

#[test]
fn a_slow_effect_beside_a_slow_plugin_instrument_whose_notes_start_late_in_callbacks_still_renders_with_it_so_both_tracks_sound_in_every_callback() {
    let notes = notes_starting_late_in_most_callbacks();
    let starting_late = notes.iter().take(CALLBACKS / 2).filter(|note| frames_into_its_callback(note.start_tick) > BLOCK_FRAMES * 7 / 8).count();
    assert_eq!(starting_late, CALLBACKS / 2, "a note starts in the last eighth of every other callback");
    assert!(PITCHES_TAKEN_IN_TURN as u64 * TICKS_A_NOTE_APART > TICKS_A_NOTE_HELD, "each pitch ends before it starts again");

    let silent = (0..TRIES_ON_A_BUSY_MACHINE).map(|_| callbacks_with_the_slow_effects_track_silent_beside_a_slow_plugin_instrument(notes.clone())).min().unwrap_or(CALLBACKS);

    assert_eq!(silent, 0, "a track was silent in {silent} of {CALLBACKS} callbacks");
}

const STAGGERED_INSTRUMENTS: usize = 20;
const TICKS_BETWEEN_AN_INSTRUMENTS_NOTES: u64 = 20;
const TICKS_EACH_INSTRUMENT_STARTS_AFTER_THE_LAST: u64 = 1;

fn notes_starting_after_the_last_instruments(nth_instrument: u64) -> Vec<Note> {
    (0..TWO_BARS / TICKS_BETWEEN_AN_INSTRUMENTS_NOTES - 1)
        .map(|nth| Note::new(A4, nth * TICKS_BETWEEN_AN_INSTRUMENTS_NOTES + nth_instrument * TICKS_EACH_INSTRUMENT_STARTS_AFTER_THE_LAST, TICKS_BETWEEN_AN_INSTRUMENTS_NOTES / 2, LOUD))
        .collect()
}

struct Timed {
    silent: usize,
    median: Duration,
}

fn many_instruments_with_staggered_notes_beside_a_slow_effect() -> Timed {
    let (mut project, effect_track) = project_playing(vec![Note::new(A4, 0, TWO_BARS, LOUD)]);
    let instrument_tracks: Vec<_> = (0..STAGGERED_INSTRUMENTS as u64)
        .map(|nth| {
            let track = project.add_track_playing("Staggered", Sound::Synth);
            let clip = project.add_clip(Clip::midi(TWO_BARS, notes_starting_after_the_last_instruments(nth)));
            project.place_clip(track, clip, 0);
            track
        })
        .collect();
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let _instrument_helpers: Vec<_> = instrument_tracks
        .iter()
        .map(|&track| {
            let (helper, instrument) = in_a_helper_with(FAKE_TONE, Deadline::SharedInEachCallback);
            handle.play_through(track, Box::new(instrument));
            helper
        })
        .collect();
    let (_effect_helper, effect) = a_slow_effect();
    handle.put_effects_on(effect_track, vec![effect]);
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();
    let tracks: Vec<_> = std::iter::once(effect_track).chain(instrument_tracks).collect();
    as_the_audio_thread(move || {
        let mut block = [0.0; BLOCK_FRAMES * TWO_CHANNELS];
        let (mut silent, mut times) = (0, Vec::with_capacity(CALLBACKS));
        for _ in 0..CALLBACKS {
            let started = Instant::now();
            processor.process(&mut block, TWO_CHANNELS);
            times.push(started.elapsed());
            let levels = handle.take_levels();
            let peak_of = |track: TrackId| levels.iter().filter(|level| level.track == track).fold(0.0_f32, |loudest, level| loudest.max(level.peak));
            silent += usize::from(tracks.iter().any(|&track| peak_of(track) == 0.0));
        }
        Timed { silent, median: median(times) }
    })
}

#[test]
fn many_plugin_instruments_whose_notes_start_on_different_frames_beside_a_slow_effect_keep_every_track_sounding_in_every_callback() {
    let frames_a_tick = FRAMES_A_BEAT as u64 / BEAT;
    assert!(STAGGERED_INSTRUMENTS as u64 * TICKS_EACH_INSTRUMENT_STARTS_AFTER_THE_LAST * frames_a_tick <= BLOCK_FRAMES as u64, "every instrument's note starts inside one callback");

    let tries: Vec<Timed> = (0..TRIES_ON_A_BUSY_MACHINE).map(|_| many_instruments_with_staggered_notes_beside_a_slow_effect()).collect();
    let silent = tries.iter().map(|tried| tried.silent).min().unwrap_or(CALLBACKS);
    let quickest = tries.iter().map(|tried| tried.median).min().unwrap_or(Duration::MAX);
    eprintln!("{STAGGERED_INSTRUMENTS} staggered instruments beside a slow effect: silent in {silent} of {CALLBACKS} callbacks, median callback {quickest:?}");

    assert_eq!(silent, 0, "a track was silent in {silent} of {CALLBACKS} callbacks");
    assert!(quickest < a_run(), "a callback took {quickest:?} of a {:?} run", a_run());
}
