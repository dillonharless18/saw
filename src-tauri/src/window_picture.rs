use std::ffi::c_void;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager};

const MAIN_WINDOW: &str = "main";
const NS_BITMAP_IMAGE_FILE_TYPE_PNG: usize = 4;
const LONGEST_WAIT: Duration = Duration::from_secs(10);
const NO_WINDOW: &str = "SAW's window is not open.";
const NOT_PICTURED: &str = "SAW's window could not be pictured.";

type Shot = Option<Vec<u8>>;

unsafe fn png_of(image: *mut AnyObject) -> Shot {
    let tiff: *mut AnyObject = unsafe { msg_send![image, TIFFRepresentation] };
    if tiff.is_null() {
        return None;
    }
    let bitmap: *mut AnyObject = unsafe { msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff] };
    if bitmap.is_null() {
        return None;
    }
    let no_properties: *mut AnyObject = unsafe { msg_send![class!(NSDictionary), dictionary] };
    let png: *mut AnyObject = unsafe { msg_send![bitmap, representationUsingType: NS_BITMAP_IMAGE_FILE_TYPE_PNG, properties: no_properties] };
    if png.is_null() {
        return None;
    }
    let length: usize = unsafe { msg_send![png, length] };
    let bytes: *const c_void = unsafe { msg_send![png, bytes] };
    if length == 0 || bytes.is_null() {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts(bytes.cast::<u8>(), length) }.to_vec())
}

fn sent_as_png(taken: mpsc::Sender<Shot>) -> RcBlock<dyn Fn(*mut AnyObject, *mut AnyObject)> {
    RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
        let shot = autoreleasepool(|_| if image.is_null() { None } else { unsafe { png_of(image) } });
        let _ = taken.send(shot);
    })
}

fn take_snapshot(web_view: *mut AnyObject, taken: mpsc::Sender<Shot>) {
    let handler = sent_as_png(taken);
    let whole_view: *mut AnyObject = std::ptr::null_mut();
    let _: () = unsafe { msg_send![web_view, takeSnapshotWithConfiguration: whole_view, completionHandler: &*handler] };
}

pub(crate) async fn window_png(app: &AppHandle) -> Result<Vec<u8>, String> {
    let window = app.get_webview_window(MAIN_WINDOW).ok_or(NO_WINDOW)?;
    let (taken, shot) = mpsc::channel();
    window
        .with_webview(move |webview| take_snapshot(webview.inner().cast(), taken))
        .map_err(|_| NOT_PICTURED)?;
    let waited = tauri::async_runtime::spawn_blocking(move || shot.recv_timeout(LONGEST_WAIT)).await;
    match waited {
        Ok(Ok(Some(png))) => Ok(png),
        _ => Err(NOT_PICTURED.to_string()),
    }
}

#[tauri::command]
pub(crate) async fn look_at_window(app: AppHandle) -> Result<Response, String> {
    window_png(&app).await.map(Response::new)
}
