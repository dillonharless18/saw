use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::files;

const SETTINGS_FILE: &str = "settings.json";
const ASKING_BY_DEFAULT: bool = true;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppSettings {
    #[serde(default = "asking_by_default")]
    pub(crate) ask_before_discarding_a_proposal: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings { ask_before_discarding_a_proposal: ASKING_BY_DEFAULT }
    }
}

const fn asking_by_default() -> bool {
    ASKING_BY_DEFAULT
}

pub(crate) fn settings_file_in(config: &Path) -> PathBuf {
    config.join(SETTINGS_FILE)
}

pub(crate) fn settings_file(app: &AppHandle) -> Option<PathBuf> {
    files::config_folder(app).map(|config| settings_file_in(&config))
}

pub(crate) fn settings_from(text: &str) -> AppSettings {
    serde_json::from_str(text).unwrap_or_default()
}

pub(crate) fn settings_in(file: &Path) -> AppSettings {
    fs::read_to_string(file).map_or_else(|_| AppSettings::default(), |text| settings_from(&text))
}

pub(crate) fn save_settings_to(file: &Path, settings: AppSettings) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, serde_json::to_string(&settings)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_file_is_settings_json_in_the_app_config_folder() {
        assert_eq!(settings_file_in(Path::new("/config")), PathBuf::from("/config/settings.json"));
    }
}
