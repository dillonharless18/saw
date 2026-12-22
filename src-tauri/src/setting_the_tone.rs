use std::path::{Path, PathBuf};

use saw_core::{Key, LensAccepted, MOST_EXAMPLES, Project, ProjectLens, Tone, ToneAccepted, ToneExample, ToneReading, ToneSwing};
use saw_engine::{EXAMPLE_ENDINGS, ReadError, decoded_example, measure_example};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::tools::{SettingsResult, done_words};
use crate::{AppState, lock, play_session, session_taken_now};

const NOTHING_WAITING: &str = "The examples are no longer waiting to be measured: choose Set the Tone again.";

#[derive(Default)]
pub(crate) struct ExamplePicks {
    count: u32,
    last: Option<(u32, Vec<PathBuf>)>,
}

impl ExamplePicks {
    fn keep(&mut self, paths: Vec<PathBuf>) -> u32 {
        self.count += 1;
        self.last = Some((self.count, paths));
        self.count
    }

    fn path(&self, pick: u32, index: usize) -> Option<&Path> {
        self.last.as_ref().filter(|(kept, _)| *kept == pick).and_then(|(_, paths)| paths.get(index)).map(PathBuf::as_path)
    }

    fn forget(&mut self) {
        self.last = None;
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExamplesPicked {
    pick: u32,
    names: Vec<String>,
}

#[tauri::command(async)]
pub(crate) fn pick_examples(app: AppHandle, window: tauri::WebviewWindow, state: tauri::State<'_, AppState>) -> Result<Option<ExamplesPicked>, String> {
    let panel = app.dialog().file().set_parent(&window).set_title(format!("Set the Tone: pick 1 to {MOST_EXAMPLES} examples")).add_filter("Audio", &EXAMPLE_ENDINGS);
    let chosen: Vec<PathBuf> = panel.blocking_pick_files().unwrap_or_default().into_iter().filter_map(|chosen| chosen.into_path().ok()).collect();
    examples_kept(&state, chosen)
}

pub(crate) fn examples_kept(state: &AppState, chosen: Vec<PathBuf>) -> Result<Option<ExamplesPicked>, String> {
    if chosen.is_empty() {
        return Ok(None);
    }
    if chosen.len() > MOST_EXAMPLES {
        return Err(format!("Set the Tone takes 1 to {MOST_EXAMPLES} examples, and {} were picked: pick again.", chosen.len()));
    }
    let names = chosen.iter().map(|path| name_of(path)).collect();
    let pick = lock(&state.example_picks, "example picks")?.keep(chosen);
    Ok(Some(ExamplesPicked { pick, names }))
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().to_string()
}

#[tauri::command(async)]
pub(crate) fn measure_tone_example(state: tauri::State<'_, AppState>, pick: u32, index: usize) -> Result<ToneExample, String> {
    example_measured(&state, pick, index)
}

pub(crate) fn example_measured(state: &AppState, pick: u32, index: usize) -> Result<ToneExample, String> {
    let path = lock(&state.example_picks, "example picks")?.path(pick, index).map(Path::to_path_buf).ok_or(NOTHING_WAITING)?;
    let meter = session_taken_now(&state.session)?.project().time_signature();
    let decoded = decoded_example(&path).map_err(|why| format!("Could not measure “{}”: {}", name_of(&path), read_words(why)))?;
    Ok(measure_example(&decoded.frames, decoded.rate, meter))
}

fn read_words(error: ReadError) -> String {
    match error {
        ReadError::CannotOpen(why) => format!("it could not be opened: {why}"),
        ReadError::CannotDecode(why) => format!("it is not a WAV, MP3, AAC or ALAC file SAW can read: {why}"),
    }
}

#[tauri::command]
pub(crate) fn tone_reading(examples: Vec<ToneExample>) -> Result<ToneReading, String> {
    ToneExample::check(&examples)?;
    Ok(ToneReading::of(&examples))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KeptTone {
    examples: Vec<ToneExample>,
    swing: Option<ToneSwing>,
    swing_on: bool,
    reading: ToneReading,
}

#[tauri::command]
pub(crate) fn kept_tone(state: tauri::State<'_, AppState>) -> Result<Option<KeptTone>, String> {
    Ok(KeptTone::of(session_taken_now(&state.session)?.project()))
}

impl KeptTone {
    pub(crate) fn of(project: &Project) -> Option<KeptTone> {
        project.tone().map(|tone| KeptTone { examples: tone.examples().to_vec(), swing: tone.swing(), swing_on: tone.swing_on(), reading: ToneReading::of(tone.examples()) })
    }
}

#[tauri::command]
pub(crate) fn forget_tone_examples(state: tauri::State<'_, AppState>) -> Result<(), String> {
    lock(&state.example_picks, "example picks").map(|mut picks| picks.forget())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToneAcceptedDto {
    tempo_bpm: Option<f64>,
    key: Option<KeyChosen>,
    lens_changed: bool,
    lens: Option<ProjectLens>,
    examples: Vec<ToneExample>,
    swing: Option<ToneSwing>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct KeyChosen {
    root: u8,
    scale: String,
}

impl ToneAcceptedDto {
    fn accepted(self) -> Result<ToneAccepted, String> {
        let key = self.key.map(|key| Key::named(key.root, &key.scale)).transpose().map_err(|e| e.to_string())?;
        let lens = if self.lens_changed { LensAccepted::Set(self.lens) } else { LensAccepted::Unchanged };
        Ok(ToneAccepted { tempo_bpm: self.tempo_bpm, key, lens, tone: Tone::new(self.examples, self.swing)? })
    }
}

#[tauri::command]
pub(crate) fn accept_tone(state: tauri::State<'_, AppState>, accepted: ToneAcceptedDto) -> Result<SettingsResult, String> {
    tone_accepted(&state, accepted)
}

pub(crate) fn tone_accepted(state: &AppState, accepted: ToneAcceptedDto) -> Result<SettingsResult, String> {
    let accepted = accepted.accepted()?;
    let examples = accepted.tone.examples().len();
    let mut session = session_taken_now(&state.session)?;
    let mut change = session.accept_tone(accepted).map_err(|e| e.to_string())?;
    change.changes.push(format!("the tone kept, measured from {examples} example{}", if examples == 1 { "" } else { "s" }));
    let session = play_session(state, session)?;
    lock(&state.example_picks, "example picks")?.forget();
    Ok(SettingsResult::of(done_words(&change.changes), change, &session))
}

#[tauri::command]
pub(crate) fn set_tone_swing_on(state: tauri::State<'_, AppState>, on: bool) -> Result<SettingsResult, String> {
    tone_swing_switched(&state, on)
}

pub(crate) fn tone_swing_switched(state: &AppState, on: bool) -> Result<SettingsResult, String> {
    let mut session = session_taken_now(&state.session)?;
    let mut change = session.set_tone_swing_on(on).map_err(|e| e.to_string())?;
    change.changes.push(format!("the tone's swing switched {}", if on { "on" } else { "off" }));
    let session = play_session(state, session)?;
    Ok(SettingsResult::of(done_words(&change.changes), change, &session))
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::{DrumsAtEachTempo, OCTAVE_BANDS, Session, TimeSignature};
    use serde_json::json;

    use crate::testing::{app_state_on_an_engine, page_json};

    const SAMPLE_RATE: u32 = 48_000;

    fn a_state() -> AppState {
        app_state_on_an_engine(Session::new(Project::new(120.0, TimeSignature::new(4, 4))), SAMPLE_RATE).0
    }

    fn example(bpm: f64) -> ToneExample {
        ToneExample {
            seconds: 30.0,
            tempo_bpm: Some(bpm),
            key: None,
            swing: None,
            drums: DrumsAtEachTempo::default(),
            integrated_lufs: Some(-9.0),
            crest_db: Some(8.0),
            centroid_hz: Some(1_900.0),
            bands_db: vec![Some(-20.0); OCTAVE_BANDS],
        }
    }

    fn asked(value: serde_json::Value) -> ToneAcceptedDto {
        serde_json::from_value(value).expect("the page's words for accept_tone")
    }

    #[test]
    fn examples_that_do_not_hold_together_are_refused_before_they_are_combined() {
        let mut short_bands = example(92.0);
        short_bands.drums.as_read = Some(saw_core::DrumShares { low: vec![1.0; 16], mid: vec![0.0; 2], high: vec![0.0; 16] });
        let mut past_the_twelve = example(92.0);
        past_the_twelve.key = Some(saw_core::ToneKey { root: 250, minor: true, strength: 0.5, relative_strength: 0.4 });

        assert!(tone_reading(vec![example(92.0), short_bands]).unwrap_err().starts_with("example 2 "));
        assert!(tone_reading(vec![past_the_twelve]).is_err());
        assert!(tone_reading(vec![example(92.0)]).is_ok());
    }

    #[test]
    fn no_file_picked_is_no_pick_and_more_than_eight_are_refused() {
        let state = a_state();

        assert_eq!(examples_kept(&state, Vec::new()), Ok(None));
        let Err(refused) = examples_kept(&state, (0..9).map(|n| PathBuf::from(format!("/songs/{n}.mp3"))).collect()) else { panic!("nine were taken") };
        assert!(refused.contains("1 to 8 examples"), "{refused}");
    }

    #[test]
    fn the_names_picked_are_shown_but_never_reach_the_project() {
        let state = a_state();

        let picked = examples_kept(&state, vec![PathBuf::from("/songs/First Song.m4a"), PathBuf::from("/songs/second.wav")]).unwrap().unwrap();
        tone_accepted(&state, asked(json!({ "tempoBpm": null, "key": null, "lensChanged": false, "lens": null, "examples": [example(92.0), example(93.0)], "swing": null }))).unwrap();

        assert_eq!(picked.names, vec!["First Song.m4a", "second.wav"]);
        let file = state.session.lock().unwrap().project().to_file_text();
        assert!(!file.contains("First Song") && !file.contains("second.wav"), "{file}");
    }

    #[test]
    fn measuring_a_pick_that_is_no_longer_waiting_says_to_choose_again() {
        let state = a_state();
        let picked = examples_kept(&state, vec![PathBuf::from("/songs/one.wav")]).unwrap().unwrap();

        assert_eq!(example_measured(&state, picked.pick + 1, 0), Err(NOTHING_WAITING.to_string()));
        assert_eq!(example_measured(&state, picked.pick, 1), Err(NOTHING_WAITING.to_string()));
        assert!(example_measured(&state, picked.pick, 0).unwrap_err().contains("Could not measure “one.wav”"));
    }

    #[test]
    fn accepting_is_one_step_that_undo_takes_back_with_the_lens() {
        let state = a_state();

        let result = page_json(
            tone_accepted(&state, asked(json!({ "tempoBpm": 92.0, "key": { "root": 9, "scale": "minor" }, "lensChanged": true, "lens": "jazz", "examples": [example(92.0)], "swing": { "step": "1/16", "percent": 58.0 } })))
                .unwrap(),
        );

        assert_eq!(result["project"]["tempoBpm"], json!(92.0));
        assert_eq!(result["project"]["lens"], json!("jazz"));
        assert!(result["summary"].as_str().unwrap().contains("the tone kept, measured from 1 example"), "{}", result["summary"]);
        let mut session = state.session.lock().unwrap();
        assert_eq!(KeptTone::of(session.project()).unwrap().swing, Some(ToneSwing { step: saw_core::Grid::Sixteenth, percent: 58.0 }));
        session.undo().unwrap();
        assert_eq!(session.project().tempo_bpm(), 120.0);
        assert_eq!(session.project().key(), None);
        assert_eq!(session.project().lens(), None);
        assert!(KeptTone::of(session.project()).is_none());
    }

    #[test]
    fn accepting_a_blend_sets_it_in_the_same_step_that_undo_takes_back() {
        let state = a_state();
        let blend = json!({ "name": "Jazz harmony, Hip-hop groove & drums", "parts": ["jazz.harmony", "hip-hop.groove"] });

        let result = page_json(tone_accepted(&state, asked(json!({ "tempoBpm": 90.0, "key": null, "lensChanged": true, "lens": blend, "examples": [example(90.0)], "swing": null }))).unwrap());

        assert_eq!(result["project"]["lens"], blend);
        let mut session = state.session.lock().unwrap();
        session.undo().unwrap();
        assert_eq!(session.project().lens(), None);
        assert_eq!(session.project().tempo_bpm(), 120.0);
    }

    #[test]
    fn the_project_view_carries_the_kept_tone_and_its_reading_and_none_before() {
        let state = a_state();
        assert_eq!(page_json(crate::view::ProjectView::of(&state.session.lock().unwrap()))["tone"], json!(null));

        let result = page_json(tone_accepted(&state, asked(json!({ "tempoBpm": null, "key": null, "lensChanged": false, "lens": null, "examples": [example(92.0), example(93.0)], "swing": null }))).unwrap());

        let tone = &result["project"]["tone"];
        assert_eq!(crate::testing::keys_of(tone), ["examples", "reading", "swing", "swingOn"]);
        assert_eq!(tone["reading"]["examples"], json!(2));
        assert_eq!(tone["examples"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_tone_of_no_examples_or_a_bad_lens_is_refused_and_nothing_changes() {
        let state = a_state();

        assert!(tone_accepted(&state, asked(json!({ "tempoBpm": 92.0, "key": null, "lensChanged": false, "lens": null, "examples": [], "swing": null }))).is_err());
        for lens in [json!("Jazz!"), json!({ "name": "Two grooves", "parts": ["jazz.groove", "metal.groove"] })] {
            let refused = serde_json::from_value::<ToneAcceptedDto>(json!({ "tempoBpm": 92.0, "key": null, "lensChanged": true, "lens": lens, "examples": [example(92.0)], "swing": null }));
            assert!(refused.is_err(), "{lens}");
        }
        assert_eq!(state.session.lock().unwrap().project().tempo_bpm(), 120.0);
    }

    #[test]
    fn switching_the_tones_swing_off_reaches_the_view_and_undo_takes_it_back() {
        let state = a_state();
        tone_accepted(&state, asked(json!({ "tempoBpm": null, "key": null, "lensChanged": false, "lens": null, "examples": [example(92.0)], "swing": { "step": "1/8", "percent": 62.0 } }))).unwrap();

        let result = page_json(tone_swing_switched(&state, false).unwrap());

        assert_eq!(result["project"]["tone"]["swingOn"], json!(false));
        assert_eq!(result["project"]["tone"]["swing"], json!({ "step": "1/8", "percent": 62.0 }));
        assert!(result["summary"].as_str().unwrap().contains("the tone's swing switched off"), "{}", result["summary"]);
        state.session.lock().unwrap().undo().unwrap();
        assert!(KeptTone::of(state.session.lock().unwrap().project()).unwrap().swing_on);
    }

    #[test]
    fn switching_with_no_swing_kept_says_why_and_changes_nothing() {
        let state = a_state();

        let Err(refused) = tone_swing_switched(&state, false) else { panic!("switched with no swing kept") };

        assert!(refused.contains("no swing as the tone's"), "{refused}");
    }
}
