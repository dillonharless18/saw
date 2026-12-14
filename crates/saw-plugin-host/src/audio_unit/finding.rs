use std::ptr::{NonNull, null, null_mut};

use objc2_audio_toolbox::{
    AudioComponent, AudioComponentCopyName, AudioComponentDescription, AudioComponentFindNext,
    AudioComponentGetDescription, kAudioUnitType_Effect, kAudioUnitType_MusicDevice,
};
use objc2_core_foundation::{CFRetained, CFString};

use super::FORMAT;
use super::codes::{ComponentCodes, code_text};
use super::property::NO_ERROR;
use crate::found::{Found, PluginKind};

const MAKER_SEPARATOR: &str = ":";

pub fn id_of(codes: ComponentCodes) -> Option<String> {
    let [kind, subtype, manufacturer] = [codes.kind, codes.subtype, codes.manufacturer].map(code_text);
    Some(format!("{}:{}:{}:{}", FORMAT.prefix, kind?, subtype?, manufacturer?))
}

pub fn maker_and_name(full: &str, codes: ComponentCodes) -> (String, String) {
    match full.split_once(MAKER_SEPARATOR) {
        Some((maker, name)) if !maker.trim().is_empty() && !name.trim().is_empty() => (maker.trim().to_string(), name.trim().to_string()),
        _ if !full.trim().is_empty() => (code_text(codes.manufacturer).unwrap_or_default(), full.trim().to_string()),
        _ => (code_text(codes.manufacturer).unwrap_or_default(), code_text(codes.subtype).unwrap_or_default()),
    }
}

const LISTED: [(u32, PluginKind); 2] = [(kAudioUnitType_MusicDevice, PluginKind::Instrument), (kAudioUnitType_Effect, PluginKind::Effect)];

pub fn kind_of(codes: ComponentCodes) -> Option<PluginKind> {
    LISTED
        .into_iter()
        .find_map(|(kind, plugin_kind)| (kind == codes.kind).then_some(plugin_kind))
}

pub fn found_as(codes: ComponentCodes, full_name: &str) -> Option<Found> {
    let (maker, name) = maker_and_name(full_name, codes);
    Some(Found { id: id_of(codes)?, name, maker, kind: kind_of(codes)? })
}

fn every_kind_of(kind: u32) -> AudioComponentDescription {
    AudioComponentDescription { componentType: kind, componentSubType: 0, componentManufacturer: 0, componentFlags: 0, componentFlagsMask: 0 }
}

fn codes_of_component(component: AudioComponent) -> Option<ComponentCodes> {
    let mut description = every_kind_of(0);
    let status = unsafe { AudioComponentGetDescription(component, NonNull::from(&mut description)) };
    (status == NO_ERROR).then_some(ComponentCodes {
        kind: description.componentType,
        subtype: description.componentSubType,
        manufacturer: description.componentManufacturer,
    })
}

fn full_name_of(component: AudioComponent) -> String {
    let mut name: *const CFString = null();
    let status = unsafe { AudioComponentCopyName(component, NonNull::from(&mut name)) };
    match NonNull::new(name.cast_mut()) {
        Some(name) if status == NO_ERROR => unsafe { CFRetained::from_raw(name) }.to_string(),
        _ => String::new(),
    }
}

pub fn installed() -> Vec<Found> {
    LISTED.into_iter().flat_map(|(kind, _)| every_installed(kind)).collect()
}

fn every_installed(kind: u32) -> Vec<Found> {
    let wanted = every_kind_of(kind);
    let mut found = Vec::new();
    let mut component: AudioComponent = null_mut();
    loop {
        component = unsafe { AudioComponentFindNext(component, NonNull::from(&wanted)) };
        if component.is_null() {
            return found;
        }
        found.extend(codes_of_component(component).and_then(|codes| found_as(codes, &full_name_of(component))));
    }
}
