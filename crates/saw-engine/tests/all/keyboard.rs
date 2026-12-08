use saw_core::TrackId;
use saw_engine::{FakeKeyboard, KeyEvent, Keyboards, KeysRouted, Port, create_engine, play_keys};

const NOTE_ON: u8 = 0x90;
const NOTE_OFF: u8 = 0x80;

const MIDDLE_C: u8 = 60;
const E: u8 = 64;
const G: u8 = 67;
const FIRM: u8 = 100;
const SOFT: u8 = 40;
const RELEASE: u8 = 64;

const FIRST_PORT: Port = 0;
const SECOND_PORT: Port = 1;

const SYNTH: TrackId = TrackId(1);
const BASS: TrackId = TrackId(2);

fn down(pitch: u8, velocity: u8) -> KeyEvent {
    KeyEvent::Down { pitch, velocity }
}

fn up(pitch: u8) -> KeyEvent {
    KeyEvent::Up { pitch }
}

struct Played {
    routed: KeysRouted,
    sent: Vec<(TrackId, KeyEvent)>,
}

impl Played {
    fn new() -> Self {
        Played { routed: KeysRouted::default(), sent: Vec::new() }
    }

    fn heard(mut self, port: Port, bytes: &[u8], showing: Option<TrackId>) -> Self {
        let (routed, sent) = self.routed.after(port, bytes, showing);
        self.routed = routed;
        self.sent.extend(sent);
        self
    }

    fn all_up(mut self) -> Self {
        self.routed = self.routed.all_up();
        self
    }
}

fn watching(keyboard: &FakeKeyboard) -> Keyboards {
    let (mut handle, _processor) = create_engine(48_000);
    play_keys(keyboard.clone(), handle.take_live_keys().unwrap()).1
}

fn named(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_key_down_and_its_key_up_go_to_the_track_showing_with_the_keys_velocity() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C, FIRM], Some(SYNTH))
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(SYNTH));

    assert_eq!(played.sent, vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C))]);
}

#[test]
fn with_no_track_showing_a_key_down_goes_nowhere_and_so_does_its_key_up() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C, FIRM], None)
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(SYNTH));

    assert_eq!(played.sent, vec![]);
}

#[test]
fn a_key_held_while_another_track_comes_to_show_is_let_go_on_the_track_it_went_down_on() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C, FIRM], Some(SYNTH))
        .heard(FIRST_PORT, &[NOTE_ON, E, SOFT], Some(BASS))
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(BASS))
        .heard(FIRST_PORT, &[NOTE_OFF, E, RELEASE], Some(BASS));

    assert_eq!(
        played.sent,
        vec![(SYNTH, down(MIDDLE_C, FIRM)), (BASS, down(E, SOFT)), (SYNTH, up(MIDDLE_C)), (BASS, up(E))]
    );
}

#[test]
fn a_key_up_for_a_key_that_is_not_held_goes_nowhere() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(SYNTH))
        .heard(FIRST_PORT, &[NOTE_ON, E, FIRM, E, 0, E, 0], Some(SYNTH));

    assert_eq!(played.sent, vec![(SYNTH, down(E, FIRM)), (SYNTH, up(E))]);
}

#[test]
fn a_key_pressed_again_on_another_track_is_let_go_there() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C, FIRM], Some(SYNTH))
        .heard(SECOND_PORT, &[NOTE_ON, MIDDLE_C, SOFT], Some(BASS))
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(BASS));

    assert_eq!(
        played.sent,
        vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C)), (BASS, down(MIDDLE_C, SOFT)), (BASS, up(MIDDLE_C))]
    );
}

#[test]
fn each_port_keeps_its_own_running_status_and_half_read_message() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C], Some(SYNTH))
        .heard(SECOND_PORT, &[NOTE_OFF, G, RELEASE, NOTE_ON, G], Some(SYNTH))
        .heard(FIRST_PORT, &[FIRM, E, SOFT], Some(SYNTH))
        .heard(SECOND_PORT, &[SOFT], Some(SYNTH));

    assert_eq!(
        played.sent,
        vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, down(E, SOFT)), (SYNTH, down(G, SOFT))]
    );
}

#[test]
fn after_all_keys_up_a_key_that_was_held_goes_nowhere_when_let_go() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C, FIRM], Some(SYNTH))
        .all_up()
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(SYNTH))
        .heard(SECOND_PORT, &[NOTE_ON, E, SOFT], Some(SYNTH));

    assert_eq!(played.sent, vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, down(E, SOFT))]);
}

#[test]
fn the_keyboards_keep_their_order_as_others_come_and_go() {
    let keyboard = FakeKeyboard::named(&["Keystation 49", "SAW scale"]);
    let mut keyboards = watching(&keyboard);

    keyboard.plug_in("IAC Bus 1");
    assert_eq!(keyboards.look_again(), Some(named(&["Keystation 49", "SAW scale", "IAC Bus 1"])));

    keyboard.pull_out("Keystation 49");
    assert_eq!(keyboards.look_again(), Some(named(&["SAW scale", "IAC Bus 1"])));

    keyboard.plug_in("Keystation 49");
    assert_eq!(keyboards.look_again(), Some(named(&["SAW scale", "IAC Bus 1", "Keystation 49"])));
}

#[test]
fn an_input_that_would_not_open_is_tried_again_and_named_once_it_opens() {
    let keyboard = FakeKeyboard::named(&["Keystation 49", "Broken"]).refusing(&["Broken"]);
    let mut keyboards = watching(&keyboard);
    assert_eq!(keyboards.look_again(), None);

    keyboard.no_longer_refusing("Broken");

    assert_eq!(keyboards.look_again(), Some(named(&["Keystation 49", "Broken"])));
}

#[test]
fn two_keyboards_of_the_same_name_both_open_and_one_pulled_out_leaves_the_other() {
    let keyboard = FakeKeyboard::named(&["Keystation 49"]);
    let mut keyboards = watching(&keyboard);

    keyboard.plug_in("Keystation 49");
    assert_eq!(keyboards.look_again(), Some(named(&["Keystation 49", "Keystation 49"])));

    keyboard.pull_out("Keystation 49");
    assert_eq!(keyboards.look_again(), Some(named(&["Keystation 49"])));
}
