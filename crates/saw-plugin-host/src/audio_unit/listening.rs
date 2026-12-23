use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};
use std::sync::{Mutex, PoisonError};

use objc2_audio_toolbox::{
    AudioUnit, AudioUnitGetProperty, AudioUnitParameterID, AudioUnitPropertyID, kAudioUnitProperty_ClassInfo,
    kAudioUnitProperty_ParameterList, kAudioUnitProperty_PresentPreset, kAudioUnitScope_Global,
};

use super::property::{FIRST_ELEMENT, NO_ERROR, OsStatus};
use crate::steps::Edit;

type Listener = *mut c_void;
type Heard = unsafe extern "C" fn(heard: *mut c_void, object: *mut c_void, event: *const UnitEvent, host_time: u64, value: f32);

const VALUE_CHANGED: u32 = 0;
const GESTURE_BEGAN: u32 = 1;
const GESTURE_ENDED: u32 = 2;
const PROPERTY_CHANGED: u32 = 3;
const REPORTED_EVERY_SECONDS: f32 = 0.01;
const EVERY_CHANGE: f32 = 0.0;
const NOT_WRITABLE_TOO: *mut u8 = null_mut();

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct UnitParameter {
    pub(super) unit: AudioUnit,
    pub(super) id: u32,
    pub(super) scope: u32,
    pub(super) element: u32,
}

#[repr(C)]
pub(super) struct UnitEvent {
    kind: u32,
    about: UnitParameter,
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AUEventListenerCreate(
        heard: Heard,
        user_data: *mut c_void,
        run_loop: *mut c_void,
        mode: *const c_void,
        interval: f32,
        granularity: f32,
        listener: *mut Listener,
    ) -> OsStatus;
    fn AUEventListenerAddEventType(listener: Listener, object: *mut c_void, event: *const UnitEvent) -> OsStatus;
    fn AUListenerDispose(listener: Listener) -> OsStatus;
    fn AUParameterSet(sender: Listener, object: *mut c_void, parameter: *const UnitParameter, value: f32, offset: u32) -> OsStatus;
    fn AudioUnitGetPropertyInfo(unit: AudioUnit, id: AudioUnitPropertyID, scope: u32, element: u32, size: *mut u32, writable: *mut u8) -> OsStatus;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, after_one_source: u8) -> i32;
    static kCFRunLoopDefaultMode: *const c_void;
}

pub(super) fn default_mode() -> *const c_void {
    unsafe { kCFRunLoopDefaultMode }
}

pub(super) fn run_loop_sources_handled() {
    let _what_ran_needs_no_answer = unsafe { CFRunLoopRunInMode(default_mode(), 0.0, 0) };
}

fn edits_of(kind: u32, about: u32) -> Vec<Edit> {
    match kind {
        GESTURE_BEGAN => vec![Edit::Grabbed(about), Edit::Began],
        GESTURE_ENDED => vec![Edit::Ended],
        PROPERTY_CHANGED if about == kAudioUnitProperty_ParameterList => vec![Edit::Relisted],
        PROPERTY_CHANGED => vec![Edit::Replaced],
        _ => vec![Edit::Changed],
    }
}

unsafe extern "C" fn on_heard(heard: *mut c_void, _object: *mut c_void, event: *const UnitEvent, _host_time: u64, _value: f32) {
    let (Some(heard), Some(event)) = (unsafe { heard.cast::<Mutex<Vec<Edit>>>().as_ref() }, unsafe { event.as_ref() }) else {
        return;
    };
    heard.lock().unwrap_or_else(PoisonError::into_inner).extend(edits_of(event.kind, event.about.id));
}

pub(super) fn property_size(unit: AudioUnit, id: AudioUnitPropertyID) -> Option<usize> {
    let mut size = 0_u32;
    let status = unsafe { AudioUnitGetPropertyInfo(unit, id, kAudioUnitScope_Global, FIRST_ELEMENT, &mut size, NOT_WRITABLE_TOO) };
    (status == NO_ERROR && size > 0).then_some(size as usize)
}

pub(super) fn property_list<T: Copy>(unit: AudioUnit, id: AudioUnitPropertyID, empty: T) -> Vec<T> {
    let Some(bytes) = property_size(unit, id) else { return Vec::new() };
    let mut list = vec![empty; bytes / size_of::<T>()];
    let mut size = u32::try_from(list.len() * size_of::<T>()).unwrap_or(u32::MAX);
    let Some(into) = NonNull::new(list.as_mut_ptr().cast::<c_void>()) else { return Vec::new() };
    let status = unsafe { AudioUnitGetProperty(unit, id, kAudioUnitScope_Global, FIRST_ELEMENT, into, NonNull::from(&mut size)) };
    if status != NO_ERROR {
        return Vec::new();
    }
    list.truncate(size as usize / size_of::<T>());
    list
}

fn about(unit: AudioUnit, id: u32) -> UnitParameter {
    UnitParameter { unit, id, scope: kAudioUnitScope_Global, element: FIRST_ELEMENT }
}

fn listened_for(unit: AudioUnit) -> Vec<UnitEvent> {
    let parameters: Vec<AudioUnitParameterID> = property_list(unit, kAudioUnitProperty_ParameterList, 0);
    let of_parameters = parameters
        .into_iter()
        .flat_map(|id| [VALUE_CHANGED, GESTURE_BEGAN, GESTURE_ENDED].map(|kind| UnitEvent { kind, about: about(unit, id) }));
    let of_the_whole = [kAudioUnitProperty_ClassInfo, kAudioUnitProperty_PresentPreset, kAudioUnitProperty_ParameterList]
        .map(|id| UnitEvent { kind: PROPERTY_CHANGED, about: about(unit, id) });
    of_parameters.chain(of_the_whole).collect()
}

pub struct Listening {
    listener: Listener,
    heard: *mut Mutex<Vec<Edit>>,
}

impl Listening {
    pub fn on_this_thread(unit: AudioUnit) -> Option<Listening> {
        let heard = Box::into_raw(Box::new(Mutex::new(Vec::new())));
        let mut listener: Listener = null_mut();
        let status = unsafe {
            AUEventListenerCreate(on_heard, heard.cast::<c_void>(), CFRunLoopGetCurrent(), default_mode(), REPORTED_EVERY_SECONDS, EVERY_CHANGE, &mut listener)
        };
        if status != NO_ERROR || listener.is_null() {
            drop(unsafe { Box::from_raw(heard) });
            return None;
        }
        let listening = Listening { listener, heard };
        for event in listened_for(unit) {
            let _a_control_that_cannot_be_heard_is_left_out = unsafe { AUEventListenerAddEventType(listener, null_mut(), &event) };
        }
        Some(listening)
    }

    pub fn edits(&self) -> Vec<Edit> {
        let heard = unsafe { &*self.heard };
        std::mem::take(&mut *heard.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        let _a_disposal_has_nothing_to_report = unsafe { AUListenerDispose(self.listener) };
        drop(unsafe { Box::from_raw(self.heard) });
    }
}

pub(super) fn turned(unit: AudioUnit, id: u32, value: f32) -> OsStatus {
    unsafe { AUParameterSet(null_mut(), null_mut(), &about(unit, id), value, 0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUTOFF: u32 = 7;

    #[test]
    fn a_gesture_begun_on_a_knob_says_which_knob_the_hand_took_hold_of_and_opens_a_step() {
        assert_eq!(edits_of(GESTURE_BEGAN, CUTOFF), vec![Edit::Grabbed(CUTOFF), Edit::Began]);
    }

    #[test]
    fn a_value_changed_or_a_gesture_ended_names_no_knob_taken_hold_of() {
        assert_eq!(edits_of(VALUE_CHANGED, CUTOFF), vec![Edit::Changed]);
        assert_eq!(edits_of(GESTURE_ENDED, CUTOFF), vec![Edit::Ended]);
    }

    #[test]
    fn a_property_changed_is_a_relisting_for_the_parameter_list_and_a_replacement_for_any_other() {
        assert_eq!(edits_of(PROPERTY_CHANGED, kAudioUnitProperty_ParameterList), vec![Edit::Relisted]);
        assert_eq!(edits_of(PROPERTY_CHANGED, kAudioUnitProperty_ClassInfo), vec![Edit::Replaced]);
    }
}
