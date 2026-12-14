use std::ffi::{c_char, c_int, c_void};

use objc2::encode::{Encoding, RefEncode};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use saw_plugin_host::app::launched_as_an_app;

const CORE_EVENTS: u32 = u32::from_be_bytes(*b"aevt");
const QUIT: u32 = u32::from_be_bytes(*b"quit");
const PROCESS_SERIAL_NUMBER: u32 = u32::from_be_bytes(*b"psn ");
const NULL_DESCRIPTOR: u32 = u32::from_be_bytes(*b"null");
const A_NEW_RETURN_ID: i16 = -1;
const ANY_TRANSACTION: i32 = 0;
const NO_ERROR: OsErr = 0;
const THIS_APP_ONLY: u8 = 0;
type OsErr = i16;

static THIS_PROCESS: ProcessSerialNumber = ProcessSerialNumber { high: 0, low: 2 };

#[repr(C, packed(2))]
struct Descriptor {
    kind: u32,
    data: *mut c_void,
}

unsafe impl RefEncode for Descriptor {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct(
        "AEDesc",
        &[Encoding::UInt, Encoding::Pointer(&Encoding::Pointer(&Encoding::Struct("OpaqueAEDataStorageType", &[])))],
    ));
}

impl Descriptor {
    fn empty() -> Descriptor {
        Descriptor { kind: NULL_DESCRIPTOR, data: std::ptr::null_mut() }
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        unsafe { AEDisposeDesc(self) };
    }
}

#[repr(C)]
struct ProcessSerialNumber {
    high: u32,
    low: u32,
}

#[repr(C)]
struct ImageInfo {
    file: *const c_char,
    base: *mut c_void,
    symbol: *const c_char,
    address: *mut c_void,
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn AECreateDesc(kind: u32, data: *const c_void, size: isize, made: *mut Descriptor) -> OsErr;
    fn AECreateAppleEvent(class: u32, id: u32, target: *const Descriptor, return_id: i16, transaction: i32, made: *mut Descriptor) -> OsErr;
    fn AEDisposeDesc(descriptor: *mut Descriptor) -> OsErr;
    fn AEGetEventHandler(class: u32, id: u32, handler: *mut *const c_void, reference: *mut *mut c_void, system_wide: u8) -> OsErr;
}

unsafe extern "C" {
    fn dladdr(address: *const c_void, info: *mut ImageInfo) -> c_int;
}

fn quit_handler() -> *const c_void {
    let (mut handler, mut reference) = (std::ptr::null(), std::ptr::null_mut());
    assert_eq!(unsafe { AEGetEventHandler(CORE_EVENTS, QUIT, &mut handler, &mut reference, THIS_APP_ONLY) }, NO_ERROR, "a quit handler");
    handler
}

fn image_holding(code: *const c_void) -> *mut c_void {
    let mut info = ImageInfo { file: std::ptr::null(), base: std::ptr::null_mut(), symbol: std::ptr::null(), address: std::ptr::null_mut() };
    assert_ne!(unsafe { dladdr(code, &mut info) }, 0, "code in a loaded image");
    info.base
}

fn quit_for_this_process() -> Descriptor {
    let (mut target, mut event) = (Descriptor::empty(), Descriptor::empty());
    let size = size_of::<ProcessSerialNumber>() as isize;
    assert_eq!(unsafe { AECreateDesc(PROCESS_SERIAL_NUMBER, (&raw const THIS_PROCESS).cast(), size, &mut target) }, NO_ERROR);
    assert_eq!(unsafe { AECreateAppleEvent(CORE_EVENTS, QUIT, &target, A_NEW_RETURN_ID, ANY_TRANSACTION, &mut event) }, NO_ERROR);
    event
}

fn answer_to(event: &Descriptor) -> OsErr {
    let mut reply = Descriptor::empty();
    let events = AnyClass::get(c"NSAppleEventManager").expect("Foundation's Apple event manager");
    let manager: Retained<AnyObject> = unsafe { msg_send![events, sharedAppleEventManager] };
    unsafe { msg_send![&*manager, dispatchRawAppleEvent: &raw const *event, withRawReply: &raw mut reply, handlerRefCon: std::ptr::null_mut::<c_void>()] }
}

#[test]
fn once_launched_the_helper_answers_the_quit_apple_event_with_its_own_code_not_appkits() {
    launched_as_an_app().expect("launched");
    let this_test = once_launched_the_helper_answers_the_quit_apple_event_with_its_own_code_not_appkits as fn();
    assert_eq!(image_holding(quit_handler()), image_holding(this_test as *const c_void));
}

#[test]
fn the_helper_answers_a_quit_without_error_so_a_log_out_saw_lets_go_ahead_is_not_called_off() {
    launched_as_an_app().expect("launched");
    assert_eq!(answer_to(&quit_for_this_process()), NO_ERROR);
}
