use saw_plugin_host::audio_unit::{AudioUnitPlugin, Clock, callbacks_for};
use saw_plugin_host::host_time::{Asked, Song};
use saw_plugin_host::{Frame, Plugin, Setup};

use crate::common::{MOST_FRAMES_A_BLOCK, SAMPLE_RATE};

const SONG: Song = Song { tempo: 120.0, beats_a_bar: 4, sample_rate: 48_000 };
const NO_ERROR: i32 = 0;

fn clock() -> &'static Clock {
    Box::leak(Box::new(Clock::new(SONG)))
}

#[test]
fn the_clock_tells_the_beat_bar_and_transport_where_it_has_played_to_and_counts_each_ask() {
    let clock = clock();
    clock.play_from_the_start();
    clock.advance(120_000);
    let callbacks = callbacks_for(clock);
    let user_data = callbacks.hostUserData;
    let (mut beat, mut tempo) = (0.0, 0.0);
    assert_eq!(unsafe { callbacks.beatAndTempoProc.unwrap()(user_data, &mut beat, &mut tempo) }, NO_ERROR);
    assert_eq!((beat, tempo), (5.0, 120.0));
    let (mut to_next_beat, mut beats_a_bar, mut note_value, mut downbeat) = (9, 0.0, 0, 0.0);
    assert_eq!(unsafe { callbacks.musicalTimeLocationProc.unwrap()(user_data, &mut to_next_beat, &mut beats_a_bar, &mut note_value, &mut downbeat) }, NO_ERROR);
    assert_eq!((to_next_beat, beats_a_bar, note_value, downbeat), (0, 4.0, 4, 4.0));
    let (mut playing, mut changed, mut sample, mut cycling, mut start, mut end) = (0, 1, 0.0, 1, 1.0, 1.0);
    assert_eq!(unsafe { callbacks.transportStateProc.unwrap()(user_data, &mut playing, &mut changed, &mut sample, &mut cycling, &mut start, &mut end) }, NO_ERROR);
    assert_eq!((playing, changed, sample, cycling, start, end), (1, 1, 120_000.0, 0, 0.0, 0.0));
    let mut recording = 1;
    assert_eq!(unsafe { callbacks.transportStateProc2.unwrap()(user_data, &mut playing, &mut recording, &mut changed, &mut sample, &mut cycling, &mut start, &mut end) }, NO_ERROR);
    assert_eq!((recording, changed), (0, 0));
    assert_eq!(clock.asked(), Asked { beat_and_tempo: 1, musical_time: 1, transport: 1, transport_2: 1 });
}

#[test]
fn a_stopped_clock_stays_where_it_is_and_says_it_is_not_playing() {
    let clock = clock();
    clock.advance(48_000);
    let callbacks = callbacks_for(clock);
    let (mut playing, mut changed, mut sample, mut cycling, mut start, mut end) = (1, 0, 1.0, 0, 0.0, 0.0);
    unsafe { callbacks.transportStateProc.unwrap()(callbacks.hostUserData, &mut playing, &mut changed, &mut sample, &mut cycling, &mut start, &mut end) };
    assert_eq!((playing, sample), (0, 0.0));
}

#[test]
fn an_apple_instrument_takes_the_hosts_clock_and_asks_it_nothing() {
    let mut plugin = AudioUnitPlugin::load("aumu:dls :appl", Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }).unwrap();
    let clock = clock();
    plugin.tell_time(clock).unwrap();
    clock.play_from_the_start();
    let mut block = vec![Frame::SILENCE; MOST_FRAMES_A_BLOCK];
    plugin.render(&[], &mut block);
    assert_eq!(clock.asked(), Asked::default());
}
