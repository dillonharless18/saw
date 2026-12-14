use std::cell::Cell;
use std::ffi::{CString, c_void};

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};

use crate::plugin::Refused;

const ACCESSORY: isize = 1;
const PROHIBITED: isize = 2;
const CORE_EVENTS: u32 = u32::from_be_bytes(*b"aevt");
const QUIT: u32 = u32::from_be_bytes(*b"quit");
const NO_ERROR: OsErr = 0;
const NO_REFERENCE: *mut c_void = std::ptr::null_mut();
const THIS_APP_ONLY: u8 = 0;

type OsErr = i16;
type AppleEvent = c_void;
type Handler = extern "C" fn(event: *const AppleEvent, reply: *mut AppleEvent, reference: *mut c_void) -> OsErr;

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn AEInstallEventHandler(event_class: u32, event_id: u32, handler: Handler, reference: *mut c_void, system_wide: u8) -> OsErr;
}

thread_local! {
    static LAUNCHED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn class(name: &str) -> Result<&'static AnyClass, Refused> {
    let name = CString::new(name).map_err(|_| Refused(format!("{name:?} is no class name")))?;
    AnyClass::get(&name).ok_or_else(|| Refused(format!("macOS has no class {name:?}")))
}

pub(crate) fn launched() -> Result<Retained<AnyObject>, Refused> {
    let app: Option<Retained<AnyObject>> = unsafe { msg_send![class("NSApplication")?, sharedApplication] };
    let app = app.ok_or_else(|| Refused("macOS gave the helper no application".to_string()))?;
    if !LAUNCHED.get() {
        finished_launching(&app);
        LAUNCHED.set(true);
    }
    kept_an_accessory(&app);
    Ok(app)
}

fn policy_put_back(policy: isize) -> Option<isize> {
    (policy == PROHIBITED).then_some(ACCESSORY)
}

fn kept_an_accessory(app: &AnyObject) {
    if let Some(policy) = policy_put_back(policy_of(app)) {
        let _taken_or_tried_again_next_time: Bool = unsafe { msg_send![app, setActivationPolicy: policy] };
    }
}

fn finished_launching(app: &AnyObject) {
    let _taken_or_put_back_later: Bool = unsafe { msg_send![app, setActivationPolicy: ACCESSORY] };
    let () = unsafe { msg_send![app, finishLaunching] };
    if let Err(refused) = quitting_left_to_saw() {
        eprintln!("{}", refused.0);
    }
}

extern "C" fn quit_ignored(_event: *const AppleEvent, _reply: *mut AppleEvent, _reference: *mut c_void) -> OsErr {
    NO_ERROR
}

fn quitting_left_to_saw() -> Result<(), Refused> {
    match unsafe { AEInstallEventHandler(CORE_EVENTS, QUIT, quit_ignored, NO_REFERENCE, THIS_APP_ONLY) } {
        NO_ERROR => Ok(()),
        error => Err(Refused(format!("macOS kept its own quit for the helper (error {error}), so a log-out may end it before SAW asks"))),
    }
}

pub fn launched_as_an_app() -> Result<(), Refused> {
    objc2::rc::autoreleasepool(|_| launched().map(drop))
}

pub(crate) fn has_launched() -> bool {
    LAUNCHED.get()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostSeen {
    pub bundle_identifier: Option<String>,
    pub app_launched: bool,
}

pub fn missing(seen: &HostSeen) -> Vec<&'static str> {
    let without_an_identifier = seen.bundle_identifier.as_deref().is_none_or(str::is_empty).then_some("a bundle identifier");
    let without_an_app = (!seen.app_launched).then_some("a launched app");
    without_an_identifier.into_iter().chain(without_an_app).collect()
}

fn utf8_of(string: &AnyObject) -> Option<String> {
    let bytes: *const std::ffi::c_char = unsafe { msg_send![string, UTF8String] };
    (!bytes.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(bytes) }.to_string_lossy().into_owned())
}

fn main_bundle_identifier() -> Option<String> {
    let bundle: Option<Retained<AnyObject>> = unsafe { msg_send![class("NSBundle").ok()?, mainBundle] };
    let identifier: Option<Retained<AnyObject>> = unsafe { msg_send![&*bundle?, bundleIdentifier] };
    utf8_of(&*identifier?)
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSApp: *mut AnyObject;
}

fn policy_of(app: &AnyObject) -> isize {
    unsafe { msg_send![app, activationPolicy] }
}

fn app_launched() -> bool {
    let Some(app) = (unsafe { NSApp.as_ref() }) else { return false };
    policy_of(app) != PROHIBITED
}

pub fn seen() -> HostSeen {
    objc2::rc::autoreleasepool(|_| HostSeen { bundle_identifier: main_bundle_identifier(), app_launched: app_launched() })
}
