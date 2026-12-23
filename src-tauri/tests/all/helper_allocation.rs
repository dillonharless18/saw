use std::fs;
use std::path::Path;

use saw_core::{Note, PluginRef};
use saw_engine::{AudioProcessor, Sequence, create_engine};

use saw_engine::Stereo;

use saw_lib::plugin_helpers::{HelperStart, PLUGINS_START_WITHIN};
use saw_plugin_host::{Deadline, TurnAt};
use saw_plugin_host::link::MOST_FRAMES;

use crate::common::{A4, BEAT, BLOCK_FRAMES, C5, FAKE_TONE, LONG_ENOUGH_FOR_A_BUSY_MACHINE, LOUD, SAMPLE_RATE, TWO_CHANNELS, a_ramp_apart_on_each_side, an_effect_in_a_helper, an_effect_in_a_helper_loaded_with, first_sounding, in_a_helper, project_playing, the_fake_helper};
use crate::counting::allocations_and_frees_while;

const BLOCKS: usize = 40;
const RUNS_THROUGH_THE_EFFECT: usize = 40;
const A_SECOND_IN: u64 = SAMPLE_RATE as u64;
const WHAT_THE_AUDIO_THREAD_RUNS: [&str; 3] = ["../crates/saw-plugin-host/src/link/asker.rs", "src/plugin_helper.rs", "src/plugin_knob_turns.rs"];
const WHAT_BOTH_SIDES_RUN: [&str; 2] = ["../crates/saw-plugin-host/src/link/region.rs", "../crates/saw-plugin-host/src/host_time.rs"];
const WHAT_A_PLUGIN_ASKS_ON_ITS_AUDIO_THREAD: [&str; 1] = ["../crates/saw-plugin-host/src/audio_unit/host_time.rs"];
const WHAT_THE_HELPER_ADDS_TO_A_RUN_FOR_TURNS: [&str; 2] = ["../crates/saw-plugin-host/src/link/answerer.rs", "../crates/saw-plugin-host/src/audio_unit/scheduling.rs"];
const TURNS_A_RUN: usize = 64;
const WAYS_TO_TAKE_A_LOCK: [&str; 4] = ["Mutex", "RwLock", "Condvar", ".lock("];
const WAYS_TO_WAIT_FOR_THE_HELPER: [&str; 2] = ["sleep_until_woken", "thread::sleep"];
const A_FORMATS_WORDS: [&str; 6] = ["AudioUnit", "Audio Unit", "audio_unit", "au:", "objc2", "AudioToolbox"];

fn processed(processor: &mut AudioProcessor, buffer: &mut [f32]) -> usize {
    allocations_and_frees_while(|| (0..BLOCKS).for_each(|_| processor.process(buffer, TWO_CHANNELS)))
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_while_the_helper_plays_through_play_load_seek_and_stop() {
    let (project, track) = project_playing(vec![Note::new(A4, 0, BEAT, LOUD), Note::new(C5, BEAT, BEAT, LOUD)]);
    let (_helper, instrument) = in_a_helper(FAKE_TONE);
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = vec![0.0; BLOCK_FRAMES * TWO_CHANNELS];

    handle.play_through(track, Box::new(instrument));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "the instrument taken in");
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");
    let frames: Vec<Stereo> = buffer.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect();
    assert!(first_sounding(&frames).is_some(), "the helper answered while counted");
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");
    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");
    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn the_audio_thread_neither_allocates_nor_frees_while_a_track_plays_through_an_effect_in_a_helper_through_play_load_seek_and_stop() {
    let (project, track) = project_playing(vec![Note::new(A4, 0, BEAT, LOUD), Note::new(C5, BEAT, BEAT, LOUD)]);
    let start = HelperStart { program: the_fake_helper().to_path_buf(), sample_rate: SAMPLE_RATE, deadline: Deadline::Fixed(LONG_ENOUGH_FOR_A_BUSY_MACHINE), starts_within: PLUGINS_START_WITHIN };
    let (_helper, effect) = start.started_effect(&PluginRef { id: "fake:quieter".to_string(), state: Vec::new() }).expect("the effect starts");
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut buffer = vec![0.0; BLOCK_FRAMES * TWO_CHANNELS];

    handle.put_effects_on(track, vec![Box::new(effect)]);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "the effect taken in");
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    handle.play();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "play");
    let frames: Vec<Stereo> = buffer.chunks(TWO_CHANNELS).map(|frame| Stereo { left: frame[0], right: frame[1] }).collect();
    assert!(first_sounding(&frames).is_some(), "the helper answered while counted");
    handle.load(Sequence::from_project(&project, SAMPLE_RATE));
    assert_eq!(processed(&mut processor, &mut buffer), 0, "load");
    handle.seek(A_SECOND_IN);
    assert_eq!(processed(&mut processor, &mut buffer), 0, "seek");
    handle.stop();
    assert_eq!(processed(&mut processor, &mut buffer), 0, "stop");
}

#[test]
fn asking_the_helper_to_work_the_audio_in_of_a_run_neither_allocates_nor_frees_on_the_asking_thread() {
    let (_helper, mut asker) = an_effect_in_a_helper();
    let mut heard = 0.0;
    let counted = allocations_and_frees_while(|| {
        for _ in 0..RUNS_THROUGH_THE_EFFECT {
            let answer = asker.ask_through(a_ramp_apart_on_each_side(MOST_FRAMES), LONG_ENOUGH_FOR_A_BUSY_MACHINE).expect("an answer in time");
            heard += answer.frames().map(|frame| frame.left).sum::<f32>();
        }
    });
    assert_eq!(counted, 0);
    assert!(heard > 0.0, "the helper answered while counted");
}

#[test]
fn handing_the_helper_a_runs_knob_turns_neither_allocates_nor_frees_on_the_asking_thread() {
    let (_helper, mut asker) = an_effect_in_a_helper_loaded_with("fake:swept");
    let mut heard = 0.0;
    let counted = allocations_and_frees_while(|| {
        for run in 0..RUNS_THROUGH_THE_EFFECT {
            for turn in 0..TURNS_A_RUN {
                asker.turn(TurnAt { frame: (turn * 8) as u32, control: (turn % 2) as u32, value: run as f32 });
            }
            let answer = asker.ask_through(a_ramp_apart_on_each_side(MOST_FRAMES), LONG_ENOUGH_FOR_A_BUSY_MACHINE).expect("an answer in time");
            heard += answer.frames().map(|frame| frame.left).sum::<f32>();
        }
    });
    assert_eq!(counted, 0);
    assert!(heard > 0.0, "the helper answered while counted");
}

fn source(file: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).expect("readable source")
}

fn holds_none_of(file: &str, words: &[&str]) {
    let text = source(file);
    for word in words {
        assert!(!text.contains(word), "{file} holds {word:?}");
    }
}

#[test]
fn nothing_the_audio_thread_runs_for_the_helper_takes_a_lock_or_waits_but_for_the_answer() {
    for file in WHAT_THE_AUDIO_THREAD_RUNS {
        holds_none_of(file, &WAYS_TO_TAKE_A_LOCK);
        holds_none_of(file, &WAYS_TO_WAIT_FOR_THE_HELPER);
    }
    for file in WHAT_BOTH_SIDES_RUN {
        holds_none_of(file, &WAYS_TO_TAKE_A_LOCK);
    }
}

#[test]
fn what_the_helper_reads_and_schedules_of_a_runs_turns_takes_no_lock() {
    for file in WHAT_THE_HELPER_ADDS_TO_A_RUN_FOR_TURNS {
        holds_none_of(file, &WAYS_TO_TAKE_A_LOCK);
    }
}

#[test]
fn the_clock_a_plugin_asks_the_time_of_takes_no_lock() {
    for file in WHAT_A_PLUGIN_ASKS_ON_ITS_AUDIO_THREAD {
        holds_none_of(file, &WAYS_TO_TAKE_A_LOCK);
    }
}

#[test]
fn the_engines_side_of_the_helper_names_no_plugin_format() {
    holds_none_of("src/plugin_helper.rs", &A_FORMATS_WORDS);
}
