use std::time::Instant;

use saw_plugin_host::fake::{DELAYED_BY_FRAMES, LATE_FIRST_RENDER_TAKES};
use saw_plugin_host::{BlockTooLong, Frame, NoteAt, NoteEvent, Reply, Request};

use crate::common::{A4, BLOCK, FAKE_TONE, MOST_FRAMES_A_BLOCK, SAMPLE_RATE, first_sounding, host_with_the_fake, loaded, off, on, rendered};

const C5: u8 = 72;
const CHANNEL_VOLUME: u8 = 7;
const MOD_WHEEL: u8 = 1;

#[test]
fn a_note_sounds_from_the_frame_it_is_due_and_not_before() {
    let mut host = loaded(FAKE_TONE);
    let block = rendered(&mut host, &[on(100, A4)]);
    assert!(block[..100].iter().all(|frame| *frame == Frame::SILENCE));
    assert_eq!(first_sounding(&block[100..]), Some(1), "a sine starts at zero phase, so it is heard a frame after its start");
}

fn channel_volume(frame: u32, value: u8) -> NoteAt {
    NoteAt { frame, event: NoteEvent::Control { controller: CHANNEL_VOLUME, value } }
}

#[test]
fn channel_volume_sets_the_tones_level_from_its_frame_and_is_kept_in_its_state() {
    let mut host = loaded(FAKE_TONE);
    let full = rendered(&mut loaded(FAKE_TONE), &[on(0, A4)]);
    let block = rendered(&mut host, &[on(0, A4), channel_volume(200, 0)]);
    assert_eq!(block[..200], full[..200]);
    assert!(block[200..].iter().all(|frame| *frame == Frame::SILENCE));
    assert_eq!(host.answer(Request::GetState), Reply::State { state: 0f32.to_le_bytes().to_vec() });
}

#[test]
fn a_control_the_tone_does_not_use_changes_nothing() {
    let mut host = loaded(FAKE_TONE);
    let full = rendered(&mut loaded(FAKE_TONE), &[on(0, A4)]);
    let block = rendered(&mut host, &[on(0, A4), NoteAt { frame: 0, event: NoteEvent::Control { controller: MOD_WHEEL, value: 0 } }]);
    assert_eq!(block, full);
}

#[test]
fn a_note_off_stops_its_tone_at_its_frame() {
    let mut host = loaded(FAKE_TONE);
    let block = rendered(&mut host, &[on(0, A4), off(300, A4)]);
    assert!(block[1..300].iter().all(|frame| *frame != Frame::SILENCE));
    assert!(block[300..].iter().all(|frame| *frame == Frame::SILENCE));
}

#[test]
fn a_held_note_goes_on_into_the_next_block_without_a_break() {
    let mut split = loaded(FAKE_TONE);
    let mut first = rendered(&mut split, &[on(0, A4)]);
    first.extend(rendered(&mut split, &[]));
    let mut whole = loaded(FAKE_TONE);
    let mut long = vec![Frame::SILENCE; 2 * BLOCK];
    whole.render(&[on(0, A4)], &mut long).expect("a block within the most");
    assert_eq!(first, long);
}

#[test]
fn the_tone_is_at_the_notes_pitch_on_both_sides() {
    let mut host = loaded(FAKE_TONE);
    let mut second = rendered(&mut host, &[on(0, A4)]);
    while second.len() < SAMPLE_RATE as usize {
        second.extend(rendered(&mut host, &[]));
    }
    let crossings = second[..SAMPLE_RATE as usize].windows(2).filter(|pair| pair[0].left < 0.0 && pair[1].left >= 0.0).count();
    assert!((439..=441).contains(&crossings), "{crossings} rising crossings in a second");
    assert!(second.iter().all(|frame| frame.left == frame.right));
}

#[test]
fn two_notes_sound_together_and_each_stops_on_its_own() {
    let mut host = loaded(FAKE_TONE);
    let both = rendered(&mut host, &[on(0, A4), on(0, C5), off(200, C5)]);
    let mut alone = loaded(FAKE_TONE);
    let one = rendered(&mut alone, &[on(0, A4)]);
    assert_ne!(both[..200], one[..200]);
    assert!(both[200..].iter().zip(&one[200..]).all(|(a, b)| (a.left - b.left).abs() < 1e-5));
}

#[test]
fn a_note_past_the_blocks_end_is_heard_at_its_end() {
    let mut host = loaded(FAKE_TONE);
    let block = rendered(&mut host, &[on(BLOCK as u32 + 40, A4)]);
    assert_eq!(first_sounding(&block), None);
    assert!(first_sounding(&rendered(&mut host, &[])).is_some());
}

#[test]
fn nothing_loaded_renders_silence() {
    let mut host = host_with_the_fake();
    assert_eq!(first_sounding(&rendered(&mut host, &[on(0, A4)])), None);
}

#[test]
fn a_block_longer_than_the_host_was_set_up_for_is_refused_as_silence_and_its_notes_go_unheard() {
    let mut host = loaded(FAKE_TONE);
    let mut long = vec![Frame::centred(1.0); MOST_FRAMES_A_BLOCK + 1];
    assert_eq!(host.render(&[on(0, A4)], &mut long), Err(BlockTooLong { frames: MOST_FRAMES_A_BLOCK + 1, most: MOST_FRAMES_A_BLOCK }));
    assert_eq!(first_sounding(&long), None);
    assert_eq!(first_sounding(&rendered(&mut host, &[])), None);
}

#[test]
fn the_late_fake_takes_its_time_over_its_first_block_then_plays_as_the_tone() {
    let (mut late, mut tone) = (loaded("fake:late"), loaded(FAKE_TONE));
    let started = Instant::now();
    let first = rendered(&mut late, &[on(100, A4)]);
    assert!(started.elapsed() >= LATE_FIRST_RENDER_TAKES);
    assert_eq!(first, rendered(&mut tone, &[on(100, A4)]));
    let started = Instant::now();
    assert_eq!(rendered(&mut late, &[]), rendered(&mut tone, &[]));
    assert!(started.elapsed() < LATE_FIRST_RENDER_TAKES);
}

#[test]
fn the_delayed_fake_plays_as_the_tone_does_but_later_by_the_latency_it_reports() {
    let (mut delayed, mut tone) = (loaded("fake:delayed"), loaded(FAKE_TONE));
    assert_eq!(delayed.answer(Request::Report), Reply::Report { latency_frames: DELAYED_BY_FRAMES as u32, tail_frames: 0 });
    let mut late = rendered(&mut delayed, &[on(100, A4)]);
    late.extend(rendered(&mut delayed, &[]));
    let mut on_time = rendered(&mut tone, &[on(100, A4)]);
    on_time.extend(rendered(&mut tone, &[]));

    assert!(late[..DELAYED_BY_FRAMES].iter().all(|frame| *frame == Frame::SILENCE));
    assert_eq!(late[DELAYED_BY_FRAMES..], on_time[..on_time.len() - DELAYED_BY_FRAMES]);
}
