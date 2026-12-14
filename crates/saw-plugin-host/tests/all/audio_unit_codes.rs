use saw_plugin_host::audio_unit::{ComponentCodes, codes_of, four_char_code, frames_of, interleave, midi_of, offset_within, program_change_of};
use saw_plugin_host::{Frame, NoteEvent, Refused};

#[test]
fn a_four_char_code_is_its_bytes_big_end_first() {
    assert_eq!(four_char_code("aumu"), Some(0x6175_6d75));
    assert_eq!(four_char_code("dls "), Some(0x646c_7320));
    assert_eq!(four_char_code("dls"), None);
    assert_eq!(four_char_code("dl\ts"), None);
}

#[test]
fn a_name_gives_its_three_codes() {
    assert_eq!(
        codes_of("aumu:dls :appl"),
        Ok(ComponentCodes { kind: 0x6175_6d75, subtype: 0x646c_7320, manufacturer: 0x6170_706c })
    );
    assert_eq!(codes_of("aumu:dl:appl"), Err(Refused("\"dl\" is not four printable characters".to_string())));
}

#[test]
fn notes_become_midi_channel_messages() {
    assert_eq!(midi_of(NoteEvent::On { pitch: 69, velocity: 100 }), (0x90, 69, 100));
    assert_eq!(midi_of(NoteEvent::Off { pitch: 69 }), (0x80, 69, 0));
    assert_eq!(midi_of(NoteEvent::On { pitch: 200, velocity: 200 }), (0x90, 127, 127));
}

#[test]
fn a_control_becomes_a_control_change_on_the_channel_the_notes_go_on() {
    assert_eq!(midi_of(NoteEvent::Control { controller: 1, value: 90 }), (0xb0, 1, 90));
    assert_eq!(midi_of(NoteEvent::Control { controller: 64, value: 0 }), (0xb0, 64, 0));
    assert_eq!(midi_of(NoteEvent::Control { controller: 200, value: 200 }), (0xb0, 127, 127));
}

#[test]
fn a_note_past_the_block_is_sent_at_its_last_frame() {
    assert_eq!(offset_within(100, 512), 100);
    assert_eq!(offset_within(600, 512), 511);
}

#[test]
fn seconds_become_frames_rounded() {
    assert_eq!(frames_of(0.002, 48_000), 96);
    assert_eq!(frames_of(0.002, 44_100), 88);
    assert_eq!(frames_of(-1.0, 48_000), 0);
    assert_eq!(frames_of(f64::NAN, 48_000), 0);
    assert_eq!(frames_of(f64::INFINITY, 48_000), 0);
}

#[test]
fn two_channels_become_frames() {
    let mut out = [Frame::SILENCE; 2];
    interleave(&[0.5, 0.25], &[-0.5, -0.25], &mut out);
    assert_eq!(out, [Frame { left: 0.5, right: -0.5 }, Frame { left: 0.25, right: -0.25 }]);
}

#[test]
fn a_program_change_is_status_c0_with_the_program_kept_to_one_data_byte() {
    assert_eq!(program_change_of(5), (0xc0, 5, 0));
    assert_eq!(program_change_of(200), (0xc0, 0x7f, 0));
}
