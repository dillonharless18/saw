use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::own_data::{own_data, with_own_data};
use crate::plugin::Plugin;
use crate::property_list::{ASCII_STRING, Layout, UTF16_STRING, layout, sized_object, string_object, with_object_replaced};
use crate::which_sound::{lines, quoted_list, readable_text};

pub const DEEPEST_FOLDER: usize = 8;
pub const NO_SUCH_SOUND: &str = "SAW probe - no such sound";
const SHORTEST_EXTENSION: usize = 2;
const LONGEST_EXTENSION: usize = 5;
const FOLDER_BETWEEN: &str = " › ";
const NUMBER_ENDS_WITH: &str = "__";
const CHARACTERS_A_TOKEN: usize = 4;
const LENGTH_SIZES: [usize; 3] = [4, 2, 1];
const DELIMITERS: [(u8, u8); 3] = [(b'"', b'"'), (b'\'', b'\''), (b'>', b'<')];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundFile {
    pub path: String,
    pub folders: Vec<String>,
    pub name: String,
}

fn name_and_extension(file_name: &str) -> Option<(&str, &str)> {
    let (name, extension) = file_name.rsplit_once('.')?;
    let extension_fits = (SHORTEST_EXTENSION..=LONGEST_EXTENSION).contains(&extension.len())
        && extension.chars().all(|character| character.is_ascii_alphanumeric())
        && extension.chars().any(|character| character.is_ascii_alphabetic());
    (extension_fits && !name.trim().is_empty()).then_some((name, extension))
}

fn file_name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, file_name)| file_name)
}

pub fn extension_of(path: &str) -> Option<&str> {
    name_and_extension(file_name_of(path)).map(|(_, extension)| extension)
}

fn looks_like_a_sound_path(piece: &str) -> bool {
    piece.contains('/') && !piece.contains("://") && extension_of(piece).is_some()
}

pub fn sound_paths_in(state: &[u8]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    readable_text(state).into_iter().filter(|piece| looks_like_a_sound_path(piece) && seen.insert(piece.clone())).collect()
}

fn shown_folder(folder: &str) -> &str {
    let unnumbered = folder.trim_start_matches(|character: char| character.is_ascii_digit());
    match unnumbered.strip_prefix(NUMBER_ENDS_WITH) {
        Some(rest) if unnumbered.len() < folder.len() => rest,
        _ => folder,
    }
}

pub fn sound_file(path: &str) -> Option<SoundFile> {
    let (name, _) = name_and_extension(file_name_of(path))?;
    let folders = path.rsplit_once('/').map_or_else(Vec::new, |(folders, _)| folders.split('/').map(|folder| shown_folder(folder).to_string()).collect());
    Some(SoundFile { path: path.to_string(), folders, name: name.to_string() })
}

pub fn name_of(path: &str) -> String {
    sound_file(path).map_or_else(|| path.to_string(), |sound| sound.name)
}

fn by_folder(files: &[SoundFile]) -> BTreeMap<String, Vec<&str>> {
    let mut grouped: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for file in files {
        grouped.entry(file.folders.join(FOLDER_BETWEEN)).or_default().push(&file.name);
    }
    grouped.values_mut().for_each(|names| names.sort_unstable());
    grouped
}

pub fn listing(files: &[SoundFile]) -> String {
    by_folder(files).iter().map(|(folder, names)| format!("{folder}: {}\n", names.join("; "))).collect()
}

pub fn summary(files: &[SoundFile]) -> String {
    by_folder(files).iter().map(|(folder, names)| format!("{folder} ({})\n", names.len())).collect()
}

pub fn estimated_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(CHARACTERS_A_TOKEN)
}

pub fn another_sound<'files>(files: &'files [SoundFile], present: &str) -> Option<&'files SoundFile> {
    let folders = sound_file(present).map(|sound| sound.folders);
    let others = || files.iter().filter(|file| file.path != present);
    others().find(|file| Some(&file.folders) == folders.as_ref()).or_else(|| others().next())
}

pub fn missing_beside(present: &str) -> String {
    let extension = extension_of(present).map_or_else(String::new, |extension| format!(".{extension}"));
    match present.rsplit_once('/') {
        Some((folder, _)) => format!("{folder}/{NO_SUCH_SOUND}{extension}"),
        None => format!("{NO_SUCH_SOUND}{extension}"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSwitched {
    NotFound,
    MoreThanOnce(usize),
    UnknownShape,
    Unwritable,
}

impl fmt::Display for NotSwitched {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotSwitched::NotFound => f.write_str("the sound's path is not in the plugin's own data"),
            NotSwitched::MoreThanOnce(times) => write!(f, "the sound's path is in the plugin's own data {times} times, so which to change is not known"),
            NotSwitched::UnknownShape => f.write_str("the sound's path sits neither between quotes or tags, nor after its own length, nor as a string in a property list"),
            NotSwitched::Unwritable => f.write_str("the edited state could not be written back"),
        }
    }
}

fn xml_escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

fn escaped_between(text: &str, delimiter: u8) -> String {
    let escaped = text.replace('&', "&amp;").replace('<', "&lt;");
    match delimiter {
        b'"' => escaped.replace('"', "&quot;"),
        b'\'' => escaped.replace('\'', "&apos;"),
        _ => escaped,
    }
}

fn positions(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    if needle.is_empty() {
        return Vec::new();
    }
    haystack.windows(needle.len()).enumerate().filter(|(_, window)| *window == needle).map(|(at, _)| at).collect()
}

fn string_at(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let (kind, length, start) = sized_object(bytes, at)?;
    match kind {
        ASCII_STRING => Some((String::from_utf8_lossy(bytes.get(start..start.checked_add(length)?)?).into_owned(), start + length)),
        UTF16_STRING => {
            let ends = start.checked_add(length.checked_mul(size_of::<u16>())?)?;
            let units: Vec<u16> = bytes.get(start..ends)?.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
            Some((String::from_utf16_lossy(&units), ends))
        }
        _ => None,
    }
}

fn in_property_list(own: &[u8], layout: &Layout, old: &str, new: &str) -> Result<Vec<u8>, NotSwitched> {
    let found: Vec<(usize, usize)> = layout.offsets.iter().filter_map(|at| string_at(own, *at).filter(|(text, _)| text == old).map(|(_, ends)| (*at, ends))).collect();
    match found.as_slice() {
        [] => Err(NotSwitched::NotFound),
        [(at, ends)] => with_object_replaced(own, layout, *at, *ends, &string_object(new)).ok_or(NotSwitched::Unwritable),
        more => Err(NotSwitched::MoreThanOnce(more.len())),
    }
}

fn length_read(bytes: &[u8], little_endian: bool) -> usize {
    let fold = |value: usize, byte: &u8| (value << 8) | usize::from(*byte);
    if little_endian { bytes.iter().rev().fold(0, fold) } else { bytes.iter().fold(0, fold) }
}

fn length_written(length: usize, size: usize, little_endian: bool) -> Option<Vec<u8>> {
    (size >= size_of::<usize>() || length >> (8 * size) == 0).then_some(())?;
    let big: Vec<u8> = (0..size).rev().map(|byte| (length >> (8 * byte)) as u8).collect();
    Some(if little_endian { big.into_iter().rev().collect() } else { big })
}

fn spliced(own: &[u8], from: usize, to: usize, with: &[u8]) -> Vec<u8> {
    [&own[..from], with, &own[to..]].concat()
}

fn between_delimiters(own: &[u8], at: usize, length: usize, new: &str, escaped: bool) -> Option<Vec<u8>> {
    let (before, after) = (*own.get(at.checked_sub(1)?)?, *own.get(at + length)?);
    let (opening, _) = DELIMITERS.into_iter().find(|delimiters| *delimiters == (before, after))?;
    let text = if escaped { xml_escaped(new) } else { escaped_between(new, opening) };
    Some(spliced(own, at, at + length, text.as_bytes()))
}

fn after_its_length(own: &[u8], at: usize, length: usize, new: &str) -> Option<Result<Vec<u8>, NotSwitched>> {
    for size in LENGTH_SIZES {
        let Some(starts) = at.checked_sub(size) else { continue };
        for little_endian in [true, false] {
            if length_read(&own[starts..at], little_endian) == length {
                let written = length_written(new.len(), size, little_endian).map(|prefix| spliced(own, starts, at + length, &[prefix, new.as_bytes().to_vec()].concat()));
                return Some(written.ok_or(NotSwitched::Unwritable));
            }
        }
    }
    None
}

fn in_raw_data(own: &[u8], old: &str, new: &str) -> Result<Vec<u8>, NotSwitched> {
    let escaped_old = xml_escaped(old);
    let forms: Vec<(&str, bool)> = if escaped_old == old { vec![(old, false)] } else { vec![(old, false), (escaped_old.as_str(), true)] };
    let found: Vec<(usize, usize, bool)> = forms.iter().flat_map(|(form, escaped)| positions(own, form.as_bytes()).into_iter().map(move |at| (at, form.len(), *escaped))).collect();
    let [(at, length, escaped)] = found.as_slice() else {
        return Err(if found.is_empty() { NotSwitched::NotFound } else { NotSwitched::MoreThanOnce(found.len()) });
    };
    between_delimiters(own, *at, *length, new, *escaped)
        .map(Ok)
        .or_else(|| (!escaped).then(|| after_its_length(own, *at, *length, new)).flatten())
        .unwrap_or(Err(NotSwitched::UnknownShape))
}

pub fn with_sound_path(state: &[u8], old: &str, new: &str) -> Result<Vec<u8>, NotSwitched> {
    let own = own_data(state);
    let switched = match layout(own) {
        Some(nested) => in_property_list(own, &nested, old, new)?,
        None => in_raw_data(own, old, new)?,
    };
    with_own_data(state, &switched).ok_or(NotSwitched::Unwritable)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Load {
    NotWritten(NotSwitched),
    Refused(String),
    Took { paths: Vec<String>, window: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PutBack {
    Exactly,
    SameSound,
    Not { paths: Vec<String> },
    Refused(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probed {
    pub another: String,
    pub missing: String,
    pub to_another: Load,
    pub to_missing: Load,
    pub put_back: PutBack,
    pub window_after_put_back: String,
}

fn loaded(plugin: &mut dyn Plugin, state: &[u8], settle: &mut dyn FnMut(&dyn Plugin)) -> Result<Vec<u8>, String> {
    plugin.set_state(state).map_err(|refused| refused.0)?;
    settle(&*plugin);
    plugin.state().map_err(|refused| format!("it loaded, then gave no saved state: {refused}"))
}

fn load_naming(plugin: &mut dyn Plugin, from: &[u8], present: &str, wanted: &str, settle: &mut dyn FnMut(&dyn Plugin), seen: &mut dyn FnMut(&str) -> String) -> Load {
    let written = match with_sound_path(from, present, wanted) {
        Ok(written) => written,
        Err(not_switched) => return Load::NotWritten(not_switched),
    };
    match loaded(plugin, &written, settle) {
        Ok(now) => Load::Took { paths: sound_paths_in(&now), window: seen(&name_of(wanted)) },
        Err(refused) => Load::Refused(refused),
    }
}

fn put_back(plugin: &mut dyn Plugin, from: &[u8], settle: &mut dyn FnMut(&dyn Plugin)) -> PutBack {
    match loaded(plugin, from, settle) {
        Ok(now) if now == from => PutBack::Exactly,
        Ok(now) if sound_paths_in(&now) == sound_paths_in(from) => PutBack::SameSound,
        Ok(now) => PutBack::Not { paths: sound_paths_in(&now) },
        Err(refused) => PutBack::Refused(refused),
    }
}

pub fn switch_probe(plugin: &mut dyn Plugin, from: &[u8], present: &str, another: &str, missing: &str, settle: &mut dyn FnMut(&dyn Plugin), seen: &mut dyn FnMut(&str) -> String) -> Probed {
    let to_another = load_naming(plugin, from, present, another, settle, seen);
    let to_missing = load_naming(plugin, from, present, missing, settle, seen);
    let put_back = put_back(plugin, from, settle);
    let window_after_put_back = if matches!(put_back, PutBack::Refused(_)) { String::new() } else { seen(&name_of(present)) };
    Probed { another: another.to_string(), missing: missing.to_string(), to_another, to_missing, put_back, window_after_put_back }
}

fn hidden(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|its| its.to_string_lossy().eq_ignore_ascii_case(extension))
}

fn relative(path: &Path, root: &Path) -> Option<String> {
    let parts: Vec<String> = path.strip_prefix(root).ok()?.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
    Some(parts.join("/"))
}

fn walked(folder: &Path, root: &Path, extension: &str, depth: usize, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let (path, Ok(kind)) = (entry.path(), entry.file_type()) else { continue };
        if hidden(&entry.file_name()) {
            continue;
        }
        if kind.is_dir() && depth < DEEPEST_FOLDER {
            walked(&path, root, extension, depth + 1, found);
        } else if kind.is_file() && has_extension(&path, extension) {
            found.extend(relative(&path, root));
        }
    }
}

pub fn listed_under(root: &Path, extension: &str) -> io::Result<Vec<String>> {
    fs::read_dir(root)?;
    let mut found = Vec::new();
    walked(root, root, extension, 1, &mut found);
    found.sort_unstable();
    Ok(found)
}

pub fn root_holding(candidates: &[PathBuf], path: &str) -> Option<PathBuf> {
    candidates.iter().find(|root| root.join(path).is_file()).cloned()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Findings {
    pub plugin: String,
    pub paths: Vec<String>,
    pub root: Result<String, Vec<String>>,
    pub sounds: Vec<SoundFile>,
    pub probed: Option<Probed>,
}

fn paths_words(paths: &[String]) -> String {
    if paths.is_empty() { "names no sound file".to_string() } else { format!("now names {}", quoted_list(paths)) }
}

fn load_words(load: &Load) -> String {
    match load {
        Load::NotWritten(not_switched) => format!("not written, so not loaded: {not_switched}"),
        Load::Refused(refused) => format!("the plugin refused: {refused}"),
        Load::Took { paths, window } => format!("the plugin took it; the saved state {}; the window showed it: {}", paths_words(paths), answer(window)),
    }
}

fn answer(typed: &str) -> &str {
    if typed.trim().is_empty() { "not answered" } else { typed.trim() }
}

fn put_back_words(probed: &Probed) -> String {
    let window = format!("; the window showed it: {}", answer(&probed.window_after_put_back));
    match &probed.put_back {
        PutBack::Exactly => format!("exactly, byte for byte{window}"),
        PutBack::SameSound => format!("on the same sound, but the saved state is not byte for byte the same{window}"),
        PutBack::Not { paths } => format!("NOT put back: the saved state {}{window}", paths_words(paths)),
        PutBack::Refused(refused) => format!("NOT put back: the plugin refused: {refused}"),
    }
}

fn folder_count(files: &[SoundFile]) -> usize {
    files.iter().map(|file| &file.folders).collect::<BTreeSet<_>>().len()
}

fn sizes(text: &str) -> String {
    format!("{} characters, about {} tokens", text.chars().count(), estimated_tokens(text))
}

fn listing_section(text: &mut String, findings: &Findings) {
    let (whole, counts) = (listing(&findings.sounds), summary(&findings.sounds));
    let extension = findings.paths.first().and_then(|path| extension_of(path)).map_or_else(String::new, |extension| format!(", with the extension .{extension}"));
    let _writing_to_a_string_cannot_fail = writeln!(
        text,
        "3. Sounds listed by file name: {} in {} folders{extension}\n  Whole listing: {}\n  Folders with counts: {}",
        findings.sounds.len(),
        folder_count(&findings.sounds),
        sizes(&whole),
        sizes(&counts)
    );
    lines(text, counts.lines().map(ToString::to_string).collect::<Vec<_>>().into_iter());
}

fn not_tried_because(findings: &Findings) -> &'static str {
    if findings.paths.is_empty() {
        "the saved state names no sound file"
    } else if findings.root.is_err() {
        "the sound folder was not found"
    } else {
        "no other sound is listed"
    }
}

fn probe_sections(text: &mut String, findings: &Findings) {
    let Some(probed) = &findings.probed else {
        let _writing_to_a_string_cannot_fail = writeln!(text, "4. Not tried: {}", not_tried_because(findings));
        return;
    };
    let _writing_to_a_string_cannot_fail = write!(
        text,
        "4. Switching to \"{}\": {}\n5. A file that is not there (\"{}\"): {}\n6. Your sound put back: {}\n",
        name_of(&probed.another),
        load_words(&probed.to_another),
        name_of(&probed.missing),
        load_words(&probed.to_missing),
        put_back_words(probed)
    );
}

pub fn report(findings: &Findings) -> String {
    let mut text = format!("{}\n\n1. Sound files named in the saved state: {}\n", findings.plugin, quoted_list(&findings.paths));
    let root = match &findings.root {
        Ok(root) => root.clone(),
        Err(tried) => format!("not found in {}; run again with --root \"<the folder>\"", quoted_list(tried)),
    };
    let _writing_to_a_string_cannot_fail = writeln!(text, "2. The sound folder: {root}");
    listing_section(&mut text, findings);
    probe_sections(&mut text, findings);
    text
}
