use std::ffi::c_void;
use std::ptr::{NonNull, null};

use objc2_audio_toolbox::{AUPreset, AudioUnit, AudioUnitSetProperty, kAudioUnitProperty_FactoryPresets, kAudioUnitProperty_PresentPreset, kAudioUnitScope_Global};
use objc2_core_foundation::{CFArray, CFRetained, CFString};

use super::property::{FIRST_ELEMENT, NO_ERROR, OsStatus, read, size_of_u32};
use crate::plugin::Preset;

fn borrowed_text(name: *const CFString) -> String {
    unsafe { name.as_ref() }.map(ToString::to_string).unwrap_or_default()
}

fn owned_text(name: *const CFString) -> String {
    NonNull::new(name.cast_mut()).map(|name| unsafe { CFRetained::from_raw(name) }.to_string()).unwrap_or_default()
}

fn preset_at(list: &CFArray, at: isize) -> Option<Preset> {
    let preset = unsafe { list.value_at_index(at).cast::<AUPreset>().as_ref() }?;
    Some(Preset { number: preset.presetNumber, name: borrowed_text(preset.presetName) })
}

pub fn factory_presets(unit: AudioUnit) -> Vec<Preset> {
    let mut list: *const CFArray = null();
    if read(unit, kAudioUnitProperty_FactoryPresets, &mut list) != NO_ERROR {
        return Vec::new();
    }
    let Some(list) = NonNull::new(list.cast_mut()) else { return Vec::new() };
    let list = unsafe { CFRetained::from_raw(list) };
    (0..list.count()).filter_map(|at| preset_at(&list, at)).collect()
}

pub fn present_preset(unit: AudioUnit) -> Option<Preset> {
    let mut preset = AUPreset { presetNumber: 0, presetName: null() };
    let status = read(unit, kAudioUnitProperty_PresentPreset, &mut preset);
    let name = owned_text(preset.presetName);
    (status == NO_ERROR).then_some(Preset { number: preset.presetNumber, name })
}

pub fn picked(unit: AudioUnit, preset: &Preset) -> OsStatus {
    let name = CFString::from_str(&preset.name);
    let chosen = AUPreset { presetNumber: preset.number, presetName: CFRetained::as_ptr(&name).as_ptr() };
    unsafe {
        AudioUnitSetProperty(
            unit,
            kAudioUnitProperty_PresentPreset,
            kAudioUnitScope_Global,
            FIRST_ELEMENT,
            (&raw const chosen).cast::<c_void>(),
            size_of_u32::<AUPreset>(),
        )
    }
}
