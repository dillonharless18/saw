use saw_core::TrackId;
use saw_engine::{Control, FakeKeyboard, KeyEvent, Keyboards, KeysRouted, LiveEvent, Port, create_engine, play_keys};

const NOTE_ON: u8 = 0x90;
const NOTE_OFF: u8 = 0x80;
const CONTROLLER: u8 = 0xB0;
const SUSTAIN_PEDAL: u8 = 64;
const PEDAL_DOWN: [u8; 3] = [CONTROLLER, SUSTAIN_PEDAL, 127];
const PEDAL_UP: [u8; 3] = [CONTROLLER, SUSTAIN_PEDAL, 0];
const MOD_WHEEL: u8 = 1;
const HALF_WAY: u8 = 64;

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

fn mod_wheel(value: u8) -> [u8; 3] {
    [CONTROLLER, MOD_WHEEL, value]
}

fn control(controller: u8, value: u8) -> Control {
    Control { controller, value }
}

struct Played {
    routed: KeysRouted,
    sent: Vec<(TrackId, LiveEvent)>,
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

    fn keys(&self) -> Vec<(TrackId, KeyEvent)> {
        self.sent.iter().filter_map(|&(track, event)| match event {
            LiveEvent::Key(key) => Some((track, key)),
            LiveEvent::Control(_) => None,
        }).collect()
    }

    fn controls(&self) -> Vec<(TrackId, Control)> {
        self.sent.iter().filter_map(|&(track, event)| match event {
            LiveEvent::Control(control) => Some((track, control)),
            LiveEvent::Key(_) => None,
        }).collect()
    }
}

fn key_down(pitch: u8, velocity: u8) -> [u8; 3] {
    [NOTE_ON, pitch, velocity]
}

fn key_up(pitch: u8) -> [u8; 3] {
    [NOTE_OFF, pitch, RELEASE]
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

    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C))]);
}

#[test]
fn with_no_track_showing_a_key_down_goes_nowhere_and_so_does_its_key_up() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C, FIRM], None)
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(SYNTH));

    assert_eq!(played.keys(), vec![]);
}

#[test]
fn a_key_held_while_another_track_comes_to_show_is_let_go_on_the_track_it_went_down_on() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C, FIRM], Some(SYNTH))
        .heard(FIRST_PORT, &[NOTE_ON, E, SOFT], Some(BASS))
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(BASS))
        .heard(FIRST_PORT, &[NOTE_OFF, E, RELEASE], Some(BASS));

    assert_eq!(
        played.keys(),
        vec![(SYNTH, down(MIDDLE_C, FIRM)), (BASS, down(E, SOFT)), (SYNTH, up(MIDDLE_C)), (BASS, up(E))]
    );
}

#[test]
fn a_key_up_for_a_key_that_is_not_held_goes_nowhere() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(SYNTH))
        .heard(FIRST_PORT, &[NOTE_ON, E, FIRM, E, 0, E, 0], Some(SYNTH));

    assert_eq!(played.keys(), vec![(SYNTH, down(E, FIRM)), (SYNTH, up(E))]);
}

#[test]
fn a_key_pressed_again_on_another_track_is_let_go_there() {
    let played = Played::new()
        .heard(FIRST_PORT, &[NOTE_ON, MIDDLE_C, FIRM], Some(SYNTH))
        .heard(SECOND_PORT, &[NOTE_ON, MIDDLE_C, SOFT], Some(BASS))
        .heard(FIRST_PORT, &[NOTE_OFF, MIDDLE_C, RELEASE], Some(BASS));

    assert_eq!(
        played.keys(),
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
        played.keys(),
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

    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, down(E, SOFT))]);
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

#[test]
fn with_the_pedal_down_a_key_let_go_is_held_until_the_pedal_comes_up() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH));
    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM))], "the key-up waits for the pedal");

    let played = played.heard(FIRST_PORT, &PEDAL_UP, Some(SYNTH));
    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C))]);
}

#[test]
fn the_pedal_pressed_with_no_track_showing_still_holds_a_key_let_go() {
    let played = Played::new()
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &PEDAL_DOWN, None)
        .heard(FIRST_PORT, &key_up(MIDDLE_C), None);
    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM))], "the key-up waits for the pedal");

    let played = played.heard(FIRST_PORT, &PEDAL_UP, None);
    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C))]);
}

#[test]
fn with_the_pedal_up_a_key_up_goes_at_once() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &PEDAL_UP, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH));

    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C))]);
}

#[test]
fn a_key_still_down_when_the_pedal_comes_up_is_let_go_by_its_own_key_up() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &PEDAL_UP, Some(SYNTH));
    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM))], "still held by its key");

    let played = played.heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH));
    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C))]);
}

#[test]
fn a_key_struck_again_while_the_pedal_holds_it_is_let_go_and_goes_down_again_held_by_the_pedal_too() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, SOFT), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH))
        .heard(FIRST_PORT, &PEDAL_UP, Some(SYNTH));

    assert_eq!(
        played.keys(),
        vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C)), (SYNTH, down(MIDDLE_C, SOFT)), (SYNTH, up(MIDDLE_C))]
    );
}

#[test]
fn a_key_the_pedal_holds_is_let_go_on_the_track_it_went_down_on() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH))
        .heard(FIRST_PORT, &key_down(E, FIRM), Some(BASS))
        .heard(FIRST_PORT, &key_up(E), Some(BASS))
        .heard(FIRST_PORT, &PEDAL_UP, Some(BASS));

    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (BASS, down(E, FIRM)), (SYNTH, up(MIDDLE_C)), (BASS, up(E))]);
}

#[test]
fn a_key_the_pedal_holds_struck_again_on_another_track_is_let_go_where_it_was_held() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, SOFT), Some(BASS))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(BASS))
        .heard(FIRST_PORT, &PEDAL_UP, Some(BASS));

    assert_eq!(
        played.keys(),
        vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C)), (BASS, down(MIDDLE_C, SOFT)), (BASS, up(MIDDLE_C))]
    );
}

#[test]
fn the_pedal_on_one_keyboard_holds_the_keys_of_every_keyboard() {
    let played = Played::new()
        .heard(SECOND_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH));

    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM))]);
}

#[test]
fn after_all_keys_up_the_pedal_holds_nothing_and_is_up() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH))
        .all_up()
        .heard(FIRST_PORT, &PEDAL_UP, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(E, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(E), Some(SYNTH));

    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, down(E, FIRM)), (SYNTH, up(E))]);
}

#[test]
fn a_controller_goes_to_the_track_showing_with_its_value() {
    let played = Played::new().heard(FIRST_PORT, &mod_wheel(HALF_WAY), Some(SYNTH)).heard(FIRST_PORT, &mod_wheel(0), Some(BASS));
    assert_eq!(played.controls(), vec![(SYNTH, control(MOD_WHEEL, HALF_WAY)), (BASS, control(MOD_WHEEL, 0))]);
    assert_eq!(played.keys(), vec![]);
}

#[test]
fn with_no_track_showing_a_controller_goes_nowhere() {
    assert_eq!(Played::new().heard(FIRST_PORT, &mod_wheel(HALF_WAY), None).sent, vec![]);
}

#[test]
fn a_controller_between_a_key_down_and_its_key_up_goes_between_them() {
    let played = Played::new()
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &mod_wheel(HALF_WAY), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH));
    assert_eq!(
        played.sent,
        vec![
            (SYNTH, LiveEvent::Key(down(MIDDLE_C, FIRM))),
            (SYNTH, LiveEvent::Control(control(MOD_WHEEL, HALF_WAY))),
            (SYNTH, LiveEvent::Key(up(MIDDLE_C))),
        ]
    );
}

#[test]
fn the_sustain_pedal_goes_to_the_track_showing_as_it_holds_the_key_ups() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &key_down(MIDDLE_C, FIRM), Some(SYNTH))
        .heard(FIRST_PORT, &key_up(MIDDLE_C), Some(SYNTH))
        .heard(FIRST_PORT, &PEDAL_UP, Some(SYNTH));
    assert_eq!(played.controls(), vec![(SYNTH, control(SUSTAIN_PEDAL, 127)), (SYNTH, control(SUSTAIN_PEDAL, 0))]);
    assert_eq!(played.keys(), vec![(SYNTH, down(MIDDLE_C, FIRM)), (SYNTH, up(MIDDLE_C))]);
}

#[test]
fn the_pedal_let_go_after_another_track_came_to_show_is_let_go_on_every_track_it_went_down_on() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(BASS))
        .heard(FIRST_PORT, &PEDAL_UP, Some(BASS));
    assert_eq!(
        played.controls(),
        vec![
            (SYNTH, control(SUSTAIN_PEDAL, 127)),
            (BASS, control(SUSTAIN_PEDAL, 127)),
            (SYNTH, control(SUSTAIN_PEDAL, 0)),
            (BASS, control(SUSTAIN_PEDAL, 0)),
        ]
    );
}

#[test]
fn the_pedal_let_go_with_no_track_showing_is_still_let_go_where_it_went_down() {
    let played = Played::new().heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH)).heard(FIRST_PORT, &PEDAL_UP, None);
    assert_eq!(played.controls(), vec![(SYNTH, control(SUSTAIN_PEDAL, 127)), (SYNTH, control(SUSTAIN_PEDAL, 0))]);
}

#[test]
fn a_pedal_let_go_twice_goes_only_to_the_track_showing_the_second_time() {
    let played = Played::new()
        .heard(FIRST_PORT, &PEDAL_DOWN, Some(SYNTH))
        .heard(FIRST_PORT, &PEDAL_UP, Some(SYNTH))
        .heard(FIRST_PORT, &PEDAL_UP, Some(BASS));
    assert_eq!(
        played.controls(),
        vec![(SYNTH, control(SUSTAIN_PEDAL, 127)), (SYNTH, control(SUSTAIN_PEDAL, 0)), (BASS, control(SUSTAIN_PEDAL, 0))]
    );
}
