use std::hint::black_box;
use std::thread;

use saw_plugin_host::audio_unit::{self, AudioUnitPlugin};
use saw_plugin_host::{Frame, Host, Plugin, Probed, Reply, Request, Setup};

use crate::common::mallocs::mallocs_and_frees_while;
use crate::common::{A4, BLOCK, MOST_FRAMES_A_BLOCK, SAMPLE_RATE, first_sounding, host_with, loaded_with, off, on, rendered};

const DLS_CODES: &str = "aumu:dls :appl";
const PEAK_LIMITER_CODES: &str = "aufx:lmtr:appl";
const LOWPASS_CODES: &str = "aufx:lpas:appl";
const BELOW_THE_LOWPASS: f32 = 200.0;
const ABOVE_THE_LOWPASS: f32 = 20_000.0;
const TONE_LEVEL: f32 = 0.5;
const NEAR_ITS_LEVEL: f32 = 0.9 * TONE_LEVEL;
const CUT_WELL_DOWN: f32 = 0.25 * TONE_LEVEL;
const LIMITER_ATTACK: u32 = 0;
const TEN_MILLISECONDS: f32 = 0.010;
const TWO_MILLISECONDS_AT_48_KHZ: u32 = 96;
const TEN_MILLISECONDS_AT_48_KHZ: u32 = 480;
const A_TENTH_OF_A_SECOND_AT_48_KHZ: u32 = 4800;
const AUDIBLE: f32 = 0.001;
const NOTE_FRAME: u32 = 100;
const BLOCKS_TO_HEAR: usize = 8;

fn setup() -> Setup {
    Setup { sample_rate: SAMPLE_RATE, most_frames_a_block: MOST_FRAMES_A_BLOCK }
}

fn audio_unit_id(codes: &str) -> String {
    format!("au:{codes}")
}

fn dls() -> Host {
    loaded_with(audio_unit::FORMAT, &audio_unit_id(DLS_CODES))
}

fn loudest(block: &[Frame]) -> f32 {
    block.iter().map(|frame| frame.left.abs().max(frame.right.abs())).fold(0.0, f32::max)
}

fn lowpass() -> Host {
    loaded_with(audio_unit::FORMAT, &audio_unit_id(LOWPASS_CODES))
}

fn tone_block(hz: f32, block: usize) -> Vec<Frame> {
    (block * BLOCK..(block + 1) * BLOCK)
        .map(|frame| {
            let sample = TONE_LEVEL * (std::f32::consts::TAU * hz * frame as f32 / SAMPLE_RATE as f32).sin();
            Frame { left: sample, right: -sample }
        })
        .collect()
}

fn loudest_once_settled(host: &mut Host, hz: f32) -> f32 {
    let worked: Vec<Vec<Frame>> = (0..BLOCKS_TO_HEAR)
        .map(|block| {
            let mut audio = tone_block(hz, block);
            host.render(&[], &mut audio).expect("a block within the most");
            audio
        })
        .collect();
    worked[BLOCKS_TO_HEAR / 2..].iter().map(|block| loudest(block)).fold(0.0, f32::max)
}

#[test]
fn apples_lowpass_effect_passes_a_low_tone_it_is_given() {
    assert!(loudest_once_settled(&mut lowpass(), BELOW_THE_LOWPASS) > NEAR_ITS_LEVEL);
}

#[test]
fn apples_lowpass_effect_cuts_a_high_tone_it_is_given() {
    let loudest = loudest_once_settled(&mut lowpass(), ABOVE_THE_LOWPASS);
    assert!(loudest > 0.0 && loudest < CUT_WELL_DOWN, "{loudest}");
}

#[test]
fn an_effect_works_each_side_of_its_audio_in() {
    let mut host = lowpass();
    let worked: Vec<Frame> = (0..BLOCKS_TO_HEAR)
        .flat_map(|block| {
            let mut audio = tone_block(BELOW_THE_LOWPASS, block);
            host.render(&[], &mut audio).expect("a block within the most");
            audio
        })
        .collect();
    let settled = &worked[worked.len() / 2..];
    assert!(settled.iter().all(|frame| (frame.left + frame.right).abs() < 1e-4));
    assert!(loudest(settled) > NEAR_ITS_LEVEL);
}

#[test]
fn rendering_apples_lowpass_effect_allocates_nothing_on_a_fresh_thread() {
    let mut host = lowpass();
    let (counted, loudest_last) = thread::spawn(move || {
        let blocks: Vec<Vec<Frame>> = (0..BLOCKS_TO_HEAR).map(|block| tone_block(BELOW_THE_LOWPASS, block)).collect();
        let mut audio = vec![Frame::SILENCE; BLOCK];
        let counted = mallocs_and_frees_while(|| {
            for block in &blocks {
                audio.copy_from_slice(block);
                host.render(&[], &mut audio).expect("a block within the most");
            }
        });
        (counted, loudest(&audio))
    })
    .join()
    .expect("the render thread ends");
    assert_eq!(counted, 0);
    assert!(loudest_last > NEAR_ITS_LEVEL);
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
    assert!(first_sounding(&first).is_some_and(|frame| frame >= NOTE_FRAME as usize));
    let later: Vec<Frame> = (0..BLOCKS_TO_HEAR).flat_map(|_| rendered(&mut host, &[])).collect();
    assert!(loudest(&first).max(loudest(&later)) > AUDIBLE);
}

#[test]
fn dls_music_device_reports_no_latency_and_no_tail() {
    assert_eq!(dls().answer(Request::Report), Reply::Report { latency_frames: 0, tail_frames: 0 });
}

#[test]
fn a_latency_and_tail_are_read_again_after_a_change() {
    let mut limiter = AudioUnitPlugin::load(PEAK_LIMITER_CODES, setup()).expect("AUPeakLimiter loads");
    assert_eq!((limiter.latency_frames(), limiter.tail_frames()), (TWO_MILLISECONDS_AT_48_KHZ, A_TENTH_OF_A_SECOND_AT_48_KHZ));
    limiter.set_parameter(LIMITER_ATTACK, TEN_MILLISECONDS).expect("the attack is set");
    assert_eq!((limiter.latency_frames(), limiter.tail_frames()), (TEN_MILLISECONDS_AT_48_KHZ, A_TENTH_OF_A_SECOND_AT_48_KHZ));
}

#[test]
fn a_latency_and_tail_are_reported_through_the_host() {
    assert_eq!(
        loaded_with(audio_unit::FORMAT, &audio_unit_id(PEAK_LIMITER_CODES)).answer(Request::Report),
        Reply::Report { latency_frames: TWO_MILLISECONDS_AT_48_KHZ, tail_frames: A_TENTH_OF_A_SECOND_AT_48_KHZ }
    );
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
fn the_counter_sees_an_allocation_inside_a_framework_on_a_fresh_thread() {
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDataCreate(allocator: *const std::ffi::c_void, bytes: *const u8, length: isize) -> *const std::ffi::c_void;
        fn CFRelease(object: *const std::ffi::c_void);
    }
    let bytes = [1_u8; 64];
    let counted = thread::spawn(move || {
        mallocs_and_frees_while(|| unsafe { CFRelease(black_box(CFDataCreate(std::ptr::null(), bytes.as_ptr(), 64))) })
    })
    .join()
    .expect("the counting thread ends");
    assert!(counted > 0);
}

#[test]
fn rendering_dls_music_device_allocates_nothing_on_a_fresh_thread() {
    let mut host = dls();
    let (counted, loudest_first) = thread::spawn(move || {
        let mut out = vec![Frame::SILENCE; BLOCK];
        let notes = [on(0, A4), on(10, A4 + 4), off(300, A4), off(BLOCK as u32 + 9, A4 + 4)];
        let mut loudest_first = 0.0;
        let counted = mallocs_and_frees_while(|| {
            host.render(&notes, &mut out).expect("a block within the most");
            loudest_first = loudest(&out);
            for _ in 0..BLOCKS_TO_HEAR {
                host.render(&[], &mut out).expect("a block within the most");
            }
        });
        (counted, loudest_first)
    })
    .join()
    .expect("the render thread ends");
    assert_eq!(counted, 0);
    assert!(loudest_first > AUDIBLE);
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

