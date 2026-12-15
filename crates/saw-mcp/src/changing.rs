use saw_core::tool_input::{Fields, PLUGIN_OPERATIONS, TrackChangeAsked, change_clip, change_track, mix_track, set_project};
use saw_core::{OutsideAgent, PluginsFound, Session, SettingsChange, open_proposal_set_aside_in_words};
use serde_json::Value;

use crate::answers::Asked;
use crate::proposing::{agent, no_longer_open_told, said};
use crate::tools::Answered;
use crate::while_recording::{waits, waits_unless};

const UNDONE_IN_SAW: &str = "It took effect at once: the user hears it, sees it in SAW and can undo it there.";

const MIX_IS_NO_UNDO_STEP: &str = "It took effect at once and the user sees it in SAW's track list. It is not an undo \
step: to take it back, set it back.";

const MIX_IS_AN_UNDO_STEP: &str = "It took effect at once and the user sees it in SAW's track list. It is one undo step: \
the user can undo it in SAW.";

fn mix_undo_said(undoable: bool) -> &'static str {
    if undoable { MIX_IS_AN_UNDO_STEP } else { MIX_IS_NO_UNDO_STEP }
}

const NEW_TRACK_HAS_NO_NOTES: &str = "It has no notes yet: propose some with write_notes, naming the track as it is named here.";

const NEW_AUDIO_TRACK_STAYS_EMPTY: &str = "It is an audio track: it holds no notes and stays empty until the user imports \
audio, so write no notes on it.";

const FIELDS_WHERE_0_LEAVES_IT: [&str; 10] =
    ["length_bars", "cycle_start_bar", "cycle_end_bar", "cycle_start_beat", "cycle_end_beat", "tempo_bpm", "bar", "to_bar", "start_bar", "end_bar"];

fn is_a_placeholder(field: &str, value: &Value) -> bool {
    let blank = value.as_str().is_some_and(|text| text.trim().is_empty());
    let zero_leaving_it = FIELDS_WHERE_0_LEAVES_IT.contains(&field) && value.as_f64() == Some(0.0);
    blank || zero_leaving_it
}

fn placeholders_left_out(fields: &Value) -> Value {
    match fields {
        Value::Object(given) => Value::Object(given.iter().filter(|(field, value)| !is_a_placeholder(field, value)).map(|(field, value)| (field.clone(), value.clone())).collect()),
        other => other.clone(),
    }
}

fn done_in_words(changes: &[String]) -> String {
    format!("Done: {}.", changes.join("; "))
}

fn stepped_in_words(made: &SettingsChange, said_of_it: Option<&str>) -> String {
    let said_of_it = said_of_it.map(|said| format!(" {said}")).unwrap_or_default();
    format!("{} {UNDONE_IN_SAW}{said_of_it}{}", done_in_words(&made.changes), open_proposal_set_aside_in_words(made.proposal_set_aside))
}

fn said_of_the_track_added(change: &TrackChangeAsked) -> Option<&'static str> {
    match change {
        TrackChangeAsked::Add { .. } if change.adds_an_audio_track() => Some(NEW_AUDIO_TRACK_STAYS_EMPTY),
        TrackChangeAsked::Add { .. } => Some(NEW_TRACK_HAS_NO_NOTES),
        _ => None,
    }
}

fn changed(session: &mut Session, asked: &Asked, change: impl FnOnce(OutsideAgent) -> Answered) -> Answered {
    let became_of_the_last = no_longer_open_told(session, asked.by);
    Ok(became_of_the_last + &change(agent(session, asked.by)?)?)
}

pub fn settings(session: &mut Session, asked: &Asked) -> Answered {
    let settings = set_project(Fields::of(&placeholders_left_out(asked.fields)), &said(asked.fields))?;
    waits_unless(settings.is_only_mix(), asked)?;
    let settings = settings.as_settings()?;
    changed(session, asked, |mut agent| {
        let made = agent.set_project(settings).map_err(|refused| refused.to_string())?;
        Ok(stepped_in_words(&made, None))
    })
}

fn plugins_are_picked_in_saw() -> String {
    let (last, others) = PLUGIN_OPERATIONS.split_last().expect("there are plugin operations");
    format!("INVALID_INPUT: change_track's {} and {last} are not offered to outside apps: the user picks a track's plugins in SAW.", others.join(", "))
}

pub fn track(session: &mut Session, asked: &Asked) -> Answered {
    let change = change_track(Fields::of(&placeholders_left_out(asked.fields)), &said(asked.fields))?;
    if change.is_about_plugins() {
        return Err(plugins_are_picked_in_saw());
    }
    waits_unless(change.is_only_mix(), asked)?;
    changed(session, asked, |mut agent| {
        let made = agent.change_track_with(change.as_change(&PluginsFound::default()), asked.sets_controls).map_err(|refused| refused.to_string())?;
        Ok(stepped_in_words(&made, said_of_the_track_added(&change)))
    })
}

pub fn clip(session: &mut Session, asked: &Asked) -> Answered {
    let change = change_clip(Fields::of(&placeholders_left_out(asked.fields)), &said(asked.fields))?;
    waits(asked)?;
    changed(session, asked, |mut agent| {
        let made = agent.change_clip(change.as_change()).map_err(|refused| refused.to_string())?;
        Ok(stepped_in_words(&made, None))
    })
}

pub fn mix(session: &mut Session, asked: &Asked) -> Answered {
    let change = mix_track(Fields::of(&placeholders_left_out(asked.fields)), &said(asked.fields))?;
    changed(session, asked, |mut agent| {
        let done = agent.mix_track(change.as_change()).map_err(|refused| refused.to_string())?;
        Ok(format!("{} {}", done_in_words(&done), mix_undo_said(agent.mix_changes_are_undo_steps())))
    })
}

#[cfg(test)]
mod tests;
