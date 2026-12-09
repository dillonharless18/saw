use saw_plugin_host::{Frame, Reply, Request};

use crate::common::{
    A4, BLOCK, FAKE_TONE, first_sounding, host_with_the_fake, loaded, off, on, rendered,
};

const C5: u8 = 72;

#[test]
fn a_note_sounds_from_the_frame_it_is_due_and_not_before() {
    let mut host = loaded(FAKE_TONE);
    let block = rendered(&mut host, &[on(100, A4)]);
    assert!(block[..100].iter().all(|frame| *frame == Frame::SILENCE));
    assert_eq!(
        first_sounding(&block[100..]),
        Some(1),
        "a sine starts at zero phase, so it is heard a frame after its start"
    );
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
    whole.render(&[on(0, A4)], &mut long);
    assert_eq!(first, long);
}

#[test]
fn the_tone_is_at_the_notes_pitch_on_both_sides() {
    let mut host = loaded(FAKE_TONE);
    let mut out = vec![Frame::SILENCE; 48_000];
    host.render(&[on(0, A4)], &mut out);
    let crossings = out
        .windows(2)
        .filter(|pair| pair[0].left < 0.0 && pair[1].left >= 0.0)
        .count();
    assert!(
        (439..=441).contains(&crossings),
        "{crossings} rising crossings in a second"
    );
    assert!(out.iter().all(|frame| frame.left == frame.right));
}

#[test]
fn two_notes_sound_together_and_each_stops_on_its_own() {
    let mut host = loaded(FAKE_TONE);
    let both = rendered(&mut host, &[on(0, A4), on(0, C5), off(200, C5)]);
    let mut alone = loaded(FAKE_TONE);
    let one = rendered(&mut alone, &[on(0, A4)]);
    assert_ne!(both[..200], one[..200]);
    assert!(
        both[200..]
            .iter()
            .zip(&one[200..])
            .all(|(a, b)| (a.left - b.left).abs() < 1e-5)
    );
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
fn a_format_the_host_was_not_given_is_refused_in_words() {
    let mut host = host_with_the_fake();
    let Reply::Refused { reason } = host.answer(Request::Load {
        id: "vst3:0123".to_string(),
    }) else {
        panic!("refused")
    };
    assert_eq!(reason, "this host has no plugin format \"vst3\"");
    let Reply::Refused { reason } = host.answer(Request::Load {
        id: "tone".to_string(),
    }) else {
        panic!("refused")
    };
    assert_eq!(reason, "\"tone\" names no plugin format before a colon");
}

#[test]
fn the_fake_format_loads_only_its_tone() {
    let mut host = host_with_the_fake();
    let Reply::Refused { reason } = host.answer(Request::Load {
        id: "fake:choir".to_string(),
    }) else {
        panic!("refused")
    };
    assert_eq!(reason, "the fake format has only \"tone\", not \"choir\"");
}
