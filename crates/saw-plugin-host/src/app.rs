use std::cell::Cell;
use std::ffi::CString;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};

use crate::plugin::Refused;

const ACCESSORY: isize = 1;

thread_local! {
    static LAUNCHED: Cell<bool> = const { Cell::new(false) };
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

pub(crate) fn class(name: &str) -> Result<&'static AnyClass, Refused> {
    let name = CString::new(name).map_err(|_| Refused(format!("{name:?} is no class name")))?;
    AnyClass::get(&name).ok_or_else(|| Refused(format!("macOS has no class {name:?}")))
}

pub(crate) fn launched() -> Result<Retained<AnyObject>, Refused> {
    let app: Option<Retained<AnyObject>> = unsafe { msg_send![class("NSApplication")?, sharedApplication] };
    let app = app.ok_or_else(|| Refused("macOS gave no application to show a window in".to_string()))?;
    if !LAUNCHED.get() {
        let _the_policy_is_always_taken: Bool = unsafe { msg_send![&*app, setActivationPolicy: ACCESSORY] };
        let () = unsafe { msg_send![&*app, finishLaunching] };
        LAUNCHED.set(true);
    }
    Ok(app)
}

pub(crate) fn has_launched() -> bool {
    LAUNCHED.get()
}
