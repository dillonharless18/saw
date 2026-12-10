use std::ffi::{CString, c_void};

use objc2::encode::{Encode, Encoding};
use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{msg_send, sel};
use objc2_audio_toolbox::{AudioUnit, kAudioUnitProperty_CocoaUI};

use super::listening::{default_mode, property_list, run_loop_sources_handled};
use crate::app::{class, has_launched, launched};
use crate::plugin::{Refused, WINDOWS_OUT_OF_SIGHT};

const GENERIC_VIEWS: &str = "/System/Library/Frameworks/CoreAudioKit.framework";
const SIZE_ASKED_OF_A_PLUGINS_OWN_VIEW: Size = Size { width: 480.0, height: 320.0 };
const TITLED_CLOSABLE_AND_MINIATURIZABLE: usize = 1 | 2 | 4;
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

fn shown(app: &AnyObject, window: &AnyObject) {
    if out_of_sight() {
        let () = unsafe { msg_send![window, setFrameOrigin: FAR_OFF_SCREEN] };
        return;
    }
    let () = unsafe { msg_send![window, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()] };
    let () = unsafe { msg_send![app, activateIgnoringOtherApps: Bool::YES] };
}

fn window_around(view: &AnyObject, title: &str) -> Result<Retained<AnyObject>, Refused> {
    let frame: Rect = unsafe { msg_send![view, frame] };
    let rect = Rect { origin: Point { x: 0.0, y: 0.0 }, size: frame.size };
    let allocated: Allocated<AnyObject> = unsafe { msg_send![class("NSWindow")?, alloc] };
    let window: Option<Retained<AnyObject>> = unsafe {
        msg_send![allocated, initWithContentRect: rect, styleMask: TITLED_CLOSABLE_AND_MINIATURIZABLE, backing: BUFFERED, defer: Bool::NO]
    };
    let window = window.ok_or_else(|| Refused("macOS made no window".to_string()))?;
    let () = unsafe { msg_send![&*window, setReleasedWhenClosed: Bool::NO] };
    let () = unsafe { msg_send![&*window, setContentView: view] };
    let () = unsafe { msg_send![&*window, setTitle: &*text(title)?] };
    let () = unsafe { msg_send![&*window, center] };
    Ok(window)
}

pub struct Window(Retained<AnyObject>);

impl Window {
    pub fn opened(unit: AudioUnit, title: &str) -> Result<Window, Refused> {
        autoreleasepool(|_| {
            let app = launched()?;
            let view = its_own_view(unit).or_else(|| generic_view(unit)).ok_or_else(|| Refused("this Audio Unit offers no window".to_string()))?;
            let window = window_around(&view, title)?;
            shown(&app, &window);
            Ok(Window(window))
        })
    }

    pub fn shown_again(&self) -> Result<(), Refused> {
        autoreleasepool(|_| {
            shown(&*launched()?, &self.0);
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

pub fn pump() {
    run_loop_sources_handled();
    if !has_launched() {
        return;
    }
    autoreleasepool(|_| {
        let (Ok(app), Ok(dates)) = (launched(), class("NSDate")) else { return };
        let long_ago: Option<Retained<AnyObject>> = unsafe { msg_send![dates, distantPast] };
        let mode = default_mode().cast::<AnyObject>();
        loop {
            let event: Option<Retained<AnyObject>> = unsafe {
                msg_send![&*app, nextEventMatchingMask: EVERY_EVENT, untilDate: long_ago.as_deref(), inMode: mode, dequeue: Bool::YES]
            };
            let Some(event) = event else { return };
            let () = unsafe { msg_send![&*app, sendEvent: &*event] };
        }
    });
}
