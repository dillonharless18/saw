use crate::each_track_on_its_own_strip::SAMPLE_RATE;
use crate::stereo::Stereo;
use crate::clip_heard::clip_at_rate;
use crate::sample_buffer::SampleBuffer;
use crate::wav::MonoSound;
use crate::{AudioProcessor, EngineHandle, create_engine};

fn stopped() -> (EngineHandle, AudioProcessor) {
    create_engine(SAMPLE_RATE)
}

fn heard(processor: &mut AudioProcessor, frames: usize) -> Vec<Stereo> {
    (0..frames).map(|_| processor.next_frame()).collect()
}

fn a_clip(samples: &[f32], rate: u32) -> SampleBuffer {
    clip_at_rate(&MonoSound { samples: samples.to_vec(), rate }, SAMPLE_RATE).unwrap()
}

#[test]
fn a_clip_heard_plays_once_centred_beside_the_strips_while_stopped() {
    let (mut handle, mut processor) = stopped();
    handle.hear_the_clip(a_clip(&[0.5, -0.25, 0.125], SAMPLE_RATE));
    processor.apply_pending_commands();

    let out = heard(&mut processor, 6);

    assert_eq!(out[..3], [0.5, -0.25, 0.125].map(Stereo::centred));
    assert!(out[3..].iter().all(|frame| *frame == Stereo::SILENCE), "{out:?}");
    assert!(!handle.is_playing());
}

#[test]
fn a_second_clip_takes_over_from_the_first() {
    let (mut handle, mut processor) = stopped();
    handle.hear_the_clip(a_clip(&[0.5; 8], SAMPLE_RATE));
    processor.apply_pending_commands();
    heard(&mut processor, 2);

    handle.hear_the_clip(a_clip(&[0.25, 0.25], SAMPLE_RATE));
    processor.apply_pending_commands();

    assert_eq!(heard(&mut processor, 3), [Stereo::centred(0.25), Stereo::centred(0.25), Stereo::SILENCE]);
}

#[test]
fn a_clip_at_another_rate_is_heard_at_the_output_rate() {
    let (mut handle, mut processor) = stopped();
    let a_tenth_of_a_second = vec![0.25; 1_600];
    handle.hear_the_clip(a_clip(&a_tenth_of_a_second, 16_000));
    processor.apply_pending_commands();

    let out = heard(&mut processor, SAMPLE_RATE as usize / 5);

    let sounding = out.iter().filter(|frame| frame.left.abs() > 0.01).count();
    assert!(sounding.abs_diff(SAMPLE_RATE as usize / 10) < SAMPLE_RATE as usize / 100, "{sounding}");
}

#[test]
fn the_handle_lets_go_of_a_clip_only_once_the_audio_thread_has() {
    let (mut handle, mut processor) = stopped();
    handle.hear_the_clip(a_clip(&[0.5; 4], SAMPLE_RATE));
    processor.apply_pending_commands();
    handle.hear_the_clip(a_clip(&[0.5; 4], SAMPLE_RATE));
    assert_eq!(handle.clips_kept.len(), 2, "the first still plays on the audio thread");

    processor.apply_pending_commands();
    heard(&mut processor, 8);
    handle.hear_the_clip(a_clip(&[0.5; 4], SAMPLE_RATE));

    assert_eq!(handle.clips_kept.len(), 1);
}
