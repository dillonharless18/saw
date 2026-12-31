use saw_core::tool_input::{CopyAsked, CopySource, NotesTransformAsked, Summarised, TransformAsked, WriteAsked, copy_bars, transform_notes, write_notes};
use saw_core::{
    BarsCopied, BarsCopy, Became, LastProposal, NotesWrite, OutsideAgent, Proposer, Session, Transform, TransformTarget, WhySetAside,
    open_proposal_set_aside_in_words, quoted_name,
};
use serde_json::Value;

use crate::answers::{Asked, seen_by};
use crate::editor::selected_notes;
use crate::tools::{Answered, BRING_BACK};
use crate::while_recording::waits;

const ONLY_FOR_APPS: &str = "INVALID_INPUT: these tools work for an outside app, and the asker is not one.";

const BRING_BACK_NEEDS: &str = "INVALID_INPUT: bring_back needs id, the number of a set-aside proposal from list_proposals.";

const BROUGHT_BACK_IS_NOT_JOINED: &str = "Your calls don't join a brought-back proposal: your next write_notes, \
copy_bars or transform_notes starts a new proposal and sets this one aside.";

const STILL_YOURS_TO_JOIN: &str = "The user sees and hears it in SAW, and only the user accepts or rejects it; the music has \
not changed. Your further write_notes, copy_bars and transform_notes calls join it until you call finish_proposal.";

pub(crate) fn said(fields: &Value) -> String {
    serde_json::to_string(fields).unwrap_or_default()
}

fn bars_in_words(start_bar: u32, end_bar: u32) -> String {
    if start_bar == end_bar { format!("bar {start_bar}") } else { format!("bars {start_bar} to {end_bar}") }
}

pub(crate) fn agent<'s>(session: &'s mut Session, by: &Proposer) -> Result<OutsideAgent<'s>, String> {
    match by {
        Proposer::App(name) => Ok(session.outside_agent(name)),
        Proposer::Assistant => Err(ONLY_FOR_APPS.to_string()),
    }
}

struct Done {
    id: u32,
    words: String,
}

fn proposed(session: &mut Session, by: &Proposer, propose: impl FnOnce(OutsideAgent) -> Result<Done, String>) -> Answered {
    let open_before = session.proposal().map(|open| open.id);
    let became_of_the_last = no_longer_open_told(session, by);
    let Done { id, words } = propose(agent(session, by)?)?;
    let opened_or_joined = if open_before == Some(id) { "joined" } else { "opened" };
    let card = session.proposal().map(|open| open.picked_in_words(&session.project().locks())).unwrap_or_default();
    let set_aside = open_before.filter(|before| *before != id);
    Ok(format!(
        "{became_of_the_last}{words}. It {opened_or_joined} your proposal {id}. {STILL_YOURS_TO_JOIN} The card shows: {card}.{}",
        open_proposal_set_aside_in_words(set_aside)
    ))
}

pub fn write(session: &mut Session, asked: &Asked) -> Answered {
    waits(asked)?;
    let Summarised { asked: write, summary } = asked.read_by(write_notes)?;
    let WriteAsked { track, start_bar, end_bar, notes, variation, .. } = &write;
    let notes_write = NotesWrite {
        track,
        start_bar: *start_bar,
        end_bar: *end_bar,
        notes,
        variation: variation.as_deref(),
        into: None,
        summary: &summary,
    };
    proposed(session, asked.by, |mut agent| {
        let id = agent.write_notes(notes_write).map_err(|refused| refused.to_string())?.id;
        Ok(Done { id, words: format!("Wrote {} on the track {}", bars_in_words(*start_bar, *end_bar), quoted_name(track)) })
    })
}

fn copied_in_words(copied: &BarsCopied) -> String {
    let filled: Vec<String> = copied.filled.iter().map(|(track, notes)| format!("{} ({notes} note(s))", quoted_name(track))).collect();
    let on_tracks = if filled.is_empty() { String::new() } else { format!(" on {}", filled.join(", ")) };
    if copied.on_top {
        return format!("Added on top of what is in {}{on_tracks}; nothing that starts there gives way", copied.to);
    }
    let cleared: Vec<String> = copied.cleared.iter().map(|track| quoted_name(track)).collect();
    let mut words = format!("Copied to {}{on_tracks}", copied.to);
    if !cleared.is_empty() {
        words.push_str(&format!("; nothing to copy on {}, so what starts there is cleared", cleared.join(", ")));
    }
    words + &format!("; {} note(s) that start there give way", copied.replaced)
}

const SELECTION_IS_COPIED_IN_SAW: &str = "INVALID_INPUT: copy_bars copies bars here; a copy of the user's selection is made \
in SAW's own chat, which knows the grid it is placed by. Nothing was proposed. Copy bars: from_start_bar and from_end_bar \
on the selection's track, as selection_and_view names them.";

pub fn copy(session: &mut Session, asked: &Asked) -> Answered {
    waits(asked)?;
    let Summarised { asked: copy, summary } = asked.read_by(copy_bars)?;
    let CopyAsked { source, track, to_track, from_start_bar, from_end_bar, to_start_bar, to_beat, times, variation, on_top, .. } = &copy;
    if *source == CopySource::Selection {
        return Err(SELECTION_IS_COPIED_IN_SAW.to_string());
    }
    let bars_copy = BarsCopy {
        track: track.as_deref(),
        to_track: to_track.as_deref(),
        from_start_bar: *from_start_bar,
        from_end_bar: *from_end_bar,
        to_start_bar: *to_start_bar,
        to_beat: *to_beat,
        times: *times,
        variation: variation.as_deref(),
        into: None,
        summary: &summary,
        on_top: *on_top,
    };
    proposed(session, asked.by, |mut agent| {
        let copied = agent.copy_bars(bars_copy).map_err(|refused| refused.to_string())?;
        Ok(Done { id: copied.id, words: copied_in_words(&copied) })
    })
}

pub fn transform(session: &mut Session, asked: &Asked) -> Answered {
    waits(asked)?;
    let Summarised { asked: transform, summary } = asked.read_by(transform_notes)?;
    match transform {
        NotesTransformAsked::Bars { track, start_bar, end_bar, pitches, transforms, .. } => {
            let target = TransformTarget::Bars { track: &track, start_bar, end_bar, pitches: &pitches };
            let missed = session.project().pitches_starting_nowhere_in_words(target).map_err(|refused| refused.to_string())?;
            let words = format!("Transformed the notes on the track {} in {}", quoted_name(&track), bars_in_words(start_bar, end_bar))
                + &missed.map(|said| format!(". {}", said.trim_end_matches('.'))).unwrap_or_default();
            transformed(session, asked.by, target, &transforms, &summary, words)
        }
        NotesTransformAsked::Selection { transforms, .. } => {
            let notes = selected_notes(seen_by(asked)?)?;
            let words = format!("Transformed the {} note(s) the user has selected", notes.len());
            transformed(session, asked.by, TransformTarget::Notes(notes), &transforms, &summary, words)
        }
    }
}

fn transformed(session: &mut Session, by: &Proposer, target: TransformTarget, asked: &[TransformAsked], summary: &str, words: String) -> Answered {
    let transforms: Vec<Transform> = asked.iter().copied().map(Transform::from).collect();
    proposed(session, by, |mut agent| {
        let id = agent.transform_notes(target, &transforms, summary).map_err(|refused| refused.to_string())?.id;
        Ok(Done { id, words })
    })
}

pub fn finish(session: &mut Session, asked: &Asked) -> Answered {
    Ok(match agent(session, asked.by)?.finish_proposal() {
        Some(id) => format!(
            "Your proposal {id} is finished. It stays open in SAW for the user to accept or reject. Your next write_notes, \
             copy_bars or transform_notes starts a new proposal, which would set this one aside."
        ),
        None => "You have no proposal open to finish: your next write_notes, copy_bars or transform_notes starts one.".to_string(),
    })
}

fn id_asked(fields: &Value) -> Option<u32> {
    fields.get("id")?.as_u64().and_then(|id| u32::try_from(id).ok()).filter(|id| *id >= 1)
}

pub(crate) fn brought_back_from(asked: &Asked, answered: &Answered) -> Option<u32> {
    (asked.tool == BRING_BACK && answered.is_ok()).then(|| id_asked(asked.fields)).flatten()
}

pub fn bring_back(session: &mut Session, asked: &Asked) -> Answered {
    waits(asked)?;
    let id = id_asked(asked.fields).ok_or_else(|| format!("{BRING_BACK_NEEDS} Got {}", said(asked.fields)))?;
    let brought = session.bring_back(id).map_err(|refused| refused.to_string())?;
    let card = session.proposal().map(|open| open.picked_in_words(&session.project().locks())).unwrap_or_default();
    Ok(format!("{brought} The card shows: {card}. {BROUGHT_BACK_IS_NOT_JOINED}"))
}

pub fn last_proposal_told(session: &Session, by: &Proposer) -> String {
    match session.last_proposal_of(by) {
        None => "You have proposed nothing since SAW opened this project.".to_string(),
        Some(last) => last_in_words(last, by),
    }
}

fn taking_over(replaced_by: Option<&Proposer>, asking: &Proposer) -> String {
    match replaced_by {
        Some(by) if by == asking => " from you".to_string(),
        Some(by) => format!(" from {}", by.in_words()),
        None => String::new(),
    }
}

const SET_ASIDE_CAN_COME_BACK: &str = "It is among the set-aside proposals: list_proposals shows it, and bring_back with its \
number opens it again if the user wants it.";

fn last_in_words(LastProposal { id, became }: &LastProposal, asking: &Proposer) -> String {
    match became {
        Became::StillOpen => format!("Your last proposal, number {id}, is still open: the user has not accepted or rejected it yet."),
        Became::Accepted { left_out, .. } if left_out.is_empty() => {
            format!("The user accepted your last proposal, number {id}: its notes are in the music now. Read the bars again before you change them.")
        }
        Became::Accepted { left_out, .. } => format!(
            "The user accepted your last proposal, number {id}, but left out {}, which stayed as it was: the rest of its notes are in the music now. \
             Read the bars again before you change them. What was left out is set aside under the same number: list_proposals shows it, and bring_back \
             with its number opens it again if the user wants it.",
            left_out.iter().map(|name| quoted_name(name)).collect::<Vec<_>>().join(", ")
        ),
        Became::SetAside { why: WhySetAside::Rejected, .. } => {
            format!("The user rejected your last proposal, number {id}. {SET_ASIDE_CAN_COME_BACK}")
        }
        Became::SetAside { why, replaced_by } => format!(
            "Your last proposal, number {id}, was {}{}. {SET_ASIDE_CAN_COME_BACK}",
            why.in_words(),
            taking_over(replaced_by.as_ref(), asking)
        ),
    }
}

pub fn no_longer_open_told(session: &Session, by: &Proposer) -> String {
    match session.last_proposal_of(by) {
        Some(last) if last.became != Became::StillOpen => last_in_words(last, by) + "\n",
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests;
