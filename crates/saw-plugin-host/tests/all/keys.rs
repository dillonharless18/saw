use saw_plugin_host::{KeyDown, Pressed, SPACE_KEY_CODE, sent_to_saw};

const S_KEY_CODE: u16 = 1;
const Z_KEY_CODE: u16 = 6;

fn space() -> KeyDown {
    KeyDown { key: " ".to_string(), key_code: SPACE_KEY_CODE, command: false, shift: false, option: false, control: false, repeat: false }
}

fn letter(key: &str, key_code: u16) -> KeyDown {
    KeyDown { key: key.to_string(), key_code, ..space() }
}

fn command(down: KeyDown) -> KeyDown {
    KeyDown { command: true, ..down }
}

#[test]
fn space_outside_a_text_field_goes_to_saw_as_the_page_knows_it() {
    assert_eq!(
        sent_to_saw(&space(), false),
        Some(Pressed { key: " ".to_string(), code: "Space".to_string(), meta: false, shift: false, alt: false, ctrl: false, repeat: false, typing: false })
    );
}

#[test]
fn space_typed_into_a_text_field_stays_with_the_plugin() {
    assert_eq!(sent_to_saw(&space(), true), None);
}

#[test]
fn space_with_option_or_control_stays_with_the_plugin() {
    assert_eq!(sent_to_saw(&KeyDown { option: true, ..space() }, false), None);
    assert_eq!(sent_to_saw(&KeyDown { control: true, ..space() }, false), None);
}

#[test]
fn a_held_space_goes_to_saw_marked_as_a_repeat() {
    assert_eq!(sent_to_saw(&KeyDown { repeat: true, ..space() }, false).map(|pressed| pressed.repeat), Some(true));
}

#[test]
fn a_plain_letter_stays_with_the_plugin() {
    assert_eq!(sent_to_saw(&letter("s", S_KEY_CODE), false), None);
}

#[test]
fn a_command_chord_goes_to_saw_with_its_modifiers() {
    let save_as = KeyDown { shift: true, ..command(letter("s", S_KEY_CODE)) };
    assert_eq!(
        sent_to_saw(&save_as, false),
        Some(Pressed { key: "s".to_string(), code: "Unidentified".to_string(), meta: true, shift: true, alt: false, ctrl: false, repeat: false, typing: false })
    );
}

#[test]
fn a_command_chord_while_typing_goes_to_saw_marked_as_typing() {
    assert_eq!(sent_to_saw(&command(letter("s", S_KEY_CODE)), true).map(|pressed| pressed.typing), Some(true));
}

#[test]
fn text_editing_chords_while_typing_stay_with_the_text_field() {
    for key in ["c", "v", "x", "a", "z", "Z"] {
        assert_eq!(sent_to_saw(&command(letter(key, Z_KEY_CODE)), true), None, "{key}");
        assert!(sent_to_saw(&command(letter(key, Z_KEY_CODE)), false).is_some(), "{key}");
    }
}

#[test]
fn a_command_chord_with_no_key_stays_with_the_plugin() {
    assert_eq!(sent_to_saw(&command(letter("", Z_KEY_CODE)), false), None);
}

#[test]
fn a_command_chord_on_an_arrow_delete_or_return_stays_with_the_plugin() {
    for key in ["\u{f700}", "\u{7f}", "\r", "\u{1b}"] {
        assert_eq!(sent_to_saw(&command(letter(key, Z_KEY_CODE)), false), None, "{key:?}");
    }
}

#[test]
fn a_command_chord_on_punctuation_goes_to_saw() {
    assert!(sent_to_saw(&command(letter(".", Z_KEY_CODE)), false).is_some());
}
