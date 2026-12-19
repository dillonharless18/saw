use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use saw_core::{Session, StressesToKeep, WordStresses};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::kept_file::{text_within, text_written};
use crate::{AppState, files, lock};

const LEARNED_FILE: &str = "word-stresses.json";
const FORMAT: &str = "saw-word-stresses";
const VERSION: u32 = 1;
const MOST_BYTES: u64 = 1024 * 1024;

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

    fn file(&self) -> Result<&Path, String> {
        self.file.get().map(PathBuf::as_path).ok_or_else(|| NO_FOLDER.to_string())
    }

    fn read(&self) -> Result<WordStresses, String> {
        learned_in(self.file()?)
    }

    fn kept_with(&self, change: impl FnOnce(&WordStresses) -> WordStresses) -> Result<WordStresses, String> {
        let file = self.file()?;
        let _keeping = lock(&self.keeping, "word stresses")?;
        let now = learned_in(file)?;
        let changed = change(&now);
        if changed == now {
            return Ok(now);
        }
        let Some(text) = text_within_what_saw_reads(&changed) else {
            return Ok(now);
        };
        text_written(file, &text).map_err(|error| format!("SAW could not keep the word stresses Claude gave: {error}"))?;
        Ok(changed)
    }
}

fn text_within_what_saw_reads(learned: &WordStresses) -> Option<String> {
    Some(learned_text(learned)).filter(|text| text.len() as u64 <= MOST_BYTES)
}

const NO_FOLDER: &str = "SAW cannot find its own folder, where it keeps the word stresses Claude gave. Check that SAW was opened from your own Mac account, then try again.";

fn unreadable(file: &Path, why: &str) -> String {
    format!("SAW cannot read the word stresses Claude gave, in {}: {why}. The file is left as it is.", file.display())
}

pub(crate) fn learned_from(text: &str) -> Result<WordStresses, String> {
    const NOT_OURS: &str = "it is not a word stress file SAW can read";
    let header: Header = serde_json::from_str(text).map_err(|_| NOT_OURS.to_string())?;
    if header.format != FORMAT {
        return Err(NOT_OURS.to_string());
    }
    if header.version > VERSION {
        return Err("a newer SAW wrote it".to_string());
    }
    serde_json::from_str::<LearnedFile>(text).map(|read| read.learned).map_err(|_| NOT_OURS.to_string())
}

pub(crate) fn learned_text(learned: &WordStresses) -> String {
    serde_json::to_string_pretty(&LearnedFile { format: FORMAT.to_string(), version: VERSION, learned: learned.clone() })
        .expect("word stresses always turn into JSON")
}

fn learned_in(file: &Path) -> Result<WordStresses, String> {
    match text_within(file, MOST_BYTES, "a word stress file") {
        Ok(text) => learned_from(&text).map_err(|why| unreadable(file, &why)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(WordStresses::default()),
        Err(error) => Err(unreadable(file, &error.to_string())),
    }
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    if let Some(config) = files::config_folder(app) {
        app.state::<AppState>().learned_stresses.kept_in(learned_file_in(&config));
    }
}

pub(crate) fn word_stresses_kept(state: &AppState, language: &str) -> Result<BTreeMap<String, String>, String> {
    Ok(state.learned_stresses.read()?.in_language(language))
}

pub(crate) fn word_stresses_keep(state: &AppState, language: &str, stresses: BTreeMap<String, String>) -> Result<(), String> {
    let keep = StressesToKeep::new(language, stresses)?;
    state.learned_stresses.kept_with(|learned| learned.kept(keep)).map(|_| ())
}

pub(crate) fn moved_out_of_the_song(learned: &LearnedStresses, session: &mut Session) {
    let to_move = session.project().word_stresses_to_move();
    if to_move.is_empty() {
        return;
    }
    match learned.kept_with(|learned| learned.joined(to_move)) {
        Ok(kept) if kept.holds_every_word_of(to_move) => session.word_stresses_moved_out(),
        Ok(_) => eprintln!("the song's word stresses stay in it: SAW's list of them is full"),
        Err(why) => eprintln!("the song's word stresses stay in it: {why}"),
    }
}

#[tauri::command]
pub(crate) fn word_stresses(state: tauri::State<'_, AppState>, language: String) -> Result<BTreeMap<String, String>, String> {
    word_stresses_kept(&state, &language)
}

#[tauri::command]
pub(crate) fn keep_word_stresses(state: tauri::State<'_, AppState>, language: String, stresses: BTreeMap<String, String>) -> Result<(), String> {
    word_stresses_keep(&state, &language, stresses)
}
