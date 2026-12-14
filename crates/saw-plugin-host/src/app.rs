use std::cell::Cell;
use std::ffi::CString;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};

use crate::plugin::Refused;

const ACCESSORY: isize = 1;
const PROHIBITED: isize = 2;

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
    Ok(app)
}

fn finished_launching(app: &AnyObject) {
    let _the_policy_is_always_taken: Bool = unsafe { msg_send![app, setActivationPolicy: ACCESSORY] };
    let () = unsafe { msg_send![app, finishLaunching] };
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

fn app_launched() -> bool {
    let Some(app) = (unsafe { NSApp.as_ref() }) else { return false };
    let policy: isize = unsafe { msg_send![app, activationPolicy] };
    policy != PROHIBITED
}

pub fn seen() -> HostSeen {
    objc2::rc::autoreleasepool(|_| HostSeen { bundle_identifier: main_bundle_identifier(), app_launched: app_launched() })
}
