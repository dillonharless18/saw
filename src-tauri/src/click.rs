use std::path::Path;

use saw_core::ClickSound;
use tauri::{AppHandle, Emitter, Manager};

use crate::settings::{SettingChange, keep_setting, settings_file, settings_in};
use crate::{AppState, lock};

const CLICK_CHANGED: &str = "click-sound";

fn kept_in(file: &Path) -> ClickSound {
    settings_in(file).click
}

fn kept_on_disk(app: &AppHandle) -> ClickSound {
    settings_file(app).map_or(ClickSound::AS_BUILT, |file| kept_in(&file))
}

pub(crate) fn sounded(state: &AppState, sound: ClickSound) -> Result<(), String> {
    lock(&state.engine, "engine")?.sound_the_click(sound);
    Ok(())
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    if let Err(error) = sounded(&app.state::<AppState>(), kept_on_disk(app)) {
        eprintln!("warning: the metronome's click as kept did not reach the engine: {error}");
    }
}

#[tauri::command]
pub(crate) fn click_sound(app: AppHandle) -> ClickSound {
    kept_on_disk(&app)
}

#[tauri::command]
pub(crate) fn set_click_sound(app: AppHandle, sound: ClickSound) -> Result<(), String> {
    keep_setting(&app, SettingChange::Click(sound))?;
    sounded(&app.state::<AppState>(), sound)?;
    app.emit(CLICK_CHANGED, sound).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn try_the_click(state: tauri::State<'_, AppState>) -> Result<(), String> {
    lock(&state.engine, "engine")?.try_the_click();
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use saw_core::{Project, Session, TimeSignature};

    use super::*;
    use crate::settings::{change_settings_in, settings_file_in};
    use crate::testing::app_state_on_an_engine;
    use crate::tools::{SelectedDto, context_asked};

    const SAMPLE_RATE: u32 = 16_000;

    fn context_of(state: &AppState) -> String {
        context_asked(state, SelectedDto::Notes(Vec::new()), None).unwrap()
    }

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-click-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn quieter() -> ClickSound {
        ClickSound::new(40, -3, 60).unwrap()
    }

    #[test]
    fn the_page_hears_of_a_change_under_the_name_it_listens_for() {
        assert_eq!(CLICK_CHANGED, "click-sound");
    }

    #[test]
    fn with_no_settings_file_the_click_is_as_built_and_a_click_set_is_kept() {
        let file = settings_file_in(&scratch("kept").join("not yet made"));
        assert_eq!(kept_in(&file), ClickSound::AS_BUILT);

        change_settings_in(&file, SettingChange::Click(quieter())).unwrap();

        assert_eq!(kept_in(&file), quieter());
    }

    #[test]
    fn a_click_sounded_reaches_the_engine_and_claude_is_told_it() {
        let (state, _processor) = app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), SAMPLE_RATE);
        assert!(!context_of(&state).contains("click"));

        sounded(&state, quieter()).unwrap();

        assert_eq!(state.engine.lock().unwrap().click_sound(), quieter());
        assert!(context_of(&state).contains(&quieter().unless_as_built_in_words()));
    }
}
