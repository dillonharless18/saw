use std::ffi::CString;
use std::sync::OnceLock;

use objc2::encode::Encode;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply, NSRequestUserAttentionType};
use tauri::{AppHandle, Manager};

use super::ToMacos;

static APP: OnceLock<AppHandle> = OnceLock::new();

const NOT_INSTALLED_WARNING: &str =
    "warning: macOS's own quit requests are not answered; ⌘Q, the Quit menu item, the Dock's Quit, logging out, restarting and shutting down will not ask about unsaved changes";

type ShouldTerminate = extern "C" fn(&AnyObject, Sel, &NSApplication) -> NSApplicationTerminateReply;

pub(super) fn answer_quit_requests(app: &AppHandle) {
    if !installed(app) {
        eprintln!("{NOT_INSTALLED_WARNING}");
    }
}

fn installed(app: &AppHandle) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let Some(delegate) = NSApplication::sharedApplication(mtm).delegate() else {
        return false;
    };
    let delegate: &AnyObject = delegate.as_ref();
    APP.set(app.clone()).is_ok() && added_to(delegate.class())
}

fn added_to(class: &AnyClass) -> bool {
    let should_terminate: ShouldTerminate = application_should_terminate;
    let Ok(types) = CString::new(should_terminate_types()) else {
        return false;
    };
    unsafe {
        objc2::ffi::class_addMethod(
            class as *const AnyClass as *mut AnyClass,
            sel!(applicationShouldTerminate:),
            std::mem::transmute::<ShouldTerminate, Imp>(should_terminate),
            types.as_ptr(),
        )
    }
    .as_bool()
}

fn should_terminate_types() -> String {
    format!(
        "{}{}{}{}",
        NSApplicationTerminateReply::ENCODING,
        <&AnyObject>::ENCODING,
        Sel::ENCODING,
        <&NSApplication>::ENCODING
    )
}

extern "C" fn application_should_terminate(_: &AnyObject, _: Sel, application: &NSApplication) -> NSApplicationTerminateReply {
    let Some(app) = APP.get() else {
        return terminate_reply(ToMacos::QuitNow);
    };
    let to_macos = super::macos_asked(app);
    if super::comes_forward(to_macos) {
        bring_forward(app, application);
    }
    terminate_reply(to_macos)
}

fn bring_forward(app: &AppHandle, application: &NSApplication) {
    application.unhide(None);
    for window in app.webview_windows().values() {
        for brought in [window.unminimize(), window.show()] {
            if let Err(error) = brought {
                eprintln!("the window was not brought forward for the quit prompt: {error}");
            }
        }
    }
    #[expect(deprecated, reason = "brings SAW forward even while another app is in front, so the quit prompt is never asked out of sight")]
    application.activateIgnoringOtherApps(true);
    application.requestUserAttention(NSRequestUserAttentionType::CriticalRequest);
}

fn terminate_reply(to_macos: ToMacos) -> NSApplicationTerminateReply {
    match to_macos {
        ToMacos::Later => NSApplicationTerminateReply::TerminateLater,
        ToMacos::QuitNow => NSApplicationTerminateReply::TerminateNow,
    }
}

pub(super) fn reply(app: &AppHandle, go_ahead: bool) {
    let replied = app.run_on_main_thread(move || {
        if let Some(mtm) = MainThreadMarker::new() {
            NSApplication::sharedApplication(mtm).replyToApplicationShouldTerminate(go_ahead);
        }
    });
    if let Err(error) = replied {
        eprintln!("macOS was not told whether SAW may quit: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handler_is_described_to_the_runtime_as_returning_a_reply_and_taking_the_application() {
        assert_eq!(should_terminate_types(), "Q@:@");
    }
}
