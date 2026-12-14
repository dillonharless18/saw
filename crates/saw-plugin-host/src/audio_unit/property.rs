use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::NonNull;

use objc2_audio_toolbox::{AudioUnit, AudioUnitElement, AudioUnitGetProperty, AudioUnitPropertyID, AudioUnitScope, AudioUnitSetProperty, kAudioUnitScope_Global};

pub type OsStatus = i32;

pub const NO_ERROR: OsStatus = 0;
pub const FIRST_ELEMENT: AudioUnitElement = 0;

pub fn size_of_u32<T>() -> u32 {
    u32::try_from(size_of::<T>()).unwrap_or(u32::MAX)
}

pub fn read_in<T>(unit: AudioUnit, id: AudioUnitPropertyID, scope: AudioUnitScope, element: AudioUnitElement, value: &mut T) -> OsStatus {
    let mut size = size_of_u32::<T>();
    unsafe { AudioUnitGetProperty(unit, id, scope, element, NonNull::from(value).cast::<c_void>(), NonNull::from(&mut size)) }
}

pub fn read<T>(unit: AudioUnit, id: AudioUnitPropertyID, value: &mut T) -> OsStatus {
    read_in(unit, id, kAudioUnitScope_Global, FIRST_ELEMENT, value)
}

pub fn write<T>(unit: AudioUnit, id: AudioUnitPropertyID, scope: AudioUnitScope, value: &T) -> OsStatus {
    unsafe { AudioUnitSetProperty(unit, id, scope, FIRST_ELEMENT, (value as *const T).cast::<c_void>(), size_of_u32::<T>()) }
}
