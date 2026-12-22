use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use saw_core::LensBlend;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::kept_file::{text_within, text_written};
use crate::{AppState, files, lock};

const SAVED_NAME: &str = "saved-lenses";
const SAVED_FILE: &str = "saved-lenses.json";
const FORMAT: &str = "saw-saved-lenses";
const VERSION: u32 = 1;
const MOST_BYTES: u64 = 256 * 1024;
pub(crate) const MOST_SAVED_LENSES: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedLens {
    pub(crate) name: String,
    pub(crate) parts: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Cause {
    Damaged,
    Newer,
    Unreadable,
    NoFolder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Trouble {
    pub(crate) cause: Cause,
    pub(crate) said: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct SavedLensesRead {
    pub(crate) lenses: Vec<SavedLens>,
    pub(crate) trouble: Option<Trouble>,
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct SavedFile {
    format: String,
    version: u32,
    lenses: Vec<SavedLens>,
}

pub(crate) fn saved_file_in(config: &Path) -> PathBuf {
    config.join(SAVED_FILE)
}

pub(crate) fn checked(lenses: &[SavedLens]) -> Result<(), String> {
    if lenses.len() > MOST_SAVED_LENSES {
        return Err(format!("SAW keeps up to {MOST_SAVED_LENSES} saved lenses"));
    }
    for (at, lens) in lenses.iter().enumerate() {
        LensBlend::new(&lens.name, lens.parts.clone()).map_err(|why| format!("the saved lens \"{}\" is not one SAW can keep: {why}", lens.name))?;
        if lenses[..at].iter().any(|earlier| same_name(&earlier.name, &lens.name)) {
            return Err(format!("two saved lenses are named \"{}\"", lens.name));
        }
    }
    Ok(())
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

pub(crate) fn saved_from(text: &str) -> Result<Vec<SavedLens>, (Cause, String)> {
    let not_ours = || (Cause::Damaged, "it is not a saved lens file SAW can read".to_string());
    let header: Header = serde_json::from_str(text).map_err(|_| not_ours())?;
    if header.format != FORMAT {
        return Err(not_ours());
    }
    if header.version > VERSION {
        return Err((Cause::Newer, "a newer SAW wrote it".to_string()));
    }
    let read: SavedFile = serde_json::from_str(text).map_err(|_| not_ours())?;
    checked(&read.lenses).map_err(|why| (Cause::Damaged, why))?;
    Ok(read.lenses)
}

pub(crate) fn saved_text(lenses: &[SavedLens]) -> String {
    serde_json::to_string_pretty(&SavedFile { format: FORMAT.to_string(), version: VERSION, lenses: lenses.to_vec() })
        .expect("saved lenses always turn into JSON")
}

pub(crate) fn damaged_name_at(file: &Path, seconds: u64) -> PathBuf {
    file.with_file_name(format!("{SAVED_NAME}.damaged-{seconds}.json"))
}

const NO_FOLDER: &str = "SAW cannot find its own folder, where it keeps your saved lenses. Check that SAW was opened from your own Mac account, then try again.";

fn trouble_said(file: &Path, cause: Cause, why: &str) -> String {
    let what_next = match cause {
        Cause::Damaged => "Start a new list to set it aside, kept under a new name.",
        Cause::Newer => "Open it with that SAW; this one leaves it as it is.",
        Cause::Unreadable | Cause::NoFolder => "The file is left as it is.",
    };
    format!("SAW cannot read your saved lenses, in {}: {why}. {what_next}", file.display())
}

#[derive(Default)]
pub(crate) struct SavedLenses {
    file: OnceLock<PathBuf>,
    keeping: Mutex<()>,
}

impl SavedLenses {
    pub(crate) fn kept_in(&self, file: PathBuf) {
        let _ = self.file.set(file);
    }

    fn file(&self) -> Result<&Path, Trouble> {
        self.file.get().map(PathBuf::as_path).ok_or_else(|| Trouble { cause: Cause::NoFolder, said: NO_FOLDER.to_string() })
    }

    fn lenses_now(&self) -> Result<Vec<SavedLens>, Trouble> {
        let file = self.file()?;
        let trouble = |cause, why: &str| Trouble { cause, said: trouble_said(file, cause, why) };
        match text_within(file, MOST_BYTES, "a saved lens file") {
            Ok(text) => saved_from(&text).map_err(|(cause, why)| trouble(cause, &why)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) if error.kind() == ErrorKind::InvalidData => Err(trouble(Cause::Damaged, &error.to_string())),
            Err(error) => Err(trouble(Cause::Unreadable, &error.to_string())),
        }
    }

    pub(crate) fn read(&self) -> SavedLensesRead {
        match self.lenses_now() {
            Ok(lenses) => SavedLensesRead { lenses, trouble: None },
            Err(trouble) => SavedLensesRead { lenses: Vec::new(), trouble: Some(trouble) },
        }
    }

    pub(crate) fn keep(&self, lenses: &[SavedLens]) -> Result<(), String> {
        checked(lenses)?;
        let _keeping = lock(&self.keeping, "saved lenses")?;
        self.lenses_now().map_err(|trouble| trouble.said)?;
        let file = self.file().map_err(|trouble| trouble.said)?;
        text_written(file, &saved_text(lenses)).map_err(|error| format!("SAW could not keep your saved lenses in {}: {error}", file.display()))
    }

    pub(crate) fn start_new_at(&self, seconds: u64) -> Result<(), String> {
        let _keeping = lock(&self.keeping, "saved lenses")?;
        match self.lenses_now() {
            Ok(_) => Ok(()),
            Err(Trouble { cause: Cause::Damaged, .. }) => {
                let file = self.file().map_err(|trouble| trouble.said)?;
                let aside = damaged_name_at(file, seconds);
                if aside.exists() {
                    return Err(format!("{} is already there: try again in a second", aside.display()));
                }
                fs::rename(file, &aside).map_err(|error| format!("SAW could not set {} aside: {error}", file.display()))
            }
            Err(trouble) => Err(trouble.said),
        }
    }
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    if let Some(config) = files::config_folder(app) {
        app.state::<AppState>().saved_lenses.kept_in(saved_file_in(&config));
    }
}

fn seconds_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0)
}

#[tauri::command]
pub(crate) fn saved_lenses(state: tauri::State<'_, AppState>) -> SavedLensesRead {
    state.saved_lenses.read()
}

#[tauri::command]
pub(crate) fn keep_saved_lenses(state: tauri::State<'_, AppState>, lenses: Vec<SavedLens>) -> Result<(), String> {
    state.saved_lenses.keep(&lenses)
}

#[tauri::command]
pub(crate) fn start_new_saved_lenses(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.saved_lenses.start_new_at(seconds_now())
}
