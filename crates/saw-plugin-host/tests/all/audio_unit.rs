use std::hint::black_box;
use std::thread;

use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
use saw_plugin_host::{Frame, Host, Plugin, Reply, Request, Setup};

use crate::common::mallocs::mallocs_and_frees_while;
use crate::common::{A4, BLOCK, MOST_FRAMES_A_BLOCK, SAMPLE_RATE, first_sounding, host_with, loaded_with, off, on, rendered};

const DLS_MUSIC_DEVICE: &str = "au:aumu:dls :appl";
const PEAK_LIMITER: &str = "aufx:lmtr:appl";
const LIMITER_ATTACK: u32 = 0;
const TEN_MILLISECONDS: f32 = 0.010;
const TWO_MILLISECONDS_AT_48_KHZ: u32 = 96;
const TEN_MILLISECONDS_AT_48_KHZ: u32 = 480;
const AUDIBLE: f32 = 0.001;
const NOTE_FRAME: u32 = 100;
const BLOCKS_TO_HEAR: usize = 8;

fn setup() -> Setup {
    Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }
}

fn dls() -> Host {
    loaded_with(audio_unit::FORMAT, DLS_MUSIC_DEVICE)
}

fn loudest(block: &[Frame]) -> f32 {
    block.iter().map(|frame| frame.left.abs().max(frame.right.abs())).fold(0.0, f32::max)
}

#[test]
fn dls_music_device_is_silent_without_a_note() {
    let mut host = dls();
    for _ in 0..BLOCKS_TO_HEAR {
        assert_eq!(first_sounding(&rendered(&mut host, &[])), None);
    }
}

#[test]
fn dls_music_device_sounds_a_note_from_its_frame() {
    let mut host = dls();
    let first = rendered(&mut host, &[on(NOTE_FRAME, A4)]);
    assert!(first[..NOTE_FRAME as usize].iter().all(|frame| *frame == Frame::SILENCE));
    let later: Vec<Frame> = (0..BLOCKS_TO_HEAR).flat_map(|_| rendered(&mut host, &[])).collect();
    assert!(loudest(&first).max(loudest(&later)) > AUDIBLE);
}

#[test]
fn dls_music_device_reports_its_latency_and_tail() {
    let Reply::Report { latency_frames, tail_frames } = dls().answer(Request::Report) else {
        panic!("a report");
    };
    let plugin = AudioUnitPlugin::load("aumu:dls :appl", setup()).expect("DLSMusicDevice loads");
    assert_eq!((latency_frames, tail_frames), (plugin.latency_frames(), plugin.tail_frames()));
}

#[test]
fn a_latency_is_read_again_after_a_change() {
    let mut limiter = AudioUnitPlugin::load(PEAK_LIMITER, setup()).expect("AUPeakLimiter loads");
    assert_eq!(limiter.latency_frames(), TWO_MILLISECONDS_AT_48_KHZ);
    limiter.set_parameter(LIMITER_ATTACK, TEN_MILLISECONDS).expect("the attack is set");
    assert_eq!(limiter.latency_frames(), TEN_MILLISECONDS_AT_48_KHZ);
}

#[test]
fn a_tail_is_read_through_the_host() {
    let Reply::Report { tail_frames, .. } = loaded_with(audio_unit::FORMAT, &format!("au:{PEAK_LIMITER}")).answer(Request::Report) else {
        panic!("a report");
    };
    assert!(tail_frames > 0);
}

#[test]
fn the_counter_sees_an_allocation_inside_a_system_library() {
    unsafe extern "C" {
        fn strdup(text: *const std::ffi::c_char) -> *mut std::ffi::c_char;
        fn free(pointer: *mut std::ffi::c_void);
    }
    let counted = mallocs_and_frees_while(|| unsafe { free(black_box(strdup(c"a word".as_ptr())).cast()) });
    assert_eq!(counted, 2);
}

#[test]
fn rendering_dls_music_device_allocates_nothing_on_a_fresh_thread() {
    let mut host = dls();
    let counted = thread::spawn(move || {
        let mut out = vec![Frame::SILENCE; BLOCK];
        let notes = [on(0, A4), on(10, A4 + 4), off(300, A4), off(BLOCK as u32 + 9, A4 + 4)];
        mallocs_and_frees_while(|| {
            host.render(&notes, &mut out).expect("a block within the most");
            for _ in 0..BLOCKS_TO_HEAR {
                host.render(&[], &mut out).expect("a block within the most");
            }
        })
    })
    .join()
    .expect("the render thread ends");
    assert_eq!(counted, 0);
}

#[test]
fn a_state_given_back_is_taken_and_reads_back_the_same() {
    let Reply::State { state } = dls().answer(Request::GetState) else {
        panic!("a state");
    };
    assert!(!state.is_empty());
    let mut other = dls();
    assert_eq!(other.answer(Request::SetState { state: state.clone() }), Reply::StateSet);
    assert_eq!(other.answer(Request::GetState), Reply::State { state });
}

#[test]
fn bytes_that_are_no_state_are_refused() {
    let Reply::Refused { reason } = dls().answer(Request::SetState { state: b"not a state".to_vec() }) else {
        panic!("a refusal");
    };
    assert_eq!(reason, "the Audio Unit's state is not a property list");
}

#[test]
fn an_audio_unit_not_installed_is_refused_in_words() {
    assert_eq!(
        host_with(audio_unit::FORMAT).answer(Request::Load { id: "au:aumu:none:none".to_string() }),
        Reply::Refused { reason: "no Audio Unit \"aumu:none:none\" is installed".to_string() }
    );
}

#[test]
fn an_audio_unit_named_by_two_codes_is_refused_in_words() {
    assert_eq!(
        host_with(audio_unit::FORMAT).answer(Request::Load { id: "au:aumu:dls ".to_string() }),
        Reply::Refused { reason: "an Audio Unit is named by its type, subtype and manufacturer, not \"aumu:dls \"".to_string() }
    );
}

#[test]
fn a_reset_silences_a_held_note() {
    let mut host = dls();
    rendered(&mut host, &[on(0, A4)]);
    assert_eq!(host.answer(Request::Reset), Reply::Reset);
    let after: Vec<Frame> = (0..BLOCKS_TO_HEAR).flat_map(|_| rendered(&mut host, &[])).collect();
    assert!(loudest(&after[BLOCK..]) < AUDIBLE);
}
