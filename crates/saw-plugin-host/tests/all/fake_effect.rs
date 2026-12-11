use saw_plugin_host::{Frame, Host, NoteAt, Reply, Request};

use crate::common::{A4, BLOCK, FAKE_TONE, first_sounding, loaded, on};

const FAKE_QUIETER: &str = "fake:quieter";
const THE_QUIETER_FAKES_FIRST_LEVEL: f32 = 0.5;
const A_QUARTER: f32 = 0.25;

fn a_ramp_apart_on_each_side() -> Vec<Frame> {
    (0..BLOCK).map(|index| Frame { left: index as f32 / BLOCK as f32, right: -(index as f32) / BLOCK as f32 }).collect()
}

fn scaled(frames: &[Frame], by: f32) -> Vec<Frame> {
    frames.iter().map(|frame| Frame { left: frame.left * by, right: frame.right * by }).collect()
}

fn through(host: &mut Host, notes: &[NoteAt], input: &[Frame]) -> Vec<Frame> {
    let mut audio = input.to_vec();
    host.render(notes, &mut audio).expect("a block within the most");
    audio
}

#[test]
fn the_quieter_fake_halves_its_audio_in_on_each_side() {
    let mut host = loaded(FAKE_QUIETER);
    let input = a_ramp_apart_on_each_side();
    assert_eq!(through(&mut host, &[], &input), scaled(&input, THE_QUIETER_FAKES_FIRST_LEVEL));
}

#[test]
fn the_quieter_fake_makes_no_sound_of_its_own_and_takes_no_notes() {
    let mut host = loaded(FAKE_QUIETER);
    assert_eq!(first_sounding(&through(&mut host, &[on(0, A4)], &[Frame::SILENCE; BLOCK])), None);
}

#[test]
fn the_quieter_fakes_state_is_its_level() {
    let mut host = loaded(FAKE_QUIETER);
    assert_eq!(host.answer(Request::GetState), Reply::State { state: THE_QUIETER_FAKES_FIRST_LEVEL.to_le_bytes().to_vec() });
    assert_eq!(host.answer(Request::SetState { state: A_QUARTER.to_le_bytes().to_vec() }), Reply::StateSet);
    let input = a_ramp_apart_on_each_side();
    assert_eq!(through(&mut host, &[], &input), scaled(&input, A_QUARTER));
}

#[test]
fn an_instrument_sounds_over_whatever_its_block_held() {
    let mut given_noise = loaded(FAKE_TONE);
    let mut given_silence = loaded(FAKE_TONE);
    assert_eq!(through(&mut given_noise, &[on(0, A4)], &a_ramp_apart_on_each_side()), through(&mut given_silence, &[on(0, A4)], &[Frame::SILENCE; BLOCK]));
}

#[test]
fn the_lagging_fake_plays_its_audio_in_later_by_the_latency_it_reports_and_its_window_doubles_it() {
    let mut host = loaded("fake:lagging");
    let input = a_ramp_apart_on_each_side();
    let lag = saw_plugin_host::fake::LAGGING_AT_FIRST_FRAMES;
    assert_eq!(host.answer(Request::Report), Reply::Report { latency_frames: lag, tail_frames: 0 });

    let heard = through(&mut host, &[], &input);

    let lag = lag as usize;
    assert!(heard[..lag].iter().all(|frame| *frame == Frame::SILENCE));
    assert_eq!(heard[lag..], input[..BLOCK - lag]);
    assert_eq!(host.answer(Request::OpenWindow { title: "Lagging".to_string() }), Reply::WindowOpened);
    assert_eq!(host.answer(Request::Report), Reply::Report { latency_frames: 2 * lag as u32, tail_frames: 0 });
}
