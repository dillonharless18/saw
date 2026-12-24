use saw_core::{Example, HitSound, Pad, Project, TaughtSoundId, TaughtSounds};
use saw_engine::keep_taught_sounds;
use serde::Serialize;

use crate::humming::TakeToFix;
use crate::teaching::{heard_on_the_output, saw_folder, taught_now};
use crate::teaching_rules::{TaughtView, pad_called, taught_view};
use crate::{AppState, ProjectView, lock, session_taken_now, play_session, track_of};

const NO_SUCH_HIT: &str = "That hit is no longer in the take: record it again";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TakeHitView {
    pub(crate) seconds: f32,
    pub(crate) pad: &'static str,
    pub(crate) sound: Option<u64>,
    pub(crate) colour: Option<usize>,
    pub(crate) unclear: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TakeView {
    pub(crate) track: String,
    pub(crate) hits: Vec<TakeHitView>,
    pub(crate) taught: TaughtView,
}

pub(crate) fn take_view(take: &TakeToFix, track: &str, taught: &TaughtSounds) -> TakeView {
    let first = take.hits.iter().map(|hit| hit.seconds).fold(f32::INFINITY, f32::min);
    let hit_view = |seconds: f32, sound: &HitSound| {
        let matched = taught.matched(sound);
        let heard_as = taught.nearest(sound).and_then(|id| taught.sounds().iter().find(|taught| taught.id == id));
        TakeHitView { seconds: seconds - first, pad: matched.pad.name(), sound: heard_as.map(|sound| sound.id.0), colour: heard_as.map(|sound| sound.colour), unclear: !matched.clear }
    };
    TakeView {
        track: track.to_string(),
        hits: take.hits.iter().map(|hit| hit_view(hit.seconds, &hit.sound)).collect(),
        taught: taught_view(taught, None),
    }
}

pub(crate) fn hit_taught(taught: &TaughtSounds, sound: HitSound, pad: Pad) -> Option<(TaughtSounds, TaughtSoundId)> {
    let example = Example { sound, heard: None };
    match taught.like_on(pad, &sound) {
        Some(id) => Some((taught.sharpened(id, [example])?, id)),
        None => taught.taught(pad, [example]),
    }
}

fn track_name(project: &Project, take: &TakeToFix) -> String {
    track_of(project, take.track).map_or_else(String::new, |track| track.name.clone())
}

pub(crate) fn take_shown(state: &AppState) -> Result<Option<TakeView>, String> {
    let Some(take) = lock(&state.voice, "voice")?.take_to_fix().cloned() else { return Ok(None) };
    let taught = taught_now(&saw_folder(state)?)?;
    let track = track_name(session_taken_now(&state.session)?.project(), &take);
    Ok(Some(take_view(&take, &track, &taught)))
}

pub(crate) fn take_hit_taught(state: &AppState, hit: usize, pad: &str) -> Result<Option<TakeView>, String> {
    let pad = pad_called(pad)?;
    let Some(take) = lock(&state.voice, "voice")?.take_to_fix().cloned() else { return Ok(None) };
    let heard = take.hits.get(hit).ok_or_else(|| NO_SUCH_HIT.to_string())?;
    let folder = saw_folder(state)?;
    let taught = {
        let _one_change_at_a_time = lock(&state.keeping_taught_sounds, "taught sounds")?;
        let taught = taught_now(&folder)?;
        match hit_taught(&taught, heard.sound, pad) {
            Some((new, id)) => {
                keep_taught_sounds(&folder, &new, &[(id, heard.clip.clone())])?;
                new
            }
            None => taught,
        }
    };
    let track = track_name(session_taken_now(&state.session)?.project(), &take);
    Ok(Some(take_view(&take, &track, &taught)))
}

pub(crate) fn take_hit_played(state: &AppState, hit: usize) -> Result<(), String> {
    let clip = lock(&state.voice, "voice")?.take_to_fix().and_then(|take| take.hits.get(hit)).map(|hit| hit.clip.clone());
    heard_on_the_output(state, &clip.ok_or_else(|| NO_SUCH_HIT.to_string())?)
}

pub(crate) fn take_relanded(state: &AppState) -> Result<Option<ProjectView>, String> {
    let Some(take) = lock(&state.voice, "voice")?.take_fixed() else { return Ok(None) };
    let folder = saw_folder(state)?;
    let taught = {
        let _after_any_teaching = lock(&state.keeping_taught_sounds, "taught sounds")?;
        taught_now(&folder)?
    };
    let unclear = take.passes.iter().map(|pass| pass.unclear(&taught)).sum();
    lock(&state.voice, "voice")?.relanded(take.track, unclear);
    let mut session = session_taken_now(&state.session)?;
    let changed = session.reland_beatbox(&take.passes, &taught).map_err(|refused| format!("SAW could not apply what you taught to the take: {refused}"))?;
    if !changed {
        return Ok(None);
    }
    let session = play_session(state, session)?;
    Ok(Some(ProjectView::of(&session)))
}

#[tauri::command]
pub(crate) fn take_to_fix(state: tauri::State<'_, AppState>) -> Result<Option<TakeView>, String> {
    take_shown(&state)
}

#[tauri::command]
pub(crate) fn teach_take_hit(state: tauri::State<'_, AppState>, hit: usize, pad: String) -> Result<Option<TakeView>, String> {
    take_hit_taught(&state, hit, &pad)
}

#[tauri::command]
pub(crate) fn play_take_hit(state: tauri::State<'_, AppState>, hit: usize) -> Result<(), String> {
    take_hit_played(&state, hit)
}

#[tauri::command]
pub(crate) fn take_fixed(state: tauri::State<'_, AppState>) -> Result<Option<ProjectView>, String> {
    take_relanded(&state)
}
