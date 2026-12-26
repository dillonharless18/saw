use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use saw_core::{StressesToKeep, WordStresses};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::kept_file::{text_within, text_written};
use crate::{AppState, backups, files, lock};

const LEARNED_NAME: &str = "word-stresses";
const LEARNED_FILE: &str = "word-stresses.json";
const FORMAT: &str = "saw-word-stresses";
const VERSION: u32 = 1;
const MOST_BYTES: u64 = 1024 * 1024;
const MOST_SET_ASIDE_IN_A_DAY: u32 = 99;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Cause {
    Damaged,
    Newer,
    Unwritable,
    NoFolder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListTrouble {
    pub(crate) cause: Cause,
    pub(crate) why: String,
    pub(crate) file: String,
    pub(crate) in_finder: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum NotKept {
    Trouble(ListTrouble),
    Refused(String),
}

impl From<ListTrouble> for NotKept {
    fn from(trouble: ListTrouble) -> Self {
        NotKept::Trouble(trouble)
    }
}

impl From<String> for NotKept {
    fn from(why: String) -> Self {
        NotKept::Refused(why)
    }
}

impl fmt::Display for NotKept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotKept::Trouble(trouble) => f.write_str(&trouble.why),
            NotKept::Refused(why) => f.write_str(why),
        }
    }
}

#[derive(Default)]
pub(crate) struct LearnedStresses {
    file: OnceLock<PathBuf>,
    keeping: Mutex<()>,
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct LearnedFile {
    format: String,
    version: u32,
    learned: WordStresses,
}

pub(crate) fn learned_file_in(config: &Path) -> PathBuf {
    config.join(LEARNED_FILE)
}

impl LearnedStresses {
    pub(crate) fn kept_in(&self, file: PathBuf) {
        let _ = self.file.set(file);
    }

    fn file(&self) -> Result<&Path, ListTrouble> {
        self.file.get().map(PathBuf::as_path).ok_or_else(no_folder)
    }

    fn read(&self) -> Result<WordStresses, ListTrouble> {
        learned_in(self.file()?)
    }

    fn kept_with(&self, change: impl FnOnce(&WordStresses) -> WordStresses) -> Result<WordStresses, NotKept> {
        self.changed_with(|now| Ok(change(now)), Ok)
    }

    fn changed_with(
        &self,
        change: impl FnOnce(&WordStresses) -> Result<WordStresses, NotKept>,
        when_too_large: impl FnOnce(WordStresses) -> Result<WordStresses, NotKept>,
    ) -> Result<WordStresses, NotKept> {
        let file = self.file()?;
        let _keeping = lock(&self.keeping, "word stresses")?;
        let now = learned_in(file)?;
        let changed = change(&now)?;
        if changed == now {
            return Ok(now);
        }
        let Some(text) = text_within_what_saw_reads(&changed) else {
            return when_too_large(now);
        };
        text_written(file, &text).map_err(|error| trouble_in(file, Cause::Unwritable, why_not_changed(&error)))?;
        Ok(changed)
    }

    fn started_anew_on(&self, date: &str) -> Result<Option<String>, String> {
        let file = self.file().map_err(|trouble| trouble.why)?;
        let _keeping = lock(&self.keeping, "word stresses")?;
        match learned_in(file) {
            Ok(_) => Ok(None),
            Err(ListTrouble { cause: Cause::Damaged, .. }) => set_aside(file, date).map(Some),
            Err(trouble) => Err(format!("{}, so it is left as it is", trouble.why)),
        }
    }
}

fn text_within_what_saw_reads(learned: &WordStresses) -> Option<String> {
    Some(learned_text(learned)).filter(|text| text.len() as u64 <= MOST_BYTES)
}

const NO_FOLDER: &str = "SAW cannot find its own folder";
const NOT_OURS: &str = "the file is damaged, or is not one SAW made";
const FROM_A_NEWER_SAW: &str = "a newer version of SAW wrote the file";

fn no_folder() -> ListTrouble {
    ListTrouble { cause: Cause::NoFolder, why: NO_FOLDER.to_string(), file: String::new(), in_finder: None }
}

fn trouble_in(file: &Path, cause: Cause, why: String) -> ListTrouble {
    ListTrouble { cause, why, file: path_text(file), in_finder: nearest_that_exists(file).map(path_text) }
}

fn path_text(path: &Path) -> String {
    path.display().to_string()
}

fn nearest_that_exists(file: &Path) -> Option<&Path> {
    file.ancestors().find(|path| path.symlink_metadata().is_ok())
}

fn why_not_opened(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "SAW is not allowed to open the file".to_string(),
        _ => format!("the file could not be opened ({error})"),
    }
}

fn why_not_changed(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "the disk is full".to_string(),
        ErrorKind::PermissionDenied => "SAW is not allowed to change the file or its folder".to_string(),
        ErrorKind::ReadOnlyFilesystem => "the disk cannot be written to".to_string(),
        _ => format!("the file could not be changed ({error})"),
    }
}

enum Unread {
    NotOurs,
    Newer,
}

fn is_from_a_newer_saw(header: &Header) -> bool {
    header.format == FORMAT && header.version > VERSION
}

fn learned_from(text: &str) -> Result<WordStresses, Unread> {
    let header: Header = serde_json::from_str(text).map_err(|_| Unread::NotOurs)?;
    if is_from_a_newer_saw(&header) {
        return Err(Unread::Newer);
    }
    if header.format != FORMAT {
        return Err(Unread::NotOurs);
    }
    serde_json::from_str::<LearnedFile>(text).map(|read| read.learned).map_err(|_| Unread::NotOurs)
}

fn header_read_without_holding_the_file(file: &Path) -> Option<Header> {
    serde_json::from_reader(BufReader::new(File::open(file).ok()?)).ok()
}

fn unread_at_its_size(file: &Path) -> Unread {
    match header_read_without_holding_the_file(file) {
        Some(header) if is_from_a_newer_saw(&header) => Unread::Newer,
        _ => Unread::NotOurs,
    }
}

fn trouble_of(file: &Path, unread: Unread) -> ListTrouble {
    match unread {
        Unread::NotOurs => trouble_in(file, Cause::Damaged, NOT_OURS.to_string()),
        Unread::Newer => trouble_in(file, Cause::Newer, FROM_A_NEWER_SAW.to_string()),
    }
}

fn learned_text(learned: &WordStresses) -> String {
    serde_json::to_string_pretty(&LearnedFile { format: FORMAT.to_string(), version: VERSION, learned: learned.clone() })
        .expect("word stresses always turn into JSON")
}

fn learned_in(file: &Path) -> Result<WordStresses, ListTrouble> {
    match text_within(file, MOST_BYTES, "a word stress file") {
        Ok(text) => learned_from(&text).map_err(|unread| trouble_of(file, unread)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(WordStresses::default()),
        Err(error) if error.kind() == ErrorKind::InvalidData => Err(trouble_of(file, unread_at_its_size(file))),
        Err(error) => Err(trouble_in(file, Cause::Damaged, why_not_opened(&error))),
    }
}

fn damaged_names(file: &Path, date: &str) -> impl Iterator<Item = PathBuf> {
    let numbered = (2..=MOST_SET_ASIDE_IN_A_DAY).map(|nth| format!("-{nth}"));
    std::iter::once(String::new()).chain(numbered).map(move |nth| file.with_file_name(format!("{LEARNED_NAME}.damaged-{date}{nth}.json")))
}

fn free_name(file: &Path, date: &str) -> Result<PathBuf, String> {
    damaged_names(file, date)
        .find_map(|name| match name.symlink_metadata() {
            Ok(_) => None,
            Err(error) if error.kind() == ErrorKind::NotFound => Some(Ok(name)),
            Err(error) => Some(Err(why_not_changed(&error))),
        })
        .unwrap_or_else(|| Err(format!("{MOST_SET_ASIDE_IN_A_DAY} damaged lists were already set aside today")))
}

fn set_aside(file: &Path, date: &str) -> Result<String, String> {
    let aside = free_name(file, date)?;
    fs::rename(file, &aside).map_err(|error| why_not_changed(&error))?;
    Ok(aside.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default())
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    if let Some(config) = files::config_folder(app) {
        app.state::<AppState>().learned_stresses.kept_in(learned_file_in(&config));
    }
}

pub(crate) fn word_stresses_kept(state: &AppState, language: &str) -> Result<BTreeMap<String, String>, ListTrouble> {
    Ok(state.learned_stresses.read()?.in_language(language))
}

pub(crate) fn word_stresses_keep(state: &AppState, language: &str, stresses: BTreeMap<String, String>) -> Result<(), NotKept> {
    let keep = StressesToKeep::new(language, stresses)?;
    state.learned_stresses.kept_with(|learned| learned.kept(keep)).map(|_| ())
}

pub(crate) fn word_stress_list_started_anew(state: &AppState, date: &str) -> Result<Option<String>, String> {
    state.learned_stresses.started_anew_on(date)
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(crate) enum WordStressChange {
    Set { word: String, stresses: String },
    Remove { word: String },
    Clear,
}

const LARGER_THAN_SAW_READS: &str = "the list would grow larger than SAW reads: remove some words first";

pub(crate) fn word_stresses_changed(state: &AppState, language: &str, change: WordStressChange) -> Result<BTreeMap<String, String>, NotKept> {
    let changed = state.learned_stresses.changed_with(
        |learned| {
            let changed = match &change {
                WordStressChange::Set { word, stresses } => learned.with_word_set(language, word, stresses),
                WordStressChange::Remove { word } => learned.without_word(language, word),
                WordStressChange::Clear => learned.without_language(language),
            };
            changed.map_err(NotKept::from)
        },
        |_| Err(NotKept::from(LARGER_THAN_SAW_READS.to_string())),
    )?;
    Ok(changed.in_language(language))
}

#[tauri::command]
pub(crate) fn word_stresses(state: tauri::State<'_, AppState>, language: String) -> Result<BTreeMap<String, String>, ListTrouble> {
    word_stresses_kept(&state, &language)
}

#[tauri::command]
pub(crate) fn keep_word_stresses(state: tauri::State<'_, AppState>, language: String, stresses: BTreeMap<String, String>) -> Result<(), NotKept> {
    word_stresses_keep(&state, &language, stresses)
}

#[tauri::command]
pub(crate) fn change_word_stresses(state: tauri::State<'_, AppState>, language: String, change: WordStressChange) -> Result<BTreeMap<String, String>, NotKept> {
    word_stresses_changed(&state, &language, change)
}

#[tauri::command]
pub(crate) fn start_new_word_stress_list(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    word_stress_list_started_anew(&state, &backups::local_time_of(SystemTime::now()).date())
}
