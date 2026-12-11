use std::ffi::{CString, c_void};

use objc2::encode::{Encode, Encoding};
use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{msg_send, sel};
use objc2_audio_toolbox::{AudioUnit, kAudioUnitProperty_CocoaUI};

use super::listening::{default_mode, property_list, run_loop_sources_handled};
use crate::app::{class, has_launched, launched};
use crate::keys::{KeyDown, Pressed, sent_to_saw};
use crate::plugin::{Refused, WINDOWS_OUT_OF_SIGHT};

const GENERIC_VIEWS: &str = "/System/Library/Frameworks/CoreAudioKit.framework";
const SIZE_ASKED_OF_A_PLUGINS_OWN_VIEW: Size = Size { width: 480.0, height: 320.0 };
const TITLED_CLOSABLE_MINIATURIZABLE_AND_NOT_ACTIVATING: usize = 1 | 2 | 4 | 1 << 7;
const KEY_DOWN: usize = 10;
const SHIFT: usize = 1 << 17;
const CONTROL: usize = 1 << 18;
const OPTION: usize = 1 << 19;
const COMMAND: usize = 1 << 20;
const BUFFERED: usize = 2;
const EVERY_EVENT: u64 = u64::MAX;
const FAR_OFF_SCREEN: Point = Point { x: -20_000.0, y: -20_000.0 };

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Point {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Size {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Rect {
    origin: Point,
    size: Size,
}

unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

unsafe impl Encode for Size {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}

unsafe impl Encode for Rect {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
}

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_msgSend();
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

type ViewForAUnitOfSize = unsafe extern "C" fn(*mut AnyObject, Sel, AudioUnit, Size) -> *mut AnyObject;
type InitWithAUnit = unsafe extern "C" fn(*mut AnyObject, Sel, AudioUnit) -> *mut AnyObject;
type KindOfEvent = unsafe extern "C" fn(*const AnyObject, Sel) -> usize;

fn text(words: &str) -> Result<Retained<AnyObject>, Refused> {
    let words = CString::new(words.replace('\0', " ")).map_err(|_| Refused("the words hold a nul".to_string()))?;
    let made: Option<Retained<AnyObject>> = unsafe { msg_send![class("NSString")?, stringWithUTF8String: words.as_ptr()] };
    made.ok_or_else(|| Refused("macOS made no string".to_string()))
}

fn out_of_sight() -> bool {
    std::env::var_os(WINDOWS_OUT_OF_SIGHT).is_some()
}

fn released_after<T>(info: &[*const c_void], made: T) -> T {
    info.iter().filter(|object| !object.is_null()).for_each(|object| unsafe { CFRelease(*object) });
    made
}

fn its_own_view(unit: AudioUnit) -> Option<Retained<AnyObject>> {
    let info: Vec<*const c_void> = property_list(unit, kAudioUnitProperty_CocoaUI, std::ptr::null());
    let [bundle_at, class_name, ..] = info[..] else { return released_after(&info, None) };
    let view = (|| {
        let bundle: Option<Retained<AnyObject>> = unsafe { msg_send![class("NSBundle").ok()?, bundleWithURL: bundle_at.cast::<AnyObject>()] };
        let factory_class: *const AnyClass = unsafe { msg_send![&*bundle?, classNamed: class_name.cast::<AnyObject>()] };
        let factory_class = unsafe { factory_class.as_ref() }?;
        let allocated: Allocated<AnyObject> = unsafe { msg_send![factory_class, alloc] };
        let factory: Option<Retained<AnyObject>> = unsafe { msg_send![allocated, init] };
        let factory = factory?;
        let send: ViewForAUnitOfSize = unsafe { std::mem::transmute(objc_msgSend as unsafe extern "C" fn()) };
        let view = unsafe { send(Retained::as_ptr(&factory).cast_mut(), sel!(uiViewForAudioUnit:withSize:), unit, SIZE_ASKED_OF_A_PLUGINS_OWN_VIEW) };
        unsafe { Retained::retain(view) }
    })();
    released_after(&info, view)
}

fn generic_view(unit: AudioUnit) -> Option<Retained<AnyObject>> {
    let bundle: Option<Retained<AnyObject>> = unsafe { msg_send![class("NSBundle").ok()?, bundleWithPath: &*text(GENERIC_VIEWS).ok()?] };
    let _loaded_or_already_there: Bool = unsafe { msg_send![&*bundle?, load] };
    let allocated: *mut AnyObject = unsafe { msg_send![class("AUGenericView").ok()?, alloc] };
    let send: InitWithAUnit = unsafe { std::mem::transmute(objc_msgSend as unsafe extern "C" fn()) };
    let view = unsafe { send(allocated, sel!(initWithAudioUnit:), unit) };
    unsafe { Retained::from_raw(view) }
}

fn shown(window: &AnyObject) {
    if out_of_sight() {
        let () = unsafe { msg_send![window, setFrameOrigin: FAR_OFF_SCREEN] };
        return;
    }
    let () = unsafe { msg_send![window, orderFrontRegardless] };
    let () = unsafe { msg_send![window, makeKeyWindow] };
}

fn window_around(view: &AnyObject, title: &str) -> Result<Retained<AnyObject>, Refused> {
    let frame: Rect = unsafe { msg_send![view, frame] };
    let rect = Rect { origin: Point { x: 0.0, y: 0.0 }, size: frame.size };
    let allocated: Allocated<AnyObject> = unsafe { msg_send![class("NSPanel")?, alloc] };
    let window: Option<Retained<AnyObject>> = unsafe {
        msg_send![allocated, initWithContentRect: rect, styleMask: TITLED_CLOSABLE_MINIATURIZABLE_AND_NOT_ACTIVATING, backing: BUFFERED, defer: Bool::NO]
    };
    let window = window.ok_or_else(|| Refused("macOS made no window".to_string()))?;
    let () = unsafe { msg_send![&*window, setReleasedWhenClosed: Bool::NO] };
    let () = unsafe { msg_send![&*window, setHidesOnDeactivate: Bool::NO] };
    let () = unsafe { msg_send![&*window, setContentView: view] };
    let () = unsafe { msg_send![&*window, setTitle: &*text(title)?] };
    let () = unsafe { msg_send![&*window, center] };
    Ok(window)
}

pub struct Window(Retained<AnyObject>);

impl Window {
    pub fn opened(unit: AudioUnit, title: &str) -> Result<Window, Refused> {
        autoreleasepool(|_| {
            launched()?;
            let view = its_own_view(unit).or_else(|| generic_view(unit)).ok_or_else(|| Refused("this Audio Unit offers no window".to_string()))?;
            let window = window_around(&view, title)?;
            shown(&window);
            Ok(Window(window))
        })
    }

    pub fn shown_again(&self) -> Result<(), Refused> {
        autoreleasepool(|_| {
            launched()?;
            shown(&self.0);
            Ok(())
        })
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        autoreleasepool(|_| {
            let () = unsafe { msg_send![&*self.0, close] };
            let () = unsafe { msg_send![&*self.0, setContentView: std::ptr::null::<AnyObject>()] };
        });
    }
}

pub fn key_down_in(event: &AnyObject) -> Option<KeyDown> {
    let send: KindOfEvent = unsafe { std::mem::transmute(objc_msgSend as unsafe extern "C" fn()) };
    let kind = unsafe { send(event, Sel::register(c"type")) };
    if kind != KEY_DOWN {
        return None;
    }
    let key: Option<Retained<AnyObject>> = unsafe { msg_send![event, charactersIgnoringModifiers] };
    let flags: usize = unsafe { msg_send![event, modifierFlags] };
    let repeat: Bool = unsafe { msg_send![event, isARepeat] };
    Some(KeyDown {
        key: key.as_deref().and_then(utf8_of).unwrap_or_default(),
        key_code: unsafe { msg_send![event, keyCode] },
        command: flags & COMMAND != 0,
        shift: flags & SHIFT != 0,
        option: flags & OPTION != 0,
        control: flags & CONTROL != 0,
        repeat: repeat.as_bool(),
    })
}

fn utf8_of(string: &AnyObject) -> Option<String> {
    let bytes: *const std::ffi::c_char = unsafe { msg_send![string, UTF8String] };
    (!bytes.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(bytes) }.to_string_lossy().into_owned())
}

fn taking_text(event: &AnyObject) -> bool {
    let window: Option<Retained<AnyObject>> = unsafe { msg_send![event, window] };
    let responder: Option<Retained<AnyObject>> = window.and_then(|window| unsafe { msg_send![&*window, firstResponder] });
    let (Some(responder), Ok(text)) = (responder, class("NSText")) else { return false };
    let is_text: Bool = unsafe { msg_send![&*responder, isKindOfClass: text] };
    is_text.as_bool()
}

fn for_saw(event: &AnyObject) -> Option<Pressed> {
    sent_to_saw(&key_down_in(event)?, taking_text(event))
}

pub fn pump() -> Vec<Pressed> {
    run_loop_sources_handled();
    if !has_launched() {
        return Vec::new();
    }
    autoreleasepool(|_| {
        let mut presses = Vec::new();
        let (Ok(app), Ok(dates)) = (launched(), class("NSDate")) else { return presses };
        let long_ago: Option<Retained<AnyObject>> = unsafe { msg_send![dates, distantPast] };
        let mode = default_mode().cast::<AnyObject>();
        loop {
            let event: Option<Retained<AnyObject>> = unsafe {
                msg_send![&*app, nextEventMatchingMask: EVERY_EVENT, untilDate: long_ago.as_deref(), inMode: mode, dequeue: Bool::YES]
            };
            let Some(event) = event else { return presses };
            match for_saw(&event) {
                Some(pressed) => presses.push(pressed),
                None => unsafe { msg_send![&*app, sendEvent: &*event] },
            }
        }
    })
}
