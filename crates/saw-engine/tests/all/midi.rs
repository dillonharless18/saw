use saw_engine::{Control, KeyEvent, MidiEvent, MidiReader, Pedal};

const NOTE_ON: u8 = 0x90;
const NOTE_OFF: u8 = 0x80;
const POLY_AFTERTOUCH: u8 = 0xA0;
const CONTROLLER: u8 = 0xB0;
const PROGRAM_CHANGE: u8 = 0xC0;
const CHANNEL_PRESSURE: u8 = 0xD0;
const PITCH_BEND: u8 = 0xE0;
const SYSEX: u8 = 0xF0;
const SONG_POSITION: u8 = 0xF2;
const END_OF_SYSEX: u8 = 0xF7;
const CLOCK: u8 = 0xF8;
const ACTIVE_SENSING: u8 = 0xFE;
const SYSTEM_RESET: u8 = 0xFF;

const CHANNEL_10: u8 = 9;
const CHANNEL_16: u8 = 15;

const MIDDLE_C: u8 = 60;
const D: u8 = 62;
const E: u8 = 64;
const KICK: u8 = 36;
const FIRM: u8 = 100;
const SOFT: u8 = 40;
const RELEASE: u8 = 64;
const SILENT: u8 = 0;
const SUSTAIN_PEDAL: u8 = 64;
const MOD_WHEEL: u8 = 1;
const BREATH: u8 = 2;
const FULL: u8 = 127;
const PEDAL_DOWN: u8 = 127;
const PEDAL_JUST_DOWN: u8 = 64;
const PEDAL_JUST_UP: u8 = 63;

fn read(bytes: &[u8]) -> Vec<MidiEvent> {
    MidiReader::default().read(bytes).1
}

fn down(pitch: u8, velocity: u8) -> MidiEvent {
    MidiEvent::Key(KeyEvent::Down { pitch, velocity })
}

fn up(pitch: u8) -> MidiEvent {
    MidiEvent::Key(KeyEvent::Up { pitch })
}

fn control(controller: u8, value: u8) -> MidiEvent {
    MidiEvent::Control(Control { controller, value })
}

#[test]
fn a_note_on_is_a_key_down_with_its_pitch_and_velocity() {
    assert_eq!(read(&[NOTE_ON, MIDDLE_C, FIRM]), [down(MIDDLE_C, FIRM)]);
}

#[test]
fn a_note_off_is_a_key_up_with_its_pitch() {
    assert_eq!(read(&[NOTE_OFF, MIDDLE_C, RELEASE]), [up(MIDDLE_C)]);
}

#[test]
fn a_note_on_at_velocity_0_is_a_key_up() {
    assert_eq!(read(&[NOTE_ON, MIDDLE_C, FIRM, NOTE_ON, MIDDLE_C, SILENT]), [down(MIDDLE_C, FIRM), up(MIDDLE_C)]);
}

#[test]
fn running_status_reads_each_pair_after_one_status_as_another_note() {
    assert_eq!(
        read(&[NOTE_ON, MIDDLE_C, FIRM, E, SOFT, MIDDLE_C, SILENT, E, SILENT]),
        [down(MIDDLE_C, FIRM), down(E, SOFT), up(MIDDLE_C), up(E)]
    );
}

#[test]
fn running_status_follows_note_offs_too() {
    assert_eq!(read(&[NOTE_OFF, MIDDLE_C, RELEASE, E, RELEASE]), [up(MIDDLE_C), up(E)]);
}

#[test]
fn notes_on_channel_10_are_read_as_on_channel_1() {
    assert_eq!(
        read(&[NOTE_ON | CHANNEL_10, KICK, FIRM, NOTE_OFF | CHANNEL_10, KICK, RELEASE]),
        [down(KICK, FIRM), up(KICK)]
    );
}

#[test]
fn notes_on_every_channel_are_merged() {
    assert_eq!(
        read(&[NOTE_ON, MIDDLE_C, FIRM, NOTE_ON | CHANNEL_16, E, SOFT, NOTE_ON | CHANNEL_10, MIDDLE_C, SILENT]),
        [down(MIDDLE_C, FIRM), down(E, SOFT), up(MIDDLE_C)]
    );
}

#[test]
fn a_sysex_between_notes_is_skipped() {
    assert_eq!(
        read(&[NOTE_ON, MIDDLE_C, FIRM, SYSEX, 0x7E, 0x7F, 0x09, 0x01, END_OF_SYSEX, NOTE_OFF, MIDDLE_C, RELEASE]),
        [down(MIDDLE_C, FIRM), up(MIDDLE_C)]
    );
}

#[test]
fn a_sysex_cut_short_by_a_note_on_gives_way_to_it() {
    assert_eq!(read(&[SYSEX, 0x41, 0x10, NOTE_ON, MIDDLE_C, FIRM]), [down(MIDDLE_C, FIRM)]);
}

#[test]
fn data_after_a_sysex_with_no_new_status_is_not_read_as_notes() {
    assert_eq!(read(&[NOTE_ON, MIDDLE_C, FIRM, SYSEX, 0x01, END_OF_SYSEX, E, SOFT]), [down(MIDDLE_C, FIRM)]);
}

#[test]
fn a_clock_byte_between_notes_is_skipped() {
    assert_eq!(
        read(&[NOTE_ON, MIDDLE_C, FIRM, CLOCK, NOTE_OFF, MIDDLE_C, RELEASE]),
        [down(MIDDLE_C, FIRM), up(MIDDLE_C)]
    );
}

#[test]
fn a_clock_byte_inside_a_note_leaves_the_note_and_the_running_status_whole() {
    assert_eq!(
        read(&[NOTE_ON, CLOCK, MIDDLE_C, ACTIVE_SENSING, FIRM, CLOCK, E, CLOCK, SOFT]),
        [down(MIDDLE_C, FIRM), down(E, SOFT)]
    );
}

#[test]
fn a_system_reset_ends_the_running_status() {
    assert_eq!(read(&[NOTE_ON, MIDDLE_C, FIRM, SYSTEM_RESET, E, SOFT]), [down(MIDDLE_C, FIRM)]);
}

#[test]
fn a_system_reset_inside_a_note_drops_the_half_read_note() {
    assert_eq!(read(&[NOTE_ON, MIDDLE_C, SYSTEM_RESET, FIRM, NOTE_ON, E, SOFT]), [down(E, SOFT)]);
}

#[test]
fn pitch_bend_aftertouch_and_program_changes_are_skipped_between_notes_and_a_controller_is_read() {
    assert_eq!(
        read(&[
            NOTE_ON, MIDDLE_C, FIRM,
            CONTROLLER, MOD_WHEEL, FULL,
            PITCH_BEND, 0x00, 0x40,
            POLY_AFTERTOUCH, MIDDLE_C, SOFT,
            PROGRAM_CHANGE, 0x05,
            CHANNEL_PRESSURE, SOFT,
            NOTE_OFF, MIDDLE_C, RELEASE,
        ]),
        [down(MIDDLE_C, FIRM), control(MOD_WHEEL, FULL), up(MIDDLE_C)]
    );
}

#[test]
fn running_status_on_a_controller_reads_each_pair_as_another_controller_not_as_notes() {
    assert_eq!(
        read(&[CONTROLLER, MOD_WHEEL, FULL, BREATH, SILENT, NOTE_ON, D, FIRM]),
        [control(MOD_WHEEL, FULL), control(BREATH, SILENT), down(D, FIRM)]
    );
}

#[test]
fn controllers_on_every_channel_are_merged() {
    assert_eq!(
        read(&[CONTROLLER, SUSTAIN_PEDAL, PEDAL_DOWN, CONTROLLER | CHANNEL_16, MOD_WHEEL, SILENT, CONTROLLER | CHANNEL_10, BREATH, FULL]),
        [control(SUSTAIN_PEDAL, PEDAL_DOWN), control(MOD_WHEEL, SILENT), control(BREATH, FULL)]
    );
}

#[test]
fn the_sustain_pedal_is_down_from_64_and_up_below() {
    let pedal = |value| Control { controller: SUSTAIN_PEDAL, value }.pedal();
    assert_eq!(
        [pedal(PEDAL_DOWN), pedal(SILENT), pedal(PEDAL_JUST_DOWN), pedal(PEDAL_JUST_UP)],
        [Some(Pedal::Down), Some(Pedal::Up), Some(Pedal::Down), Some(Pedal::Up)]
    );
}

#[test]
fn a_controller_other_than_the_sustain_pedal_is_no_pedal() {
    assert_eq!(Control { controller: MOD_WHEEL, value: FULL }.pedal(), None);
}

#[test]
fn running_status_on_the_sustain_pedal_reads_each_pair_as_another_pedal_message() {
    assert_eq!(
        read(&[CONTROLLER, SUSTAIN_PEDAL, PEDAL_DOWN, SUSTAIN_PEDAL, SILENT, NOTE_ON, D, FIRM]),
        [control(SUSTAIN_PEDAL, PEDAL_DOWN), control(SUSTAIN_PEDAL, SILENT), down(D, FIRM)]
    );
}

#[test]
fn a_pedal_message_split_across_two_reads_comes_out_whole() {
    let (reader, first) = MidiReader::default().read(&[CONTROLLER, SUSTAIN_PEDAL]);
    let (_, second) = reader.read(&[PEDAL_DOWN]);
    assert_eq!((first, second), (vec![], vec![control(SUSTAIN_PEDAL, PEDAL_DOWN)]));
}

#[test]
fn running_status_on_one_byte_messages_is_not_read_as_notes() {
    assert_eq!(read(&[PROGRAM_CHANGE, 0x05, 0x06, MIDDLE_C, CHANNEL_PRESSURE, SOFT, FIRM, MIDDLE_C]), []);
}

#[test]
fn a_song_position_between_notes_is_skipped_with_its_data() {
    assert_eq!(
        read(&[NOTE_ON, MIDDLE_C, FIRM, SONG_POSITION, E, SOFT, NOTE_OFF, MIDDLE_C, RELEASE]),
        [down(MIDDLE_C, FIRM), up(MIDDLE_C)]
    );
}

#[test]
fn data_with_no_status_before_it_is_dropped() {
    assert_eq!(read(&[MIDDLE_C, FIRM, NOTE_ON, E, SOFT]), [down(E, SOFT)]);
}

#[test]
fn a_note_split_across_two_reads_comes_out_whole() {
    let (reader, first) = MidiReader::default().read(&[NOTE_ON, MIDDLE_C]);
    let (_, second) = reader.read(&[FIRM]);
    assert_eq!((first, second), (vec![], vec![down(MIDDLE_C, FIRM)]));
}

#[test]
fn running_status_carries_from_one_read_to_the_next() {
    let (reader, first) = MidiReader::default().read(&[NOTE_ON, MIDDLE_C, FIRM]);
    let (_, second) = reader.read(&[MIDDLE_C, SILENT]);
    assert_eq!((first, second), (vec![down(MIDDLE_C, FIRM)], vec![up(MIDDLE_C)]));
}

#[test]
fn a_sysex_split_across_reads_is_still_skipped() {
    let (reader, first) = MidiReader::default().read(&[SYSEX, 0x7E, MIDDLE_C]);
    let (_, second) = reader.read(&[FIRM, END_OF_SYSEX, NOTE_ON, E, SOFT]);
    assert_eq!((first, second), (vec![], vec![down(E, SOFT)]));
}
