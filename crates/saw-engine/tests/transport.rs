//! Seam 1: the engine's control-and-render interface.
//!
//! `EngineHandle` is what the UI side holds; `AudioProcessor::process` is the
//! exact call the audio driver makes each block. Tests drive both without any
//! audio device.

use saw_engine::create_engine;

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;

/// Render `frames` frames of interleaved audio.
fn render(processor: &mut saw_engine::AudioProcessor, frames: usize) -> Vec<f32> {
    let mut buffer = vec![f32::NAN; frames * CHANNELS];
    processor.process(&mut buffer, CHANNELS);
    buffer
}

/// Samples of one channel from interleaved audio.
fn channel(buffer: &[f32], ch: usize) -> Vec<f32> {
    buffer.iter().skip(ch).step_by(CHANNELS).copied().collect()
}

/// Number of sign changes — a sine of frequency f crosses zero 2f times per second.
fn zero_crossings(samples: &[f32]) -> usize {
    samples
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count()
}

#[test]
fn a_playing_engine_renders_an_a4_test_tone() {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);

    handle.play();
    let _fade_in = render(&mut processor, SAMPLE_RATE as usize / 10);
    let one_second = render(&mut processor, SAMPLE_RATE as usize);

    let left = channel(&one_second, 0);
    let crossings = zero_crossings(&left);
    assert!(
        (878..=882).contains(&crossings),
        "expected ~880 zero crossings for 440 Hz, got {crossings}"
    );
    let peak = left.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak > 0.05 && peak <= 0.5, "tone should be audible but safe, peak {peak}");
}

#[test]
fn stopping_returns_the_engine_to_silence() {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    handle.play();
    render(&mut processor, 4_800);

    handle.stop();
    let _fade_out = render(&mut processor, SAMPLE_RATE as usize / 10);
    let after = render(&mut processor, 512);

    assert!(after.iter().all(|&s| s == 0.0), "expected silence after stop");
}

/// Largest jump between consecutive samples.
fn max_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))
}

#[test]
fn starting_and_stopping_do_not_click() {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let mut left = Vec::new();

    left.extend(channel(&render(&mut processor, 1_000), 0)); // silence
    handle.play();
    // Stop near a waveform peak: 4_800 frames is exactly 44 cycles of 440 Hz
    // at 48 kHz, and 27 more frames is about a quarter cycle.
    left.extend(channel(&render(&mut processor, 4_827), 0));
    handle.stop();
    left.extend(channel(&render(&mut processor, 9_600), 0));

    // The steepest step a steady 440 Hz sine of this peak can take per sample.
    let peak = left.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let steady_slope = std::f32::consts::TAU * 440.0 * peak / SAMPLE_RATE as f32;
    let step = max_step(&left);
    assert!(
        step <= steady_slope * 1.05,
        "click: step {step} exceeds steady-tone slope {steady_slope}"
    );
}

#[test]
fn toggling_alternates_between_playing_and_stopped() {
    let (mut handle, mut processor) = create_engine(SAMPLE_RATE);
    let fade = SAMPLE_RATE as usize / 10;

    assert!(handle.toggle(), "first toggle should start playback");
    render(&mut processor, fade);
    assert!(render(&mut processor, 512).iter().any(|&s| s != 0.0));

    assert!(!handle.toggle(), "second toggle should stop playback");
    render(&mut processor, fade);
    assert!(render(&mut processor, 512).iter().all(|&s| s == 0.0));
}

#[test]
fn a_stopped_engine_renders_silence() {
    let (_handle, mut processor) = create_engine(SAMPLE_RATE);

    let out = render(&mut processor, 512);

    assert!(out.iter().all(|&s| s == 0.0), "expected silence");
}
