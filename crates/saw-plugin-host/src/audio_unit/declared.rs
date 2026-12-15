use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use objc2_core_foundation::{CFArray, CFData, CFDictionary, CFPropertyListCreateWithData, CFRetained, CFString, CFType};

use super::codes::{ComponentCodes, four_char_code};

const NO_OPTIONS: usize = 0;
const COMPONENTS_KEY: &str = "AudioComponents";
const TYPE_KEY: &str = "type";
const SUBTYPE_KEY: &str = "subtype";
const MANUFACTURER_KEY: &str = "manufacturer";
const TAGS_KEY: &str = "tags";
const BUNDLE_EXTENSION: &str = "component";
const INFO_PLIST: [&str; 2] = ["Contents", "Info.plist"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    pub codes: ComponentCodes,
    pub tags: Vec<String>,
}

type Dictionary = CFDictionary<CFString, CFType>;

fn property_list_of(bytes: &[u8]) -> Option<CFRetained<CFType>> {
    let data = CFData::from_bytes(bytes);
    unsafe { CFPropertyListCreateWithData(None, Some(&data), NO_OPTIONS, null_mut(), null_mut()) }
}

fn dictionary_of(value: CFRetained<CFType>) -> Option<CFRetained<Dictionary>> {
    let dictionary = value.downcast::<CFDictionary>().ok()?;
    Some(unsafe { CFRetained::cast_unchecked(dictionary) })
}

fn array_of(value: CFRetained<CFType>) -> Option<CFRetained<CFArray<CFType>>> {
    let array = value.downcast::<CFArray>().ok()?;
    Some(unsafe { CFRetained::cast_unchecked(array) })
}

fn value_in(dictionary: &Dictionary, key: &str) -> Option<CFRetained<CFType>> {
    dictionary.get(&CFString::from_str(key))
}

fn text_of(value: CFRetained<CFType>) -> Option<String> {
    value.downcast::<CFString>().ok().map(|text| text.to_string())
}

fn code_in(dictionary: &Dictionary, key: &str) -> Option<u32> {
    four_char_code(&text_of(value_in(dictionary, key)?)?)
}

fn tags_in(dictionary: &Dictionary) -> Vec<String> {
    value_in(dictionary, TAGS_KEY).and_then(array_of).map(|tags| tags.iter().filter_map(text_of).collect()).unwrap_or_default()
}

fn component_declared(entry: CFRetained<CFType>) -> Option<Declared> {
    let entry = dictionary_of(entry)?;
    let codes = ComponentCodes { kind: code_in(&entry, TYPE_KEY)?, subtype: code_in(&entry, SUBTYPE_KEY)?, manufacturer: code_in(&entry, MANUFACTURER_KEY)? };
    Some(Declared { codes, tags: tags_in(&entry) })
}

pub fn components_declared(info_plist: &[u8]) -> Vec<Declared> {
    let components = property_list_of(info_plist).and_then(dictionary_of).and_then(|list| value_in(&list, COMPONENTS_KEY)).and_then(array_of);
    components.map(|components| components.iter().filter_map(component_declared).collect()).unwrap_or_default()
}

pub fn tags_for(declared: &[Declared], codes: ComponentCodes) -> Vec<String> {
    declared.iter().find(|component| component.codes == codes).map(|component| component.tags.clone()).unwrap_or_default()
}

fn bundles_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|extension| extension == BUNDLE_EXTENSION)).collect()
}

fn info_plist_of(bundle: &Path) -> PathBuf {
    INFO_PLIST.iter().fold(bundle.to_path_buf(), |path, part| path.join(part))
}

pub fn declared_in(folders: &[PathBuf]) -> Vec<Declared> {
    folders
        .iter()
        .flat_map(|folder| bundles_in(folder))
        .filter_map(|bundle| fs::read(info_plist_of(&bundle)).ok())
        .flat_map(|bytes| components_declared(&bytes))
        .collect()
}
