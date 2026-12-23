use std::ffi::CStr;
use std::mem::zeroed;
use std::ptr::{NonNull, null, null_mut};

use objc2_audio_toolbox::{
    AudioUnit, AudioUnitGetParameter, AudioUnitGetProperty, AudioUnitGetPropertyInfo, AudioUnitParameterID, AudioUnitParameterInfo, AudioUnitParameterOptions,
    AudioUnitParameterUnit, kAudioUnitProperty_ParameterInfo, kAudioUnitProperty_ParameterList, kAudioUnitProperty_ParameterValueStrings,
    kAudioUnitScope_Global,
};
use objc2_core_foundation::{CFArray, CFRetained, CFString};

use super::property::{FIRST_ELEMENT, NO_ERROR, read_in, size_of_u32};
use crate::plugin::{ON_OR_OFF, Parameter};

fn parameter_ids(unit: AudioUnit) -> Vec<AudioUnitParameterID> {
    let mut size = 0_u32;
    let status = unsafe { AudioUnitGetPropertyInfo(unit, kAudioUnitProperty_ParameterList, kAudioUnitScope_Global, FIRST_ELEMENT, &raw mut size, null_mut()) };
    let count = (size / size_of_u32::<AudioUnitParameterID>()) as usize;
    if status != NO_ERROR || count == 0 {
        return Vec::new();
    }
    let mut ids = vec![0 as AudioUnitParameterID; count];
    let mut read_size = size;
    let status = unsafe {
        AudioUnitGetProperty(
            unit,
            kAudioUnitProperty_ParameterList,
            kAudioUnitScope_Global,
            FIRST_ELEMENT,
            NonNull::from(ids.as_mut_slice()).cast(),
            NonNull::from(&mut read_size),
        )
    };
    if status != NO_ERROR {
        return Vec::new();
    }
    ids.truncate((read_size / size_of_u32::<AudioUnitParameterID>()) as usize);
    ids
}

fn fixed_name(bytes: &[u8]) -> String {
    CStr::from_bytes_until_nul(bytes).map_or_else(|_| String::from_utf8_lossy(bytes).into_owned(), |name| name.to_string_lossy().into_owned())
}

fn name_of(info: &AudioUnitParameterInfo) -> String {
    let given = info.flags.contains(AudioUnitParameterOptions::Flag_HasCFNameString).then_some(info.cfNameString).filter(|name| !name.is_null());
    match given {
        Some(name) if info.flags.contains(AudioUnitParameterOptions::Flag_CFNameRelease) => unsafe { CFRetained::from_raw(NonNull::new_unchecked(name.cast_mut())) }.to_string(),
        Some(name) => unsafe { &*name }.to_string(),
        None => fixed_name(&info.name.map(|character| character as u8)),
    }
}

fn value_names(unit: AudioUnit, id: AudioUnitParameterID) -> Vec<String> {
    let mut list: *const CFArray = null();
    if read_in(unit, kAudioUnitProperty_ParameterValueStrings, kAudioUnitScope_Global, id, &mut list) != NO_ERROR {
        return Vec::new();
    }
    let Some(list) = NonNull::new(list.cast_mut()) else { return Vec::new() };
    let list = unsafe { CFRetained::from_raw(list) };
    (0..list.count())
        .filter_map(|at| unsafe { list.value_at_index(at).cast::<CFString>().as_ref() }.map(ToString::to_string))
        .collect()
}

fn value_of(unit: AudioUnit, id: AudioUnitParameterID) -> Option<f32> {
    let mut value = 0.0_f32;
    let status = unsafe { AudioUnitGetParameter(unit, id, kAudioUnitScope_Global, FIRST_ELEMENT, NonNull::from(&mut value)) };
    (status == NO_ERROR).then_some(value)
}

fn custom_unit(info: &AudioUnitParameterInfo) -> String {
    let Some(name) = NonNull::new(info.unitName.cast_mut()) else { return String::new() };
    if info.flags.contains(AudioUnitParameterOptions::Flag_CFNameRelease) {
        unsafe { CFRetained::from_raw(name) }.to_string()
    } else {
        unsafe { name.as_ref() }.to_string()
    }
}

fn unit_words(info: &AudioUnitParameterInfo) -> String {
    let words = match info.unit {
        AudioUnitParameterUnit::Boolean => ON_OR_OFF,
        AudioUnitParameterUnit::Percent | AudioUnitParameterUnit::EqualPowerCrossfade => "%",
        AudioUnitParameterUnit::Seconds => "s",
        AudioUnitParameterUnit::Milliseconds => "ms",
        AudioUnitParameterUnit::SampleFrames => "frames",
        AudioUnitParameterUnit::Phase | AudioUnitParameterUnit::Degrees => "degrees",
        AudioUnitParameterUnit::Rate => "rate",
        AudioUnitParameterUnit::Hertz => "Hz",
        AudioUnitParameterUnit::Cents | AudioUnitParameterUnit::AbsoluteCents => "cents",
        AudioUnitParameterUnit::RelativeSemiTones => "semitones",
        AudioUnitParameterUnit::MIDINoteNumber => "MIDI note",
        AudioUnitParameterUnit::MIDIController => "MIDI controller value",
        AudioUnitParameterUnit::Decibels | AudioUnitParameterUnit::MixerFaderCurve1 => "dB",
        AudioUnitParameterUnit::LinearGain => "gain",
        AudioUnitParameterUnit::Pan => "pan",
        AudioUnitParameterUnit::Meters => "metres",
        AudioUnitParameterUnit::Octaves => "octaves",
        AudioUnitParameterUnit::BPM => "BPM",
        AudioUnitParameterUnit::Beats => "beats",
        AudioUnitParameterUnit::Ratio => "ratio",
        AudioUnitParameterUnit::CustomUnit => return custom_unit(info),
        _ => "",
    };
    words.to_string()
}

fn info_of(unit: AudioUnit, id: AudioUnitParameterID) -> Option<AudioUnitParameterInfo> {
    let mut info: AudioUnitParameterInfo = unsafe { zeroed() };
    (read_in(unit, kAudioUnitProperty_ParameterInfo, kAudioUnitScope_Global, id, &mut info) == NO_ERROR).then_some(info)
}

fn parameter(unit: AudioUnit, id: AudioUnitParameterID) -> Option<Parameter> {
    let info = info_of(unit, id)?;
    let value = value_of(unit, id)?;
    let indexed = info.unit == AudioUnitParameterUnit::Indexed;
    Some(Parameter {
        id,
        name: name_of(&info),
        value,
        least: info.minValue,
        most: info.maxValue,
        unit: unit_words(&info),
        writable: info.flags.contains(AudioUnitParameterOptions::Flag_IsWritable),
        logarithmic: info.flags.intersection(AudioUnitParameterOptions::Flag_DisplayMask) == AudioUnitParameterOptions::Flag_DisplayLogarithmic,
        can_ramp: info.flags.contains(AudioUnitParameterOptions::Flag_CanRamp),
        value_names: if indexed { value_names(unit, id) } else { Vec::new() },
    })
}

pub fn parameters(unit: AudioUnit) -> Vec<Parameter> {
    parameter_ids(unit).into_iter().filter_map(|id| parameter(unit, id)).collect()
}
