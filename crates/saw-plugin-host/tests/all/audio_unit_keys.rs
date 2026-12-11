use std::ffi::CString;

use objc2::encode::{Encode, Encoding};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use saw_plugin_host::audio_unit::key_down_in;
use saw_plugin_host::{KeyDown, SPACE_KEY_CODE};

const KEY_DOWN: usize = 10;
const KEY_UP: usize = 11;
const SHIFT: usize = 1 << 17;
const COMMAND: usize = 1 << 20;
const S_KEY_CODE: u16 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

fn class(name: &str) -> &'static AnyClass {
    AnyClass::get(&CString::new(name).unwrap()).expect("an AppKit class")
}

fn text(words: &str) -> Retained<AnyObject> {
    let words = CString::new(words).unwrap();
    unsafe { msg_send![class("NSString"), stringWithUTF8String: words.as_ptr()] }
}

fn key_event(kind: usize, characters: &str, flags: usize, repeat: bool, key_code: u16) -> Retained<AnyObject> {
    let at = Point { x: 0.0, y: 0.0 };
    let none: *const AnyObject = std::ptr::null();
    let event: Option<Retained<AnyObject>> = unsafe {
        msg_send![class("NSEvent"), keyEventWithType: kind, location: at, modifierFlags: flags, timestamp: 0.0f64, windowNumber: 0isize, context: none, characters: &*text(characters), charactersIgnoringModifiers: &*text(characters), isARepeat: Bool::new(repeat), keyCode: key_code]
    };
    event.expect("macOS makes a key event")
}

#[test]
fn a_key_down_is_read_with_its_key_its_code_and_its_modifiers() {
    assert_eq!(
        key_down_in(&key_event(KEY_DOWN, "s", COMMAND | SHIFT, false, S_KEY_CODE)),
        Some(KeyDown { key: "s".to_string(), key_code: S_KEY_CODE, command: true, shift: true, option: false, control: false, repeat: false })
    );
    assert_eq!(key_down_in(&key_event(KEY_DOWN, " ", 0, true, SPACE_KEY_CODE)).map(|down| (down.key, down.repeat)), Some((" ".to_string(), true)));
}

#[test]
fn a_key_up_is_no_key_down() {
    assert_eq!(key_down_in(&key_event(KEY_UP, " ", 0, false, SPACE_KEY_CODE)), None);
}
