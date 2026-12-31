use std::num::NonZeroU64;
use std::time::SystemTime;

use saw_core::tool_input::{ClipChangeAsked, MixAsked, SettingsAsked, TrackChangeAsked, TransformAsked};
use saw_core::{
    BarsAndBeats, BarsCopied, BarsCopy, BringBackError, ControlsAsked, ControlsChanged, Grid, BroughtBack, ClipChange, ClipId, KeyChange, Locks, MixDone, NoteRef, NotesCopy, NotesTransform, NotesWrite, Part, Picked, PickedAudio, Proposal, Session, SettingsChange, Track, TrackChange, TrackChangeError, TrackId, Transform,
    TransformTarget, Variation, WordsLeft, open_proposal_set_aside_in_words, quoted_name, within_the_operations_cap,
};
use serde::{Deserialize, Serialize};

use crate::humming::{BeatboxLanded, HitsCounted, Listens};
use crate::plugin_controls::{controls_followed, controls_set_off_the_lock};
use crate::plugin_helpers::{edits_into, the_windows_settled};
use crate::while_recording::{claude_waits, claude_waits_unless};
use crate::{AppState, EditResult, HearingDto, importing, NoteRefDto, PickRowView, ProjectView, change, lock, session_taken_now, play_session, refs, rows_of, track_of};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SettingsResult {
    summary: String,
    changes: Vec<String>,
    step: u64,
    project: ProjectView,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MixResult {
    summary: String,
    changes: Vec<String>,
    step: Option<u64>,
    project: ProjectView,
}

impl MixResult {
    fn of(done: MixDone, session: &Session) -> Self {
        MixResult {
            summary: mix_summary(&done.changes, done.step.is_some()),
            changes: done.changes,
            step: done.step,
            project: ProjectView::of(session),
        }
    }
}

pub(crate) fn done_words(changes: &[String]) -> String {
    format!(
        "Done: {}. It took effect at once; the user sees it in the chat and can undo it.",
        changes.join("; ")
    )
}

fn cut_off_in_words(set_aside: Option<u32>) -> String {
    set_aside
        .map(|id| {
            format!(
                " The proposal that was open (number {id}) was set aside, because it reached beyond the project's new \
                 end; the user can bring it back once the project is long enough again."
            )
        })
        .unwrap_or_default()
}

fn set_aside_by_proposing(open_before: Option<u32>, open_now: Option<&Proposal>) -> Option<u32> {
    open_before.filter(|before| open_now.map(|now| now.id) != Some(*before))
}

fn proposed_telling_what_was_set_aside(
    session: &mut Session,
    propose: impl FnOnce(&mut Session) -> Result<String, String>,
) -> Result<String, String> {
    let open_before = session.proposal().map(|open| open.id);
    let summary = propose(session)?;
    Ok(summary + &open_proposal_set_aside_in_words(set_aside_by_proposing(open_before, session.proposal())))
}

fn settings_summary(change: &SettingsChange, key: Option<KeyChange>) -> String {
    let mut summary = done_words(&change.changes);
    if let Some(KeyChange::Set(key)) = key {
        summary.push_str(&format!(" The project is in {}.", key.described()));
    }
    summary + &cut_off_in_words(change.proposal_set_aside)
}

impl SettingsResult {
    pub(crate) fn of(summary: String, change: SettingsChange, session: &Session) -> Self {
        SettingsResult {
            summary,
            changes: change.changes,
            step: change.step,
            project: ProjectView::of(session),
        }
    }
}

#[tauri::command]
pub(crate) fn set_project(state: tauri::State<'_, AppState>, settings: SettingsAsked) -> Result<SettingsResult, String> {
    project_set(&state, settings)
}

fn project_set(state: &AppState, settings: SettingsAsked) -> Result<SettingsResult, String> {
    claude_waits_unless(settings.is_only_mix(), state)?;
    let settings = settings.as_settings()?;
    let mut session = session_taken_now(&state.session)?;
    let change = session.set_project(settings).map_err(|e| e.to_string())?;
    let session = play_session(state, session)?;
    let summary = settings_summary(&change, settings.key);
    Ok(SettingsResult::of(summary, change, &session))
}

#[derive(Serialize)]
pub(crate) struct WriteResult {
    summary: String,
    project: ProjectView,
}

impl WriteResult {
    fn of(summary: String, session: &Session) -> Self {
        WriteResult {
            summary,
            project: ProjectView::of(session),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NotesTransformDto {
    notes: Option<Vec<NoteRefDto>>,
    track: Option<String>,
    start_bar: Option<u32>,
    end_bar: Option<u32>,
    pitches: Option<String>,
    transforms: Vec<TransformAsked>,
    into: Option<u32>,
    summary: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WordsPutDto {
    notes: Option<Vec<NoteRefDto>>,
    track: Option<String>,
    start_bar: Option<u32>,
    end_bar: Option<u32>,
    words: String,
    summary: String,
}

fn below_zero_or(amount: impl Into<i64>, below_zero: &'static str, otherwise: &'static str) -> &'static str {
    let amount: i64 = amount.into();
    if amount < 0 { below_zero } else { otherwise }
}

const QUARTER_NOTE_IN_TICKS_WORDS: &str = "960 ticks to a quarter note";

fn what_the_transform_did(transform: Transform) -> String {
    match transform {
        Transform::Transpose { semitones } => format!(
            "transposed {} by {} semitone(s)",
            below_zero_or(semitones, "down", "up"),
            semitones.unsigned_abs()
        ),
        Transform::Quantise { .. } => "moved to the nearest step".to_string(),
        Transform::Swing { step_ticks, percent } => {
            let step = Grid::of_ticks(step_ticks).map_or_else(|| format!("{step_ticks}-tick"), |grid| grid.name().to_string());
            format!("swung at {percent}% on {step} steps")
        }
        Transform::SetVelocity { velocity } => format!("set to velocity {velocity}"),
        Transform::ScaleVelocity { percent } => format!("played {percent}% as hard"),
        Transform::ChangeVelocity { amount } => {
            format!("made {} {}", amount.unsigned_abs(), below_zero_or(amount, "softer", "harder"))
        }
        Transform::Move { ticks } => format!(
            "moved {} tick(s) {} ({QUARTER_NOTE_IN_TICKS_WORDS})",
            ticks.unsigned_abs(),
            below_zero_or(ticks, "earlier", "later")
        ),
        Transform::SetLength { ticks } => format!("made {ticks} tick(s) long"),
        Transform::ScaleLength { percent } => format!("made {percent}% as long"),
        Transform::ChangeLength { ticks } => format!(
            "made {} tick(s) {} ({QUARTER_NOTE_IN_TICKS_WORDS})",
            ticks.unsigned_abs(),
            below_zero_or(ticks, "shorter", "longer")
        ),
        Transform::SnapEnds { .. } => "ended on the nearest step".to_string(),
        Transform::ShiftPad { pads } => {
            format!("moved {} {} pad(s)", below_zero_or(pads, "down", "up"), pads.unsigned_abs())
        }
    }
}

enum NotesChosen {
    Given(Vec<NoteRef>),
    Bars { track: String, start_bar: u32, end_bar: u32, pitches: String },
}

impl NotesChosen {
    fn asked(
        notes: Option<Vec<NoteRefDto>>,
        track: Option<String>,
        (start_bar, end_bar): (Option<u32>, Option<u32>),
        pitches: Option<String>,
    ) -> Result<NotesChosen, String> {
        match (notes, track, start_bar, end_bar, pitches) {
            (Some(given), None, None, None, None) => Ok(NotesChosen::Given(refs(given))),
            (None, Some(track), Some(start_bar), Some(end_bar), pitches) => Ok(NotesChosen::Bars {
                track,
                start_bar,
                end_bar,
                pitches: pitches.unwrap_or_default(),
            }),
            _ => Err("nothing was proposed: give the notes, or a track with a first and a last bar (and the pitches to keep to), not both".to_string()),
        }
    }

    fn target(&self) -> TransformTarget<'_> {
        match self {
            NotesChosen::Given(notes) => TransformTarget::Notes(notes),
            NotesChosen::Bars {
                track,
                start_bar,
                end_bar,
                pitches,
            } => TransformTarget::Bars {
                track,
                start_bar: *start_bar,
                end_bar: *end_bar,
                pitches,
            },
        }
    }
}

fn what_the_transforms_did(transforms: &[Transform]) -> String {
    transforms.iter().copied().map(what_the_transform_did).collect::<Vec<_>>().join(", then ")
}

fn transform_summary(proposed: &Proposal, locks: &Locks, done: &str, missed: Option<&str>) -> String {
    format!(
        "Proposed the notes {done}; every other note is untouched.{}{} The user sees the proposal in their editor, \
         can hear it, and decides whether to accept it. The music has not changed.",
        missed.map(|words| format!(" {words}")).unwrap_or_default(),
        as_picked_on_the_card(Some(proposed), locks),
    )
}

fn notes_transformed(session: &mut Session, asked: NotesTransform) -> Result<String, String> {
    within_the_operations_cap(asked.transforms.len()).map_err(|e| e.to_string())?;
    proposed_telling_what_was_set_aside(session, |session| {
        let missed = session.project().pitches_starting_nowhere_in_words(asked.target).map_err(|e| e.to_string())?;
        let locks = session.project().locks();
        let proposed = session.transform_notes_with(asked).map_err(|e| e.to_string())?;
        Ok(transform_summary(proposed, &locks, &what_the_transforms_did(asked.transforms), missed.as_deref()))
    })
}

#[tauri::command]
pub(crate) fn transform_notes(state: tauri::State<'_, AppState>, request: NotesTransformDto) -> Result<WriteResult, String> {
    notes_transform_asked(&state, request)
}

fn notes_transform_asked(state: &AppState, request: NotesTransformDto) -> Result<WriteResult, String> {
    claude_waits(state)?;
    let NotesTransformDto {
        notes,
        track,
        start_bar,
        end_bar,
        pitches,
        transforms,
        into,
        summary,
    } = request;
    let chosen = NotesChosen::asked(notes, track, (start_bar, end_bar), pitches)?;
    let transforms: Vec<Transform> = transforms.into_iter().map(Transform::from).collect();
    let mut session = session_taken_now(&state.session)?;
    let summary = notes_transformed(&mut session, NotesTransform { target: chosen.target(), transforms: &transforms, summary: &summary, into })?;
    let session = play_session(state, session)?;
    Ok(WriteResult::of(summary, &session))
}

fn left_over_in_words(left: WordsLeft) -> String {
    let syllables = match left.syllables {
        0 => String::new(),
        1 => " 1 syllable of the words was left over, past the last note.".to_string(),
        n => format!(" {n} syllables of the words were left over, past the last note."),
    };
    let notes = match left.notes {
        0 => String::new(),
        1 => " 1 note past the last word keeps the lyric it had.".to_string(),
        n => format!(" {n} notes past the last word keep the lyrics they had."),
    };
    syllables + &notes
}

fn words_put_summary(proposed: &Proposal, locks: &Locks, left: WordsLeft) -> String {
    format!(
        "Proposed: the words on {} note(s), a syllable on each, \"-\" holding a syllable on over the notes after it; every other \
         note is untouched.{}{} The user sees the proposal in their editor, can hear it, and decides whether to accept it. \
         The music has not changed.",
        proposed.variations[0].notes_changed(),
        left_over_in_words(left),
        as_picked_on_the_card(Some(proposed), locks),
    )
}

fn words_put(session: &mut Session, chosen: &NotesChosen, words: &str, summary: &str) -> Result<String, String> {
    proposed_telling_what_was_set_aside(session, |session| {
        let locks = session.project().locks();
        let (proposed, left) = session.put_words_on_notes(chosen.target(), words, summary).map_err(|e| e.to_string())?;
        Ok(words_put_summary(proposed, &locks, left))
    })
}

#[tauri::command]
pub(crate) fn put_words_on_notes(state: tauri::State<'_, AppState>, request: WordsPutDto) -> Result<WriteResult, String> {
    words_put_asked(&state, request)
}

fn words_put_asked(state: &AppState, request: WordsPutDto) -> Result<WriteResult, String> {
    claude_waits(state)?;
    let WordsPutDto { notes, track, start_bar, end_bar, words, summary } = request;
    let chosen = NotesChosen::asked(notes, track, (start_bar, end_bar), None)?;
    let mut session = session_taken_now(&state.session)?;
    let summary = words_put(&mut session, &chosen, &words, &summary)?;
    let session = play_session(state, session)?;
    Ok(WriteResult::of(summary, &session))
}

const NEW_TRACK_HAS_NO_NOTES: &str =
    " It has no notes yet: propose some with write_notes, naming the track as it is named here.";

const NEW_AUDIO_TRACK_STAYS_EMPTY: &str =
    " It is an audio track: it holds no notes and stays empty until audio is imported, so write no notes on it.";

fn said_of_the_track_added(change: &TrackChangeAsked) -> Option<&'static str> {
    match change {
        TrackChangeAsked::Add { .. } if change.adds_an_audio_track() => Some(NEW_AUDIO_TRACK_STAYS_EMPTY),
        TrackChangeAsked::Add { .. } => Some(NEW_TRACK_HAS_NO_NOTES),
        _ => None,
    }
}

fn track_change_summary(made: &SettingsChange, said_of_the_track_added: Option<&str>) -> String {
    let summary = done_words(&made.changes) + said_of_the_track_added.unwrap_or_default();
    summary + &open_proposal_set_aside_in_words(made.proposal_set_aside)
}

fn track_change_said(made: Result<SettingsChange, TrackChangeError>, change: &TrackChangeAsked) -> Result<(String, SettingsChange), String> {
    let made = made.map_err(|e| e.to_string())?;
    Ok((track_change_summary(&made, said_of_the_track_added(change)), made))
}

fn settles_the_windows_first(change: &TrackChangeAsked) -> bool {
    matches!(change, TrackChangeAsked::Duplicate { .. })
}

#[tauri::command(async)]
pub(crate) fn change_track(state: tauri::State<'_, AppState>, change: TrackChangeAsked) -> Result<SettingsResult, String> {
    track_change_asked(&state, change)
}

type ControlsAnswered = (ControlsAsked, Result<ControlsChanged, String>);

fn controls_answered(state: &AppState, change: &TrackChange) -> Result<Option<ControlsAnswered>, String> {
    let Some(Ok(asked)) = session_taken_now(&state.session)?.controls_asked(change) else { return Ok(None) };
    let changed = controls_set_off_the_lock(&state.plugins, &asked.to_set);
    Ok(Some((asked, changed)))
}

pub(crate) fn track_change_asked(state: &AppState, change: TrackChangeAsked) -> Result<SettingsResult, String> {
    claude_waits_unless(change.is_only_mix(), state)?;
    let (found, scanned) = {
        let scan = lock(&state.scan, "plugin scan")?;
        (scan.for_the_core(), scan.found().to_vec())
    };
    let controls = controls_answered(state, &change.as_change(&found))?;
    let settled = if settles_the_windows_first(&change) { the_windows_settled(&state.plugins)? } else { Vec::new() };
    let mut session = session_taken_now(&state.session)?;
    let _a_window_with_no_change_leaves_the_session_as_it_was = edits_into(&mut session, settled);
    let made = match &controls {
        Some((asked, changed)) => session.take_controls_set(asked, changed.clone()),
        None => session.change_track(change.as_change(&found)),
    };
    drop(play_session(state, session)?);
    let (summary, made) = track_change_said(made, &change)?;
    controls_followed(state, &scanned)?;
    Ok(SettingsResult::of(summary, made, &*session_taken_now(&state.session)?))
}

fn clip_change_summary(made: &SettingsChange) -> String {
    done_words(&made.changes) + &open_proposal_set_aside_in_words(made.proposal_set_aside)
}

fn clip_changed(session: &mut Session, change: ClipChange) -> Result<(String, SettingsChange), String> {
    let made = session.change_clip(change).map_err(|e| e.to_string())?;
    Ok((clip_change_summary(&made), made))
}

fn audio_picked_for(state: &AppState, change: &ClipChangeAsked) -> Result<Option<PickedAudio>, String> {
    match change {
        ClipChangeAsked::Import { pick: Some(pick), .. } => importing::picked_for(state, *pick).map(Some),
        _ => Ok(None),
    }
}

#[tauri::command]
pub(crate) fn change_clip(state: tauri::State<'_, AppState>, change: ClipChangeAsked) -> Result<SettingsResult, String> {
    clip_change_asked(&state, change)
}

fn clip_change_asked(state: &AppState, change: ClipChangeAsked) -> Result<SettingsResult, String> {
    claude_waits(state)?;
    let picked = audio_picked_for(state, &change)?;
    let mut session = session_taken_now(&state.session)?;
    let (summary, made) = clip_changed(&mut session, change.as_change().with_audio(picked.as_ref()))?;
    let session = play_session(state, session)?;
    Ok(SettingsResult::of(summary, made, &session))
}

fn mix_summary(done: &[String], undoable: bool) -> String {
    let undo = if undoable {
        "It is saved with the project and is one undo step: the user can undo it with Command-Z, or with the Undo on its card in the chat while it is the latest change."
    } else {
        "It is saved with the project but is not an undo step: to take it back, set it back."
    };
    format!("Done: {}. It took effect at once and the user sees it in the track list. {undo}", done.join("; "))
}

#[tauri::command]
pub(crate) fn mix_track(state: tauri::State<'_, AppState>, change: MixAsked) -> Result<MixResult, String> {
    mix_asked(&state, change)
}

pub(crate) fn mix_asked(state: &AppState, change: MixAsked) -> Result<MixResult, String> {
    let mixed = state.playback().published(
        |session| session.mix_track_stepped(change.as_change()),
        |done, session| done.map(|done| MixResult::of(done, session)),
        |mixed| mixed.map_err(|e| e.to_string()),
    );
    mixed?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BarsCopyDto {
    track: Option<String>,
    to_track: Option<String>,
    from_start_bar: u32,
    from_end_bar: u32,
    to_start_bar: u32,
    to_beat: u32,
    times: u32,
    variation: Option<String>,
    into: Option<u32>,
    summary: String,
    on_top: bool,
}

impl BarsCopyDto {
    fn as_copy(&self) -> BarsCopy<'_> {
        BarsCopy {
            track: self.track.as_deref(),
            to_track: self.to_track.as_deref(),
            from_start_bar: self.from_start_bar,
            from_end_bar: self.from_end_bar,
            to_start_bar: self.to_start_bar,
            to_beat: self.to_beat,
            times: self.times,
            variation: self.variation.as_deref(),
            into: self.into,
            summary: &self.summary,
            on_top: self.on_top,
        }
    }
}

fn card_shows(rows: &str) -> String {
    format!(" The card shows: {rows}.")
}

fn as_picked_on_the_card(open: Option<&Proposal>, locks: &Locks) -> String {
    open.map(|open| card_shows(&open.picked_in_words(locks))).unwrap_or_default()
}

const COPY_IS_PROPOSED: &str = "It is in the proposal with your other calls; the user hears the whole and decides whether to \
     accept it. The music has not changed. To vary a copy, write_notes the bars that should differ: it rewrites those bars and \
     keeps the rest.";

fn tracks_filled(copied: &BarsCopied) -> String {
    let filled: Vec<String> = copied.filled.iter().map(|(track, notes)| format!("{} ({notes} note(s))", quoted_name(track))).collect();
    if filled.is_empty() { String::new() } else { format!(" on {}", filled.join(", ")) }
}

fn copied_from_words(copied: &BarsCopied) -> String {
    copied.copied_from.as_deref().map(|track| format!(" from {}", quoted_name(track))).unwrap_or_default()
}

fn copy_summary(copied: &BarsCopied) -> String {
    if copied.on_top {
        return format!(
            "Proposed: added{} on top of what is in {}{}. Nothing that starts there gives way, and a track with \
             nothing to copy is left as it is. {COPY_IS_PROPOSED}",
            copied_from_words(copied),
            copied.to,
            tracks_filled(copied)
        );
    }
    let cleared: Vec<String> = copied.cleared.iter().map(|track| quoted_name(track)).collect();
    let mut summary = format!("Proposed: copied{} to {}{}", copied_from_words(copied), copied.to, tracks_filled(copied));
    match (&copied.copied_from, cleared.is_empty()) {
        (_, true) => {}
        (Some(from), false) => summary.push_str(&format!(
            "; nothing to copy from {}, so what starts there on {} is cleared",
            quoted_name(from),
            cleared.join(", ")
        )),
        (None, false) => summary.push_str(&format!("; nothing to copy on {}, so what starts there is cleared", cleared.join(", "))),
    }
    summary.push_str(&format!(
        ". {} note(s) that start there give way. Tracks with no notes in either place are left out. {COPY_IS_PROPOSED}",
        copied.replaced
    ));
    summary
}

fn bars_copied(session: &mut Session, copy: &BarsCopyDto) -> Result<String, String> {
    proposed_telling_what_was_set_aside(session, |session| {
        let copied = session.copy_bars(copy.as_copy()).map_err(|e| e.to_string())?;
        Ok(copy_summary(&copied) + &as_picked_on_the_card(session.proposal(), &session.project().locks()))
    })
}

#[tauri::command]
pub(crate) fn copy_bars(state: tauri::State<'_, AppState>, copy: BarsCopyDto) -> Result<WriteResult, String> {
    copy_asked(&state, copy)
}

fn copy_asked(state: &AppState, copy: BarsCopyDto) -> Result<WriteResult, String> {
    claude_waits(state)?;
    let mut session = session_taken_now(&state.session)?;
    let summary = bars_copied(&mut session, &copy)?;
    let session = play_session(state, session)?;
    Ok(WriteResult::of(summary, &session))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NotesCopyDto {
    notes: Vec<NoteRefDto>,
    grid_ticks: NonZeroU64,
    track: Option<String>,
    to_track: Option<String>,
    to_start_bar: u32,
    to_beat: u32,
    times: u32,
    variation: Option<String>,
    into: Option<u32>,
    summary: String,
}

fn notes_copied(session: &mut Session, copy: NotesCopyDto) -> Result<String, String> {
    let notes = refs(copy.notes);
    let asked = NotesCopy {
        notes: &notes,
        grid_ticks: copy.grid_ticks,
        track: copy.track.as_deref(),
        to_track: copy.to_track.as_deref(),
        to_start_bar: copy.to_start_bar,
        to_beat: copy.to_beat,
        times: copy.times,
        variation: copy.variation.as_deref(),
        into: copy.into,
        summary: &copy.summary,
    };
    proposed_telling_what_was_set_aside(session, |session| {
        let copied = session.copy_notes(asked).map_err(|e| e.to_string())?;
        Ok(copy_summary(&copied) + &as_picked_on_the_card(session.proposal(), &session.project().locks()))
    })
}

#[tauri::command]
pub(crate) fn copy_notes(state: tauri::State<'_, AppState>, copy: NotesCopyDto) -> Result<WriteResult, String> {
    notes_copy_asked(&state, copy)
}

fn notes_copy_asked(state: &AppState, copy: NotesCopyDto) -> Result<WriteResult, String> {
    claude_waits(state)?;
    let mut session = session_taken_now(&state.session)?;
    let summary = notes_copied(&mut session, copy)?;
    let session = play_session(state, session)?;
    Ok(WriteResult::of(summary, &session))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NotesWriteDto {
    track: String,
    start_bar: u32,
    end_bar: u32,
    notes: String,
    variation: Option<String>,
    into: Option<u32>,
    summary: String,
}

impl NotesWriteDto {
    fn as_write(&self) -> NotesWrite<'_> {
        NotesWrite {
            track: &self.track,
            start_bar: self.start_bar,
            end_bar: self.end_bar,
            notes: &self.notes,
            variation: self.variation.as_deref(),
            into: self.into,
            summary: &self.summary,
        }
    }

    fn variation_label(&self) -> &str {
        label_of(self.variation.as_deref())
    }
}

fn label_of(variation: Option<&str>) -> &str {
    variation.map(str::trim).unwrap_or("")
}

fn variation_written<'a>(proposal: &'a Proposal, label: &str) -> &'a Variation {
    proposal
        .variations
        .iter()
        .find(|v| v.label == label)
        .unwrap_or(&proposal.variations[0])
}

fn what_the_user_has(written: &Variation, variations: usize) -> String {
    if written.label.is_empty() {
        "The user sees the proposal in their editor, can hear it, and decides whether to accept it.".to_string()
    } else {
        format!(
            "It is variation {} of {variations} in the proposal so far; the user switches between the variations, \
             hears each, and decides whether to accept one.",
            quoted_name(&written.label)
        )
    }
}

fn track_name(tracks: &[Track], id: TrackId) -> &str {
    tracks.iter().find(|t| t.id == id).map_or("", |t| t.name.as_str())
}

fn with_other_tracks(written: &Variation, tracks: &[Track]) -> String {
    match written.parts.len() {
        1 => String::new(),
        _ => {
            let names: Vec<String> = written.parts.iter().map(|part| quoted_name(track_name(tracks, part.track))).collect();
            format!(" It is one with what is already proposed for other tracks: together they change {}.", names.join(", "))
        }
    }
}

fn part_written_on<'a>(written: &'a Variation, tracks: &[Track], track: &str) -> Option<&'a Part> {
    written.parts.iter().find(|part| track_name(tracks, part.track) == track)
}

fn write_summary(proposal: Option<&Proposal>, tracks: &[Track], locks: &Locks, write: &NotesWriteDto) -> String {
    let read_back = proposal.and_then(|proposal| {
        let written = variation_written(proposal, write.variation_label());
        part_written_on(written, tracks, &write.track).map(|part| (proposal, written, part))
    });
    let Some((proposal, written, part)) = read_back else {
        return format!(
            "Written for the track {}, but the app cannot read back what the proposal does there. The music has not changed.",
            quoted_name(&write.track)
        );
    };
    let what_the_user_has = what_the_user_has(written, proposal.variations.len());
    let with_others = with_other_tracks(written, tracks);
    format!(
        "Proposed on the track {}: {} note(s) in place of the {} that start there now.{with_others} \
         {what_the_user_has} The music has not changed.{}",
        quoted_name(&write.track),
        part.added.len(),
        part.removed.len(),
        as_picked_on_the_card(Some(proposal), locks)
    )
}

fn notes_written(session: &mut Session, write: &NotesWriteDto) -> Result<String, String> {
    proposed_telling_what_was_set_aside(session, |session| {
        session.write_notes(write.as_write()).map_err(|e| e.to_string())?;
        Ok(write_summary(session.proposal(), session.project().tracks(), &session.project().locks(), write))
    })
}

#[tauri::command]
pub(crate) fn write_notes(state: tauri::State<'_, AppState>, write: NotesWriteDto) -> Result<WriteResult, String> {
    write_asked(&state, write)
}

fn write_asked(state: &AppState, write: NotesWriteDto) -> Result<WriteResult, String> {
    claude_waits(state)?;
    let mut session = session_taken_now(&state.session)?;
    let summary = notes_written(&mut session, &write)?;
    match play_session(state, session) {
        Ok(session) => Ok(WriteResult::of(summary, &session)),
        Err(unplayed) => {
            let told = with_the_play_problem(summary, &unplayed);
            match session_taken_now(&state.session) {
                Ok(session) => Ok(WriteResult::of(told, &session)),
                Err(_) => Err(told),
            }
        }
    }
}

fn with_the_play_problem(summary: String, problem: &str) -> String {
    format!("{summary} The notes were written, but the app could not get the project ready to play, so the user may not hear the proposal: {problem}.")
}

#[derive(Serialize)]
pub(crate) struct AcceptResult {
    #[serde(flatten)]
    edit: EditResult,
    accepted: bool,
    variation: Option<String>,
    tracks: Vec<PickRowView>,
}

#[derive(Default)]
struct Taken {
    variation: Option<String>,
    tracks: Vec<PickRowView>,
}

fn to_be_taken(proposal: Option<&Proposal>, locks: &Locks, id: u32) -> Taken {
    Taken {
        variation: variation_to_be_accepted(proposal, id),
        tracks: proposal.filter(|open| open.id == id).map_or_else(Vec::new, |open| rows_of(open, locks)),
    }
}

fn variation_to_be_accepted(proposal: Option<&Proposal>, id: u32) -> Option<String> {
    let open = proposal.filter(|p| p.id == id && p.variations.len() > 1)?;
    open.picked_for_every_track().map(|picked| open.variations[picked].label.clone())
}

#[cfg(debug_assertions)]
const REFUSE_ONE_ACCEPT: &str = "SAW_REFUSE_ONE_ACCEPT";

#[cfg(debug_assertions)]
const REFUSED_FOR_A_HAND_CHECK: &str = "the app was started with SAW_REFUSE_ONE_ACCEPT, so it refused this accept once";

#[cfg(debug_assertions)]
static ONE_ACCEPT_REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(debug_assertions)]
fn refused_for_a_hand_check(session: &mut Session, id: u32, asked: bool, spent: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    let refuses = asked && session.proposal().is_some_and(|open| open.id == id) && !spent.swap(true, Ordering::SeqCst);
    if refuses && session.refuse_accept(id, REFUSED_FOR_A_HAND_CHECK) {
        return Err(REFUSED_FOR_A_HAND_CHECK.to_string());
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn accept_proposal(state: tauri::State<'_, AppState>, id: u32) -> Result<AcceptResult, String> {
    proposal_accepted(&state, id)
}

fn proposal_accepted(state: &AppState, id: u32) -> Result<AcceptResult, String> {
    #[cfg(debug_assertions)]
    refused_for_a_hand_check(
        &mut *session_taken_now(&state.session)?,
        id,
        std::env::var_os(REFUSE_ONE_ACCEPT).is_some(),
        &ONE_ACCEPT_REFUSED,
    )?;
    let mut taken = None;
    let edit = change(state, |session| {
        let chosen = to_be_taken(session.proposal(), &session.project().locks(), id);
        let added = session.accept(id)?;
        taken = added.as_ref().map(|_| chosen);
        Ok(added.unwrap_or_default())
    })?;
    let accepted = taken.is_some();
    let Taken { variation, tracks } = taken.unwrap_or_default();
    Ok(AcceptResult {
        edit,
        accepted,
        variation,
        tracks,
    })
}

#[tauri::command]
pub(crate) fn reject_proposal(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.reject();
    let session = play_session(&state, session)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn bring_back(state: tauri::State<'_, AppState>, id: u32) -> Result<WriteResult, BringBackRefused> {
    brought_back(&state, id)
}

#[tauri::command]
pub(crate) fn claude_brings_back(state: tauri::State<'_, AppState>, id: u32) -> Result<WriteResult, BringBackRefused> {
    claude_brought_back(&state, id)
}

fn claude_brought_back(state: &AppState, id: u32) -> Result<WriteResult, BringBackRefused> {
    claude_waits(state)?;
    brought_back(state, id)
}

#[tauri::command]
pub(crate) fn claude_may_import(state: tauri::State<'_, AppState>, track: Option<String>, bar: u32) -> Result<(), String> {
    import_may_land(&state, track.as_deref(), bar)
}

fn import_may_land(state: &AppState, track: Option<&str>, bar: u32) -> Result<(), String> {
    claude_waits(state)?;
    lock(&state.session, "session")?.import_checked(track, bar).map_err(|e| e.to_string())
}

fn brought_back(state: &AppState, id: u32) -> Result<WriteResult, BringBackRefused> {
    let mut session = session_taken_now(&state.session)?;
    let brought = session.bring_back(id).map_err(|refusal| BringBackRefused::of(&refusal))?;
    let summary = brought_back_summary(&brought, session.proposal(), &session.project().locks());
    let session = play_session(state, session)?;
    Ok(WriteResult::of(summary, &session))
}

fn brought_back_summary(brought: &BroughtBack, open: Option<&Proposal>, locks: &Locks) -> String {
    brought.to_string() + &as_picked_on_the_card(open, locks)
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub(crate) struct BringBackRefused {
    said: String,
    shown: String,
}

impl BringBackRefused {
    fn of(refusal: &BringBackError) -> Self {
        BringBackRefused {
            said: refusal.to_string(),
            shown: refusal.shown(),
        }
    }
}

impl From<String> for BringBackRefused {
    fn from(failure: String) -> Self {
        BringBackRefused {
            said: failure.clone(),
            shown: failure,
        }
    }
}

#[tauri::command]
pub(crate) fn list_set_aside(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let session = session_taken_now(&state.session)?;
    Ok(session.set_aside_in_words(SystemTime::now()))
}

#[tauri::command]
pub(crate) fn pick_variation(state: tauri::State<'_, AppState>, id: u32, track: Option<u32>, index: usize) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.pick_variation(id, track.map(TrackId), index);
    let session = play_session(&state, session)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn leave_out(state: tauri::State<'_, AppState>, id: u32, track: u32, left_out: bool) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.leave_out(id, TrackId(track), left_out);
    let session = play_session(&state, session)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn take_only_bars(state: tauri::State<'_, AppState>, id: u32, bars: Option<(u32, u32)>) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.take_only_bars(id, bars);
    let session = play_session(&state, session)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn pick_variation_named(state: tauri::State<'_, AppState>, track: String, variation: String) -> Result<WriteResult, String> {
    let mut session = session_taken_now(&state.session)?;
    let picked = session.pick_variation_named(&track, &variation).map_err(|e| e.to_string())?;
    let summary = picked_summary(&picked, session.proposal(), &session.project().locks());
    let session = play_session(&state, session)?;
    Ok(WriteResult::of(summary, &session))
}

fn picked_summary(picked: &Picked, open: Option<&Proposal>, locks: &Locks) -> String {
    picked.to_string() + &as_picked_on_the_card(open, locks)
}

#[tauri::command]
pub(crate) fn set_hearing(state: tauri::State<'_, AppState>, hearing: HearingDto) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.hear(hearing.into());
    let session = play_session(&state, session)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
pub(crate) fn tool_request(tool: String, fields: serde_json::Value, said: String) -> Result<serde_json::Value, String> {
    saw_core::tool_input::tool_request(&tool, &fields, &said)
}

#[tauri::command]
pub(crate) fn read_region(state: tauri::State<'_, AppState>, start_bar: u32, end_bar: u32) -> Result<String, String> {
    let session = session_taken_now(&state.session)?;
    session
        .project()
        .read_region_with(start_bar, end_bar, session.audio_missing())
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SelectedDto {
    Notes(Vec<NoteRefDto>),
    Clip(u32),
}

fn context_for(session: &Session, selected: SelectedDto, showing: Option<TrackId>) -> String {
    match selected {
        SelectedDto::Notes(notes) => session.chat_context(&refs(notes), showing),
        SelectedDto::Clip(clip) => session.clip_chat_context(ClipId(clip), showing),
    }
}

#[tauri::command]
pub(crate) fn chat_context(state: tauri::State<'_, AppState>, selected: SelectedDto, showing: Option<u32>) -> Result<String, String> {
    context_asked(&state, selected, showing)
}

pub(crate) fn context_asked(state: &AppState, selected: SelectedDto, showing: Option<u32>) -> Result<String, String> {
    let click = lock(&state.engine, "engine")?.click_sound().unless_as_built_in_words();
    let plugins = lock(&state.scan, "plugin scan")?.for_the_core().in_words();
    let session = session_taken_now(&state.session)?;
    let recording = state.keys.recording();
    let voice = lock(&state.voice, "voice")?;
    let taking = recording_in_words(&session, recording, voice.listens());
    let landed = beatbox_landed_in_words(&session, voice.beatbox_landed());
    Ok(format!("{}{taking}{landed}{click}{plugins}", context_for(&session, selected, showing.map(TrackId))))
}

fn recording_in_words(session: &Session, recording: Option<TrackId>, listens: Option<&Listens>) -> String {
    let doing = match listens {
        None => "recording",
        Some(Listens::Hum) => "humming",
        Some(Listens::Beatbox(_)) => "beatboxing",
    };
    recording
        .and_then(|track| track_of(session.project(), track))
        .map(|track| format!("The user is {doing} onto {}.\n", quoted_name(&track.name)))
        .unwrap_or_default()
}

fn beatbox_landed_in_words(session: &Session, landed: Option<BeatboxLanded>) -> String {
    let Some(BeatboxLanded { track, hits: HitsCounted { hits, unclear } }) = landed else { return String::new() };
    let Some(track) = track_of(session.project(), track) else { return String::new() };
    let made = match hits {
        1 => "1 hit".to_string(),
        hits => format!("{hits} hits"),
    };
    let unclear = match unclear {
        0 => String::new(),
        1 => " 1 of them did not clearly match a sound the user taught and went on the nearest pad.".to_string(),
        unclear => format!(" {unclear} of them did not clearly match a sound the user taught and went on the nearest pad."),
    };
    format!("The user's last beatbox take put {made} on {} as drum notes.{unclear}\n", quoted_name(&track.name))
}

fn clip_id_at(session: &Session, track: TrackId, tick: u64) -> Result<u32, String> {
    session.project().clip_at(track, tick).map(|placement| placement.clip.0).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn clip_at(state: tauri::State<'_, AppState>, track_id: u32, tick: u64) -> Result<u32, String> {
    let session = session_taken_now(&state.session)?;
    clip_id_at(&session, TrackId(track_id), tick)
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BarsAndBeatsDto {
    start_bar: u32,
    start_beat: Option<u32>,
    end_bar: u32,
    end_beat: Option<u32>,
}

impl From<BarsAndBeatsDto> for BarsAndBeats {
    fn from(BarsAndBeatsDto { start_bar, start_beat, end_bar, end_beat }: BarsAndBeatsDto) -> Self {
        BarsAndBeats { start_bar, start_beat, end_bar, end_beat }
    }
}

fn note_ids_starting_in(session: &Session, track: TrackId, span: BarsAndBeats, pitches: &str) -> Result<Vec<NoteRefDto>, String> {
    refs_for_the_page(session.project().notes_starting_in_beats(track, span, pitches))
}

#[tauri::command]
pub(crate) fn notes_starting_in(state: tauri::State<'_, AppState>, track_id: u32, span: BarsAndBeatsDto, pitches: String) -> Result<Vec<NoteRefDto>, String> {
    let session = session_taken_now(&state.session)?;
    note_ids_starting_in(&session, TrackId(track_id), span.into(), &pitches)
}

fn note_ids_named(session: &Session, track: TrackId, lines: &str) -> Result<Vec<NoteRefDto>, String> {
    refs_for_the_page(session.project().notes_named(track, lines))
}

fn refs_for_the_page(found: Result<Vec<NoteRef>, impl ToString>) -> Result<Vec<NoteRefDto>, String> {
    found.map(|refs| refs.into_iter().map(NoteRefDto::from).collect()).map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn notes_named(state: tauri::State<'_, AppState>, track_id: u32, lines: String) -> Result<Vec<NoteRefDto>, String> {
    let session = session_taken_now(&state.session)?;
    note_ids_named(&session, TrackId(track_id), &lines)
}

fn selection_words(session: &Session, notes: Vec<NoteRefDto>) -> String {
    session.project().selection_in_words(&refs(notes))
}

#[tauri::command]
pub(crate) fn selection_in_words(state: tauri::State<'_, AppState>, notes: Vec<NoteRefDto>) -> Result<String, String> {
    let session = session_taken_now(&state.session)?;
    Ok(selection_words(&session, notes))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use saw_core::{MAX_TRANSFORM_OPERATIONS, TransformError, PluginsFound, PointAsked, ClipChange, CurveSetting, Command, CycleAsked, Key, MixChange, ProjectSettings, Sound, TimeSignature, TrackChange, TrackKind};
    use crate::testing::{DEMO_BAR_1_REWRITE, demo_session, edit_result, keys_of, note, page_json, rewrite_bar_1};

    fn track_changed(session: &mut Session, change: &TrackChangeAsked, found: &PluginsFound) -> Result<(String, SettingsChange), String> {
        track_change_said(session.change_track(change.as_change(found)), change)
    }

    #[test]
    fn a_tool_request_is_checked_by_the_core_and_given_to_the_page_in_its_own_shape() {
        let split = serde_json::json!({ "operation": "split", "track": "Synth", "bar": 3 });

        assert_eq!(
            tool_request("change_clip".to_string(), split, "the split".to_string()),
            Ok(serde_json::json!({ "type": "split", "track": "Synth", "bar": 3 }))
        );
        assert_eq!(
            tool_request("read_region".to_string(), serde_json::json!({}), "{}".to_string()),
            Err("INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got {}".to_string())
        );
    }

    #[test]
    fn a_refused_bring_back_gives_the_page_claudes_words_and_the_cards() {
        let refusal = BringBackError::TrackGone { name: "<Bass>".to_string() };

        let refused = page_json(BringBackRefused::of(&refusal));

        assert_eq!(refused["said"], "Can't bring back: the track \"\\u003cBass\\u003e\" is gone");
        assert_eq!(refused["shown"], "Can't bring back: the track “<Bass>” is gone");
    }

    fn transform(json: &str) -> Transform {
        serde_json::from_str::<TransformAsked>(json).expect("the page's words for a transform").into()
    }

    #[test]
    fn the_pages_words_for_a_selection_are_its_notes_or_one_clip() {
        let session = demo_session();
        let track = &session.project().tracks()[0];
        let clip = track.placements[0].clip;
        let as_the_page_says = |json: &str| serde_json::from_str::<SelectedDto>(json).expect("the page's words for a selection");

        let for_a_clip = context_for(&session, as_the_page_says(&format!(r#"{{"clip":{}}}"#, clip.0)), None);
        let for_no_notes = context_for(&session, as_the_page_says(r#"{"notes":[]}"#), None);

        assert!(for_a_clip.contains(&format!("Selected: clip \"{}\" on \"{}\"", session.project().clip(clip).expect("placed").name(), track.name)), "{for_a_clip}");
        assert!(for_no_notes.contains("Nothing is selected."), "{for_no_notes}");
    }

    #[test]
    fn while_a_take_runs_the_context_says_which_track_the_user_is_recording_onto() {
        let session = demo_session();
        let track = &session.project().tracks()[0];

        assert_eq!(recording_in_words(&session, Some(track.id), None), format!("The user is recording onto \"{}\".\n", track.name));
        assert_eq!(recording_in_words(&session, None, None), "");
    }

    #[test]
    fn while_a_voice_take_runs_the_context_says_the_user_is_humming_onto_the_track() {
        let session = demo_session();
        let track = &session.project().tracks()[0];

        assert_eq!(recording_in_words(&session, Some(track.id), Some(&Listens::Hum)), format!("The user is humming onto \"{}\".\n", track.name));
    }

    #[test]
    fn while_a_beatbox_take_runs_the_context_says_the_user_is_beatboxing_onto_the_track() {
        let session = demo_session();
        let track = &session.project().tracks()[0];
        let beatboxing = Listens::Beatbox(saw_core::TaughtSounds::default());

        assert_eq!(recording_in_words(&session, Some(track.id), Some(&beatboxing)), format!("The user is beatboxing onto \"{}\".\n", track.name));
    }

    #[test]
    fn after_a_beatbox_take_the_context_names_it_and_its_hit_count() {
        let session = demo_session();
        let track = &session.project().tracks()[0];
        let landed = |hits, unclear| Some(BeatboxLanded { track: track.id, hits: HitsCounted { hits, unclear } });

        assert_eq!(beatbox_landed_in_words(&session, landed(16, 0)), format!("The user's last beatbox take put 16 hits on \"{}\" as drum notes.\n", track.name));
        assert_eq!(
            beatbox_landed_in_words(&session, landed(1, 1)),
            format!(
                "The user's last beatbox take put 1 hit on \"{}\" as drum notes. 1 of them did not clearly match a sound the user taught and went on the nearest pad.\n",
                track.name
            )
        );
        assert!(beatbox_landed_in_words(&session, landed(5, 2)).contains(" 2 of them did not clearly match"));
        assert_eq!(beatbox_landed_in_words(&session, None), "");
    }

    #[test]
    fn claudes_context_ends_with_the_instrument_and_effect_plugins_the_scan_found_and_their_ids() {
        let (state, _processor) = crate::testing::app_state_on_an_engine(demo_session(), 48_000);
        let nothing_selected = || serde_json::from_str::<SelectedDto>(r#"{"notes":[]}"#).expect("the page's words for a selection");
        assert!(context_asked(&state, nothing_selected(), None).expect("a context").ends_with(
            "SAW has found no instrument plugins.\n\
             Effect plugins SAW has found, each by name, maker and kind, with the id change_track's add_effect takes: \
             \"Reverb\" by \"SAW\", kind Reverb (id \"saw:reverb\"); \"Filter\" by \"SAW\", kind Filter (id \"saw:filter\").\n"
        ));

        *state.scan.lock().expect("the scan") = crate::testing::scan_that_found(vec![crate::testing::lowpass_found(), crate::testing::dls_found()]);
        let context = context_asked(&state, nothing_selected(), None).expect("a context");

        assert!(
            context.ends_with(
                "Instrument plugins SAW has found, each by name and maker, with the id change_track's set_plugin takes: \
                 \"DLSMusicDevice\" by \"Apple\" (id \"au:aumu:dls :appl\").\n\
                 Effect plugins SAW has found, each by name, maker and kind, with the id change_track's add_effect takes: \
                 \"Reverb\" by \"SAW\", kind Reverb (id \"saw:reverb\"); \"Filter\" by \"SAW\", kind Filter (id \"saw:filter\"); \"AULowpass\" by \"Apple\", kind EQ (id \"au:aufx:lpas:appl\").\n"
            ),
            "{context}"
        );
    }

    #[test]
    fn claudes_set_plugin_is_checked_against_the_scan_and_makes_a_card() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].name.clone();
        let found = crate::testing::scan_that_found(vec![crate::testing::dls_found(), crate::testing::lowpass_found()]).for_the_core();
        let asked = |json: serde_json::Value| serde_json::from_value::<TrackChangeAsked>(json).expect("the page's words for a change to the tracks");

        let (summary, _) = track_changed(&mut session, &asked(serde_json::json!({ "type": "setPlugin", "track": track, "plugin": "au:aumu:dls :appl" })), &found).unwrap();
        assert!(summary.contains(&format!("The track \"{track}\" plays the plugin \"DLSMusicDevice\"")), "{summary}");

        let effect = track_changed(&mut session, &asked(serde_json::json!({ "type": "setPlugin", "track": track, "plugin": "au:aufx:lpas:appl" })), &found);
        assert_eq!(effect.map(|_| ()), Err("nothing was changed: \"AULowpass\" is an effect plugin, not an instrument, so it cannot play a track's notes.".to_string()));

        let (summary, _) = track_changed(&mut session, &asked(serde_json::json!({ "type": "clearPlugin", "track": track })), &found).unwrap();
        assert!(summary.contains("plays its built-in sound"), "{summary}");
    }

    #[test]
    fn claudes_add_effect_and_remove_effect_are_checked_against_the_scan_and_make_cards() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].name.clone();
        let found = crate::testing::scan_that_found(vec![crate::testing::dls_found(), crate::testing::lowpass_found()]).for_the_core();
        let asked = |json: serde_json::Value| serde_json::from_value::<TrackChangeAsked>(json).expect("the page's words for a change to the tracks");

        let (summary, _) = track_changed(&mut session, &asked(serde_json::json!({ "type": "addEffect", "track": track, "plugin": "au:aufx:lpas:appl" })), &found).unwrap();
        assert!(summary.contains(&format!("Added the effect \"AULowpass\" to the track \"{track}\", in place 1")), "{summary}");
        assert_eq!(session.project().tracks()[0].strip.effects.iter().map(|effect| effect.id.as_str()).collect::<Vec<_>>(), ["au:aufx:lpas:appl"]);

        let instrument = track_changed(&mut session, &asked(serde_json::json!({ "type": "addEffect", "track": track, "plugin": "au:aumu:dls :appl" })), &found);
        assert!(instrument.unwrap_err().contains("\"DLSMusicDevice\" is an instrument plugin, not an effect"));

        let (summary, _) = track_changed(&mut session, &asked(serde_json::json!({ "type": "removeEffect", "track": track, "place": 0 })), &found).unwrap();
        assert!(summary.contains(&format!("Removed the effect \"AULowpass\" from place 1 on the track \"{track}\"")), "{summary}");
        assert!(session.project().tracks()[0].strip.effects.is_empty());
    }

    #[test]
    fn claudes_add_effect_with_an_empty_track_lands_on_the_master_and_the_shell_wants_the_masters_chain_started() {
        let mut session = demo_session();
        let found = crate::testing::scan_that_found(vec![crate::testing::lowpass_found()]).for_the_core();
        let asked = |json: serde_json::Value| serde_json::from_value::<TrackChangeAsked>(json).expect("the page's words for a change to the tracks");

        let (summary, _) = track_changed(&mut session, &asked(serde_json::json!({ "type": "addEffect", "track": "", "plugin": "au:aufx:lpas:appl" })), &found).unwrap();

        assert!(summary.contains("Added the effect \"AULowpass\" to Master, in place 1"), "{summary}");
        let wanted = crate::effect_helpers::effects_wanted(session.project());
        assert!(wanted.iter().any(|(strip, effects)| *strip == saw_core::StripKey::Master && effects.len() == 1), "{wanted:?}");
    }

    #[test]
    fn the_page_is_given_the_clip_at_a_tick_or_clip_ats_own_refusal() {
        let session = demo_session();
        let track = &session.project().tracks()[0];
        let clip = track.placements[0].clip;
        let past_the_project_end = session.project().length_ticks();

        assert_eq!(clip_id_at(&session, track.id, 0), Ok(clip.0));
        assert_eq!(
            clip_id_at(&session, track.id, past_the_project_end),
            Err(session.project().clip_at(track.id, past_the_project_end).expect_err("no clip past the end").to_string())
        );
    }

    #[test]
    fn the_page_is_given_the_notes_of_the_pitches_starting_in_some_bars_or_the_cores_refusal() {
        let session = demo_session();
        let track = &session.project().tracks()[0];
        let bar = session.project().time_signature().ticks_per_bar();
        let bar_1 = session.project().read_region(1, 1).expect("the demo has a bar 1");
        let pitch = bar_1.lines().find(|line| line.starts_with("1.")).and_then(|line| line.split_whitespace().nth(1)).expect("a note line in bar 1");
        let of_that_pitch = session.project().notes_starting_in(track.id, 0..bar, pitch).expect("the demo's first track");
        let not_a_pitch = "H9";

        let found = page_json(note_ids_starting_in(&session, track.id, BAR_1, pitch).expect("the core answers"));

        assert!(!of_that_pitch.is_empty(), "the demo has notes in bar 1");
        assert_eq!(found, serde_json::json!(of_that_pitch.iter().map(|r| serde_json::json!({ "clipId": r.clip.0, "noteId": r.note.0 })).collect::<Vec<_>>()));
        assert_eq!(
            note_ids_starting_in(&session, track.id, BAR_1, not_a_pitch).map(|_| ()),
            Err(session.project().notes_starting_in(track.id, 0..bar, not_a_pitch).expect_err("no such pitch").to_string())
        );
    }

    const BAR_1: BarsAndBeats = BarsAndBeats { start_bar: 1, start_beat: None, end_bar: 1, end_beat: None };

    #[test]
    fn the_page_asks_in_bars_and_beats_and_the_core_reads_them_against_the_meter() {
        let session = demo_session();
        let track = &session.project().tracks()[0];
        let span: BarsAndBeatsDto = serde_json::from_value(serde_json::json!({ "startBar": 1, "startBeat": 2, "endBar": 1, "endBeat": null })).expect("the page's span");
        let past_the_meter = BarsAndBeats { start_beat: Some(9), ..BAR_1 };

        let found = note_ids_starting_in(&session, track.id, span.into(), "").map(|refs| refs.len());

        assert_eq!(found, Ok(session.project().notes_starting_in_beats(track.id, BarsAndBeats { start_beat: Some(2), ..BAR_1 }, "").expect("the core answers").len()));
        assert_eq!(
            note_ids_starting_in(&session, track.id, past_the_meter, "").map(|_| ()),
            Err(session.project().notes_starting_in_beats(track.id, past_the_meter, "").expect_err("no beat 9").to_string())
        );
    }

    #[test]
    fn the_page_is_given_the_notes_a_line_names_or_the_cores_refusal() {
        let session = demo_session();
        let track = &session.project().tracks()[0];
        let bar_1 = session.project().read_region(1, 1).expect("the demo has a bar 1");
        let line = bar_1.lines().find(|line| line.starts_with("1.")).expect("a note line in bar 1");
        let named = session.project().notes_named(track.id, line).expect("the core finds it");
        let nothing_there = "64.4.959 C-1";

        let found = page_json(note_ids_named(&session, track.id, line).expect("the page is given it"));

        assert!(!named.is_empty());
        assert_eq!(found, serde_json::json!(named.iter().map(|r| serde_json::json!({ "clipId": r.clip.0, "noteId": r.note.0 })).collect::<Vec<_>>()));
        assert_eq!(
            note_ids_named(&session, track.id, nothing_there).map(|_| ()),
            Err(session.project().notes_named(track.id, nothing_there).expect_err("nothing there").to_string())
        );
    }

    fn as_the_page_sends(notes: &[NoteRef]) -> Vec<NoteRefDto> {
        let sent = notes.iter().map(|r| serde_json::json!({ "clipId": r.clip.0, "noteId": r.note.0 })).collect::<Vec<_>>();
        serde_json::from_value(serde_json::json!(sent)).expect("the page's notes")
    }

    #[test]
    fn the_page_is_given_the_selection_in_the_words_claudes_context_gives_it() {
        let session = demo_session();
        let track = &session.project().tracks()[0];
        let bar_1 = session.project().read_region(1, 1).expect("the demo has a bar 1");
        let line = bar_1.lines().find(|line| line.starts_with("1.")).expect("a note line in bar 1");
        let named = session.project().notes_named(track.id, line).expect("the core finds it");
        assert_eq!(selection_words(&session, as_the_page_sends(&named)), session.project().selection_in_words(&named));
        assert!(selection_words(&session, Vec::new()).starts_with("Nothing is selected"));
    }

    #[test]
    fn the_pages_words_for_each_transform_are_the_ones_read_here() {
        assert_eq!(transform(r#"{"type":"transpose","semitones":-12}"#), Transform::Transpose { semitones: -12 });
        assert_eq!(transform(r#"{"type":"quantise","stepTicks":240}"#), Transform::Quantise { step_ticks: 240 });
        assert_eq!(transform(r#"{"type":"swing","stepTicks":480,"percent":60}"#), Transform::Swing { step_ticks: 480, percent: 60 });
        assert_eq!(transform(r#"{"type":"snapEnds","stepTicks":480}"#), Transform::SnapEnds { step_ticks: 480 });
        assert_eq!(transform(r#"{"type":"setVelocity","velocity":90}"#), Transform::SetVelocity { velocity: 90 });
        assert_eq!(transform(r#"{"type":"scaleVelocity","percent":80}"#), Transform::ScaleVelocity { percent: 80 });
        assert_eq!(transform(r#"{"type":"changeVelocity","amount":-10}"#), Transform::ChangeVelocity { amount: -10 });
        assert_eq!(transform(r#"{"type":"move","ticks":-480}"#), Transform::Move { ticks: -480 });
        assert_eq!(transform(r#"{"type":"setLength","ticks":960}"#), Transform::SetLength { ticks: 960 });
        assert_eq!(transform(r#"{"type":"scaleLength","percent":50}"#), Transform::ScaleLength { percent: 50 });
        assert_eq!(transform(r#"{"type":"changeLength","ticks":240}"#), Transform::ChangeLength { ticks: 240 });
        assert_eq!(transform(r#"{"type":"shiftPad","pads":-1}"#), Transform::ShiftPad { pads: -1 });
    }

    #[test]
    fn the_pages_words_for_a_change_to_the_tracks_a_copy_and_a_mix_are_the_ones_read_here() {
        let set_sound: TrackChangeAsked = serde_json::from_str(r#"{"type":"setSound","track":"Synth","sound":"bass"}"#).unwrap();
        assert!(matches!(set_sound, TrackChangeAsked::SetSound { .. }));
        let duplicate: TrackChangeAsked = serde_json::from_str(r#"{"type":"duplicate","track":"Bass","name":null}"#).unwrap();
        assert!(matches!(duplicate, TrackChangeAsked::Duplicate { name: None, .. }));
        let copy: BarsCopyDto = serde_json::from_str(
            r#"{"track":null,"fromStartBar":1,"fromEndBar":4,"toStartBar":5,"toBeat":0,"times":3,"variation":null,"into":2,"summary":"The verse played three times.","onTop":false}"#,
        )
        .unwrap();
        assert_eq!((copy.from_start_bar, copy.from_end_bar, copy.to_start_bar, copy.times, copy.into), (1, 4, 5, 3, Some(2)));
        let mix: MixAsked = serde_json::from_str(r#"{"track":"Bass","muted":true,"soloed":null,"volumePercent":60}"#).unwrap();
        assert_eq!((mix.muted, mix.soloed, mix.volume_percent), (Some(true), None, Some(60)));
    }

    #[test]
    fn the_pages_words_for_each_tool_and_proposal_answer_are_the_ones_written_here() {
        assert_eq!(
            keys_of(&page_json(AcceptResult {
                edit: edit_result(),
                accepted: true,
                variation: None,
                tracks: Vec::new(),
            })),
            ["accepted", "notes", "project", "tracks", "variation"]
        );
        let project = || ProjectView::of(&demo_session());
        assert_eq!(
            keys_of(&page_json(SettingsResult {
                summary: String::new(),
                changes: Vec::new(),
                step: 1,
                project: project(),
            })),
            ["changes", "project", "step", "summary"]
        );
        assert_eq!(
            keys_of(&page_json(WriteResult {
                summary: String::new(),
                project: project(),
            })),
            ["project", "summary"]
        );
    }

    fn settings(json: &str) -> Result<ProjectSettings, String> {
        serde_json::from_str::<SettingsAsked>(json).expect("the model's words for settings").as_settings()
    }

    const NO_SETTINGS: &str = r#""lengthBars":null,"cycleStartBar":null,"cycleEndBar":null,"tempoBpm":null"#;

    #[test]
    fn settings_from_the_model_become_the_cores() {
        assert_eq!(
            settings(r#"{"lengthBars":8,"cycleStartBar":1,"cycleEndBar":4,"tempoBpm":90.0,"key":{"root":9,"scale":"minor"},"clearKey":false}"#),
            Ok(ProjectSettings {
                time_signature: None,
                length_bars: Some(8),
                cycle: Some(CycleAsked::bars(1, 4)),
                cycling: None,
                tempo_bpm: Some(90.0),
                key: Some(KeyChange::Set(Key::named(9, "minor").unwrap())),
                master_volume: None,
            })
        );
        assert_eq!(
            settings(&format!(r#"{{{NO_SETTINGS},"key":null,"clearKey":false,"masterVolume":70}}"#)),
            Ok(ProjectSettings { master_volume: Some(70), ..ProjectSettings::default() })
        );
        assert_eq!(
            settings(&format!(r#"{{{NO_SETTINGS},"key":null,"clearKey":true}}"#)),
            Ok(ProjectSettings {
                key: Some(KeyChange::Clear),
                ..ProjectSettings::default()
            })
        );
        assert_eq!(settings(&format!(r#"{{{NO_SETTINGS},"key":null,"clearKey":false}}"#)), Ok(ProjectSettings::default()));
        assert_eq!(
            settings(&format!(r#"{{{NO_SETTINGS},"timeSignature":{{"numerator":6,"denominator":8}},"key":null,"clearKey":false}}"#)),
            Ok(ProjectSettings { time_signature: Some(TimeSignature::new(6, 8)), ..ProjectSettings::default() })
        );
        assert!(settings(&format!(r#"{{{NO_SETTINGS},"timeSignature":{{"numerator":4,"denominator":3}},"key":null,"clearKey":false}}"#)).is_err());
    }

    #[test]
    fn a_cycle_needs_both_its_bars_or_neither() {
        assert_eq!(
            settings(r#"{"lengthBars":null,"cycleStartBar":2,"cycleEndBar":null,"tempoBpm":null,"key":null,"clearKey":false}"#),
            Err("nothing was changed: give both cycle_start_bar and cycle_end_bar, or neither".to_string())
        );
        assert_eq!(
            settings(r#"{"lengthBars":null,"cycleStartBar":null,"cycleEndBar":3,"tempoBpm":null,"key":null,"clearKey":true}"#),
            Err("nothing was changed: give both cycle_start_bar and cycle_end_bar, or neither".to_string()),
            "the cycle is checked before the key"
        );
    }

    #[test]
    fn one_cycle_bar_with_a_beat_is_refused_as_a_cycle_needing_both_its_bars_or_neither() {
        for bars_and_beats in [
            r#""cycleStartBar":2,"cycleEndBar":null,"cycleStartBeat":3,"cycleEndBeat":null"#,
            r#""cycleStartBar":null,"cycleEndBar":3,"cycleStartBeat":null,"cycleEndBeat":2"#,
        ] {
            assert_eq!(
                settings(&format!(r#"{{"lengthBars":null,{bars_and_beats},"tempoBpm":null,"key":null,"clearKey":false}}"#)),
                Err("nothing was changed: give both cycle_start_bar and cycle_end_bar, or neither".to_string())
            );
        }
    }

    #[test]
    fn a_cycle_with_both_bars_and_only_an_end_beat_becomes_the_cores() {
        assert_eq!(
            settings(r#"{"lengthBars":null,"cycleStartBar":2,"cycleEndBar":3,"cycleStartBeat":null,"cycleEndBeat":2,"tempoBpm":null,"key":null,"clearKey":false}"#),
            Ok(ProjectSettings {
                cycle: Some(CycleAsked { start_bar: 2, start_beat: None, end_bar: 3, end_beat: Some(2) }),
                ..ProjectSettings::default()
            })
        );
    }

    #[test]
    fn a_cycle_in_beats_from_the_model_becomes_the_cores() {
        assert_eq!(
            settings(r#"{"lengthBars":null,"cycleStartBar":4,"cycleEndBar":4,"cycleStartBeat":3,"cycleEndBeat":null,"tempoBpm":null,"key":null,"clearKey":false}"#),
            Ok(ProjectSettings {
                cycle: Some(CycleAsked { start_bar: 4, start_beat: Some(3), end_bar: 4, end_beat: None }),
                ..ProjectSettings::default()
            })
        );
    }

    #[test]
    fn a_cycle_beat_without_the_cycle_bars_is_refused() {
        for beats in [r#""cycleStartBeat":3,"cycleEndBeat":null"#, r#""cycleStartBeat":null,"cycleEndBeat":2"#] {
            assert_eq!(
                settings(&format!(r#"{{{NO_SETTINGS},{beats},"key":null,"clearKey":false}}"#)),
                Err("nothing was changed: cycle_start_beat and cycle_end_beat go with the cycle bars; give cycle_start_bar and cycle_end_bar with them".to_string())
            );
        }
    }

    #[test]
    fn a_key_and_no_key_together_are_refused() {
        assert_eq!(
            settings(&format!(r#"{{{NO_SETTINGS},"key":{{"root":0,"scale":"major"}},"clearKey":true}}"#)),
            Err("nothing was changed: give a key or ask for none, not both".to_string())
        );
    }

    #[test]
    fn a_key_that_does_not_exist_is_refused_in_the_cores_words_saying_nothing_changed() {
        assert_eq!(
            settings(&format!(r#"{{{NO_SETTINGS},"key":{{"root":0,"scale":"nope"}},"clearKey":false}}"#)),
            Err(format!("nothing was changed: {}", Key::named(0, "nope").unwrap_err()))
        );
    }

    const SET_ASIDE_ID: u32 = 6;

    fn settings_change(changes: &[&str], proposal_set_aside: Option<u32>) -> SettingsChange {
        SettingsChange {
            step: 7,
            changes: changes.iter().map(|c| c.to_string()).collect(),
            proposal_set_aside,
        }
    }

    #[test]
    fn a_settings_summary_lists_the_changes_and_says_they_can_be_undone() {
        assert_eq!(
            settings_summary(&settings_change(&["Length 4 → 8 bars", "Tempo 120 → 90 bpm"], None), None),
            "Done: Length 4 → 8 bars; Tempo 120 → 90 bpm. It took effect at once; the user sees it in the chat and can undo it."
        );
        assert_eq!(
            settings_summary(&settings_change(&["No key"], None), Some(KeyChange::Clear)),
            "Done: No key. It took effect at once; the user sees it in the chat and can undo it."
        );
    }

    #[test]
    fn a_key_just_set_is_spelt_out_so_the_notes_written_next_are_written_from_it_not_from_memory() {
        let a_minor = Key::named(9, "minor").unwrap();
        assert_eq!(
            settings_summary(&settings_change(&["Key A minor"], None), Some(KeyChange::Set(a_minor))),
            "Done: Key A minor. It took effect at once; the user sees it in the chat and can undo it. \
             The project is in A minor (C D E F G A B)."
        );
    }

    #[test]
    fn a_settings_summary_tells_the_model_which_proposal_past_the_new_end_was_set_aside_and_when_it_can_come_back() {
        assert_eq!(
            settings_summary(&settings_change(&["Length 8 → 4 bars"], Some(SET_ASIDE_ID)), None),
            "Done: Length 8 → 4 bars. It took effect at once; the user sees it in the chat and can undo it. \
             The proposal that was open (number 6) was set aside, because it reached beyond the project's new end; \
             the user can bring it back once the project is long enough again."
        );
    }

    #[test]
    fn a_settings_answer_carries_the_changes_and_the_step() {
        let answer = SettingsResult::of("summary".to_string(), settings_change(&["Tempo 120 → 90 bpm"], None), &demo_session());
        assert_eq!((answer.summary.as_str(), answer.changes, answer.step), ("summary", vec!["Tempo 120 → 90 bpm".to_string()], 7));
    }

    fn clip_change(json: &str) -> ClipChangeAsked {
        serde_json::from_str(json).expect("the model's words for a change to a clip")
    }

    #[test]
    fn a_split_from_the_model_becomes_the_cores_and_its_summary_says_which_proposal_it_set_aside() {
        let split = clip_change(r#"{"type":"split","track":"Bass","bar":9}"#);
        assert_eq!(split.as_change(), ClipChange::Split { track: "Bass", bar: 9 });
        let card = "Split \"Bass\" (bars 1 to 16) into bars 1 to 8 and 9 to 16";
        assert_eq!(clip_change_summary(&settings_change(&[card], None)), done_words(&[card.to_string()]));
        assert_eq!(
            clip_change_summary(&settings_change(&[card], Some(SET_ASIDE_ID))),
            done_words(&[card.to_string()]) + &open_proposal_set_aside_in_words(Some(SET_ASIDE_ID))
        );
    }

    #[test]
    fn a_rename_from_the_model_becomes_the_cores() {
        let rename = clip_change(r#"{"type":"rename","track":"Bass","bar":5,"name":"Fill"}"#);
        assert_eq!(rename.as_change(), ClipChange::Rename { track: "Bass", bar: 5, name: "Fill" });
    }

    #[test]
    fn a_loop_and_an_unloop_from_the_model_become_the_cores() {
        let looped = clip_change(r#"{"type":"loop","track":"Drums","bar":1,"endBar":8}"#);
        assert_eq!(looped.as_change(), ClipChange::Loop { track: "Drums", bar: 1, end_bar: 8 });
        let unlooped = clip_change(r#"{"type":"unloop","track":"Drums","bar":5}"#);
        assert_eq!(unlooped.as_change(), ClipChange::Unloop { track: "Drums", bar: 5 });
    }

    #[test]
    fn a_delete_from_the_model_becomes_the_cores() {
        let delete = clip_change(r#"{"type":"delete","track":"Drums","bar":9}"#);
        assert_eq!(delete.as_change(), ClipChange::Delete { track: "Drums", bar: 9 });
    }

    #[test]
    fn a_move_from_the_model_becomes_the_cores() {
        let moved = clip_change(r#"{"type":"move","track":"Bass","bar":2,"toBar":9,"toTrack":null}"#);
        assert_eq!(moved.as_change(), ClipChange::Move { track: "Bass", bar: 2, to_bar: 9, to_track: None });
        let to_lead = clip_change(r#"{"type":"move","track":"Bass","bar":2,"toBar":2,"toTrack":"Lead"}"#);
        assert_eq!(to_lead.as_change(), ClipChange::Move { track: "Bass", bar: 2, to_bar: 2, to_track: Some("Lead") });
    }

    #[test]
    fn a_duplicate_from_the_model_becomes_the_cores_straight_after_to_a_bar_or_to_another_track() {
        let after = clip_change(r#"{"type":"duplicate","track":"Bass","bar":2,"toBar":null,"toTrack":null}"#);
        assert_eq!(after.as_change(), ClipChange::Duplicate { track: "Bass", bar: 2, to_bar: None, to_track: None });
        let to_bar = clip_change(r#"{"type":"duplicate","track":"Bass","bar":2,"toBar":9,"toTrack":null}"#);
        assert_eq!(to_bar.as_change(), ClipChange::Duplicate { track: "Bass", bar: 2, to_bar: Some(9), to_track: None });
        let to_lead = clip_change(r#"{"type":"duplicate","track":"Bass","bar":2,"toBar":null,"toTrack":"Lead"}"#);
        assert_eq!(to_lead.as_change(), ClipChange::Duplicate { track: "Bass", bar: 2, to_bar: None, to_track: Some("Lead") });
    }

    #[test]
    fn a_resize_from_the_model_becomes_the_cores_keeping_an_edge_given_as_null() {
        let resized = clip_change(r#"{"type":"resize","track":"Bass","bar":2,"startBar":null,"endBar":8}"#);
        assert_eq!(resized.as_change(), ClipChange::Resize { track: "Bass", bar: 2, start_bar: None, end_bar: Some(8) });
        let both = clip_change(r#"{"type":"resize","track":"Bass","bar":2,"startBar":1,"endBar":null}"#);
        assert_eq!(both.as_change(), ClipChange::Resize { track: "Bass", bar: 2, start_bar: Some(1), end_bar: None });
    }

    #[test]
    fn a_create_from_the_model_becomes_the_cores() {
        let created = clip_change(r#"{"type":"create","track":"Keys","startBar":17,"endBar":24,"name":"Bridge"}"#);
        assert_eq!(created.as_change(), ClipChange::Create { track: "Keys", start_bar: 17, end_bar: 24, name: "Bridge" });
    }

    fn track_change(json: &str) -> TrackChangeAsked {
        serde_json::from_str(json).expect("the model's words for a change to the tracks")
    }

    #[test]
    fn a_change_to_the_tracks_from_the_model_becomes_the_cores() {
        let add = track_change(r#"{"type":"add","name":null,"sound":"bass"}"#);
        assert_eq!(add.as_change(&PluginsFound::default()), TrackChange::Add { name: None, sound: "bass" });
        assert_eq!(said_of_the_track_added(&add), Some(NEW_TRACK_HAS_NO_NOTES));
        let duplicate = track_change(r#"{"type":"duplicate","track":"Bass","name":"Bass 2"}"#);
        assert_eq!(duplicate.as_change(&PluginsFound::default()), TrackChange::Duplicate { track: "Bass", name: Some("Bass 2") });
        let rename = track_change(r#"{"type":"rename","track":"Synth","name":"Lead"}"#);
        assert_eq!(rename.as_change(&PluginsFound::default()), TrackChange::Rename { track: "Synth", name: "Lead" });
        let delete = track_change(r#"{"type":"delete","track":"Synth"}"#);
        assert_eq!(delete.as_change(&PluginsFound::default()), TrackChange::Delete { track: "Synth" });
        let set_sound = track_change(r#"{"type":"setSound","track":"Synth","sound":"drums"}"#);
        assert_eq!(set_sound.as_change(&PluginsFound::default()), TrackChange::SetSound { track: "Synth", sound: "drums" });
        let set_glide = track_change(r#"{"type":"setGlide","track":"Bass","ms":200}"#);
        assert_eq!(set_glide.as_change(&PluginsFound::default()), TrackChange::SetGlide { track: "Bass", ms: 200 });
        let set_pan = track_change(r#"{"type":"setPan","track":"Hats","pan":-30}"#);
        assert_eq!(set_pan.as_change(&PluginsFound::default()), TrackChange::SetPan { track: "Hats", pan: -30 });
        assert!([duplicate, rename, delete, set_sound, set_glide, set_pan].iter().all(|change| said_of_the_track_added(change).is_none()));
    }

    #[test]
    fn only_a_duplicate_from_the_model_settles_the_plugin_windows_first() {
        assert!(settles_the_windows_first(&track_change(r#"{"type":"duplicate","track":"Bass","name":null}"#)));
        assert!(!settles_the_windows_first(&track_change(r#"{"type":"rename","track":"Synth","name":"Lead"}"#)));
        assert!(!settles_the_windows_first(&track_change(r#"{"type":"setPan","track":"Hats","pan":-30}"#)));
    }

    #[test]
    fn a_curve_from_the_model_becomes_the_cores_and_its_summary_says_it_can_be_undone() {
        let mut session = demo_session();
        let fade_in = track_change(r#"{"type":"setCurve","track":"Synth","setting":"volume","to":"","place":0,"points":[{"at":"1.1.000","value":0,"bend":0},{"at":"5","value":80,"bend":0}]}"#);
        let points = [PointAsked { at: "1.1.000".to_string(), value: 0.into(), bend: 0 }, PointAsked { at: "5".to_string(), value: 80.into(), bend: 0 }];
        assert_eq!(fade_in.as_change(&PluginsFound::default()), TrackChange::SetCurve { track: "Synth", setting: CurveSetting::Volume, to: "", place: 0, points: &points });

        let (summary, _) = track_changed(&mut session, &fade_in, &PluginsFound::default()).unwrap();

        assert_eq!(
            summary,
            "Done: Volume curve on \"Synth\": 0% at 1.1.000 → 80% at 5.1.000. It took effect at once; the user sees it in the chat and can undo it."
        );
    }

    #[test]
    fn a_track_change_summary_says_a_new_track_has_no_notes_yet() {
        assert_eq!(
            track_change_summary(&settings_change(&["Added the track \"Bass\""], None), Some(NEW_TRACK_HAS_NO_NOTES)),
            "Done: Added the track \"Bass\". It took effect at once; the user sees it in the chat and can undo it. \
             It has no notes yet: propose some with write_notes, naming the track as it is named here."
        );
        assert_eq!(
            track_change_summary(&settings_change(&["Renamed"], None), None),
            "Done: Renamed. It took effect at once; the user sees it in the chat and can undo it."
        );
    }

    #[test]
    fn an_audio_track_added_by_the_model_is_said_to_stay_empty_and_takes_no_write() {
        let mut session = demo_session();
        let add = track_change(r#"{"type":"add","name":null,"sound":"audio"}"#);

        let (summary, _) = track_changed(&mut session, &add, &PluginsFound::default()).unwrap();
        let written = notes_written(&mut session, &notes_write("Track 2", 1, "1.1.000 C4 1/4 v100", None, None));

        assert_eq!(
            summary,
            "Done: Added the track \"Track 2\" (an audio track). It took effect at once; the user sees it in the chat and can \
             undo it. It is an audio track: it holds no notes and stays empty until audio is imported, so write no notes on it."
        );
        assert_eq!(
            written,
            Err("nothing was written: \"Track 2\" is an audio track: it holds no notes, so it stays empty until audio is \
                 imported; write the notes on another track, or add one"
                .to_string())
        );
        assert!(session.proposal().is_none());
    }

    #[test]
    fn a_track_change_summary_says_which_proposal_the_change_set_aside() {
        assert_eq!(
            track_change_summary(&settings_change(&["Added the track \"Bass\""], Some(SET_ASIDE_ID)), Some(NEW_TRACK_HAS_NO_NOTES)),
            "Done: Added the track \"Bass\". It took effect at once; the user sees it in the chat and can undo it. \
             It has no notes yet: propose some with write_notes, naming the track as it is named here. \
             The proposal that was open (number 6) was set aside; the user can bring it back."
        );
    }

    fn track_changed_over_an_open_proposal(change: &str) -> (u32, String) {
        let mut session = demo_session();
        session.change_track(TrackChange::Add { name: Some("Bass"), sound: "bass" }).unwrap();
        let open = rewrite_bar_1(&mut session);
        (open, track_changed(&mut session, &track_change(change), &PluginsFound::default()).unwrap().0)
    }

    #[test]
    fn claudes_track_added_or_deleted_over_an_open_proposal_says_it_set_that_one_aside_and_a_rename_says_nothing() {
        for change in [r#"{"type":"add","name":null,"sound":"organ"}"#, r#"{"type":"delete","track":"Bass"}"#] {
            let (open, told) = track_changed_over_an_open_proposal(change);
            assert!(says_it_set_aside(&told, open), "{told}");
        }
        let (_, renamed) = track_changed_over_an_open_proposal(r#"{"type":"rename","track":"Bass","name":"Low end"}"#);
        assert!(!renamed.contains("set aside"), "{renamed}");
    }

    fn clip_changed_over_an_open_proposal(change: &str) -> (u32, Result<String, String>) {
        let mut session = demo_session();
        let open = rewrite_bar_1(&mut session);
        (open, clip_changed(&mut session, clip_change(change).as_change()).map(|(summary, _)| summary))
    }

    #[test]
    fn claudes_clip_split_or_deleted_over_an_open_proposal_says_it_set_that_one_aside_and_a_rename_says_nothing() {
        for change in [r#"{"type":"split","track":"Synth","bar":2}"#, r#"{"type":"delete","track":"Synth","bar":1}"#] {
            let (open, told) = clip_changed_over_an_open_proposal(change);
            let told = told.unwrap();
            assert!(says_it_set_aside(&told, open), "{told}");
        }
        let (_, renamed) = clip_changed_over_an_open_proposal(r#"{"type":"rename","track":"Synth","bar":1,"name":"Fill"}"#);
        assert_eq!(
            renamed,
            Ok("Done: Renamed the clip at bars 1 to 2 of \"Synth\" to \"Fill\". \
                It took effect at once; the user sees it in the chat and can undo it."
                .to_string())
        );
    }

    #[test]
    fn claudes_import_onto_an_instrument_track_is_refused_before_the_file_panel_and_a_new_track_is_not() {
        let (state, _processor) = crate::testing::app_state_on_an_engine(demo_session(), 48_000);

        assert_eq!(import_may_land(&state, None, 1), Ok(()));
        assert_eq!(
            import_may_land(&state, Some("Synth"), 1),
            Err("nothing was changed: \"Synth\" is an instrument track, which holds notes alone; put audio on an audio track, or on a new one with track \"\"".to_string())
        );
    }

    #[test]
    fn claudes_clip_change_on_a_track_the_project_does_not_have_is_refused_in_the_cores_words() {
        let (_, refused) = clip_changed_over_an_open_proposal(r#"{"type":"rename","track":"Nope","bar":1,"name":"Fill"}"#);
        assert_eq!(refused, Err("nothing was changed: there is no track named \"Nope\". The tracks are: \"Synth\".".to_string()));
    }

    fn notes_chosen(json: &str) -> Result<NotesChosen, String> {
        let NotesTransformDto {
            notes,
            track,
            start_bar,
            end_bar,
            pitches,
            ..
        } = serde_json::from_str(json).expect("the model's words for a transform of notes");
        NotesChosen::asked(notes, track, (start_bar, end_bar), pitches)
    }

    const QUANTISE: &str = r#""transforms":[{"type":"quantise","stepTicks":240}],"into":null,"summary":"The synth tightened to sixteenths.""#;

    #[test]
    fn a_transform_acts_on_the_notes_given_or_on_a_tracks_bars() {
        let given = notes_chosen(&format!(r#"{{"notes":[{{"clipId":1,"noteId":2}}],"track":null,"startBar":null,"endBar":null,{QUANTISE}}}"#)).unwrap();
        assert_eq!(given.target(), TransformTarget::Notes(&[note(1, 2)]));
        let bars = notes_chosen(&format!(r#"{{"notes":null,"track":"Bass","startBar":2,"endBar":3,{QUANTISE}}}"#)).unwrap();
        assert_eq!(bars.target(), TransformTarget::Bars { track: "Bass", start_bar: 2, end_bar: 3, pitches: "" });
    }

    #[test]
    fn a_transform_over_bars_carries_the_pitches_named_to_the_core() {
        let hats = notes_chosen(&format!(r#"{{"notes":null,"track":"Drums","startBar":1,"endBar":2,"pitches":"closed-hat, open-hat",{QUANTISE}}}"#)).unwrap();
        assert_eq!(hats.target(), TransformTarget::Bars { track: "Drums", start_bar: 1, end_bar: 2, pitches: "closed-hat, open-hat" });
    }

    #[test]
    fn a_transform_given_both_notes_and_bars_or_half_of_the_bars_is_refused() {
        let refusal = Err("nothing was proposed: give the notes, or a track with a first and a last bar (and the pitches to keep to), not both".to_string());
        for json in [
            format!(r#"{{"notes":[{{"clipId":1,"noteId":2}}],"track":null,"startBar":null,"endBar":null,"pitches":"G2",{QUANTISE}}}"#),
            format!(r#"{{"notes":[],"track":"Bass","startBar":2,"endBar":3,{QUANTISE}}}"#),
            format!(r#"{{"notes":null,"track":"Bass","startBar":2,"endBar":null,{QUANTISE}}}"#),
            format!(r#"{{"notes":null,"track":null,"startBar":null,"endBar":null,{QUANTISE}}}"#),
        ] {
            assert_eq!(notes_chosen(&json).map(|_| ()), refusal.clone(), "{json}");
        }
    }

    #[test]
    fn a_transform_summary_says_what_each_operation_did_in_order_and_what_the_card_shows() {
        let down: Transform = serde_json::from_str::<TransformAsked>(r#"{"type":"transpose","semitones":-3}"#).unwrap().into();
        let softer = Transform::ScaleVelocity { percent: 80 };
        let mut session = demo_session();
        let bar_1 = NotesChosen::Bars { track: "Synth".to_string(), start_bar: 1, end_bar: 1, pitches: String::new() };

        let said = notes_transformed(&mut session, NotesTransform { target: bar_1.target(), transforms: &[down, softer], summary: "", into: None }).unwrap();

        assert_eq!(
            said,
            "Proposed the notes transposed down by 3 semitone(s), then played 80% as hard; every other note is untouched. The card shows: \
             \"Synth\": 9 note(s) (9 transposed, 9 softer). The user sees the proposal in their editor, can hear it, and decides whether to accept it. \
             The music has not changed."
        );
    }

    #[test]
    fn a_transform_into_the_open_proposal_joins_it_and_sets_nothing_aside() {
        let mut session = demo_session();
        transpose_bar_1(&mut session).unwrap();
        let open = session.proposal().unwrap().id;
        let bar_2 = NotesChosen::Bars { track: "Synth".to_string(), start_bar: 2, end_bar: 2, pitches: String::new() };

        let said = notes_transformed(&mut session, NotesTransform { target: bar_2.target(), transforms: &[Transform::ScaleVelocity { percent: 50 }], summary: "", into: Some(open) }).unwrap();

        assert_eq!(session.proposal().unwrap().id, open);
        assert!(!said.contains("was set aside"), "{said}");
        assert!(session.set_aside_now().is_empty());
    }

    #[test]
    fn words_put_on_notes_come_from_the_notes_given_or_a_tracks_bars_and_say_what_was_left_over() {
        let given: WordsPutDto = serde_json::from_str(r#"{"notes":[{"clipId":1,"noteId":2}],"track":null,"startBar":null,"endBar":null,"words":"la","summary":""}"#).unwrap();
        let chosen = NotesChosen::asked(given.notes, given.track, (given.start_bar, given.end_bar), None).unwrap();
        assert_eq!(chosen.target(), TransformTarget::Notes(&[note(1, 2)]));

        let mut session = demo_session();
        let bars = NotesChosen::Bars { track: "Synth".to_string(), start_bar: 1, end_bar: 1, pitches: String::new() };
        let said = words_put(&mut session, &bars, "la", "").unwrap();
        assert!(said.starts_with("Proposed: the words on 4 note(s), a syllable on each"), "{said}");
        assert!(said.contains("notes past the last word keep the lyrics they had"), "{said}");
        assert_eq!(left_over_in_words(WordsLeft { syllables: 1, notes: 0 }), " 1 syllable of the words was left over, past the last note.");
    }

    fn a_bass_of_a_g2_and_an_a2_in_bar_1() -> Session {
        let mut project = saw_core::Project::new(120.0, saw_core::TimeSignature::new(4, 4));
        let track = project.add_track("Bass");
        let notes = vec![saw_core::Note::new(43, 0, saw_core::PPQ, 100), saw_core::Note::new(45, saw_core::PPQ, saw_core::PPQ, 100)];
        let clip = project.add_clip(saw_core::Clip::midi(4 * saw_core::PPQ, notes));
        project.place_clip(track, clip, 0);
        Session::new(project)
    }

    #[test]
    fn a_transform_names_each_pitch_named_that_starts_nowhere_in_those_bars() {
        let mut session = a_bass_of_a_g2_and_an_a2_in_bar_1();
        let some = NotesChosen::Bars { track: "Bass".to_string(), start_bar: 1, end_bar: 1, pitches: "G2, C3, D3".to_string() };

        let said = notes_transformed(&mut session, harder(&some, "The G harder.")).unwrap();

        assert!(
            said.starts_with("Proposed the notes made 10 harder; every other note is untouched. No C3 or D3 starts in those bars, so none was changed."),
            "{said}"
        );
    }

    #[test]
    fn a_transform_whose_pitches_all_start_there_names_none_as_missing() {
        let mut session = a_bass_of_a_g2_and_an_a2_in_bar_1();
        let both = NotesChosen::Bars { track: "Bass".to_string(), start_bar: 1, end_bar: 1, pitches: "G2, A2".to_string() };

        let said = notes_transformed(&mut session, harder(&both, "Harder.")).unwrap();

        assert!(!said.contains("starts in those bars"), "{said}");
    }

    #[test]
    fn a_transform_naming_no_pitch_there_is_refused_in_the_cores_words() {
        let mut session = a_bass_of_a_g2_and_an_a2_in_bar_1();
        let none = NotesChosen::Bars { track: "Bass".to_string(), start_bar: 1, end_bar: 1, pitches: "C3".to_string() };

        let refused = notes_transformed(&mut session, harder(&none, "Harder.")).unwrap_err();

        assert!(refused.starts_with("nothing was proposed: no C3 starts in bar 1 of \"Bass\", so there is nothing to transform there; what starts there: G2, A2."), "{refused}");
    }

    #[test]
    fn a_transform_of_more_operations_than_the_cap_is_refused_in_the_cores_words_and_proposes_nothing() {
        let mut session = demo_session();
        let bar_1 = NotesChosen::Bars { track: "Synth".to_string(), start_bar: 1, end_bar: 1, pitches: String::new() };
        let too_many = softer_by_one(MAX_TRANSFORM_OPERATIONS + 1);

        let refused = notes_transformed(&mut session, NotesTransform { target: bar_1.target(), transforms: &too_many, summary: "", into: None }).unwrap_err();

        assert_eq!(refused, TransformError::TooManyOperations { asked: MAX_TRANSFORM_OPERATIONS + 1 }.to_string());
        assert!(session.proposal().is_none());
    }

    #[test]
    fn a_transform_of_more_operations_than_the_cap_is_refused_for_the_cap_before_its_track_is_read() {
        let mut session = demo_session();
        let none = NotesChosen::Bars { track: "Nowhere".to_string(), start_bar: 1, end_bar: 1, pitches: "C3".to_string() };
        let too_many = softer_by_one(MAX_TRANSFORM_OPERATIONS + 1);

        let refused = notes_transformed(&mut session, NotesTransform { target: none.target(), transforms: &too_many, summary: "", into: None }).unwrap_err();

        assert_eq!(refused, TransformError::TooManyOperations { asked: MAX_TRANSFORM_OPERATIONS + 1 }.to_string());
    }

    fn softer_by_one(times: usize) -> Vec<Transform> {
        vec![Transform::ChangeVelocity { amount: -1 }; times]
    }

    fn harder<'a>(chosen: &'a NotesChosen, summary: &'a str) -> NotesTransform<'a> {
        NotesTransform { target: chosen.target(), transforms: &[Transform::ChangeVelocity { amount: 10 }], summary, into: None }
    }

    fn transpose_bar_1(session: &mut Session) -> Result<String, String> {
        let bar_1 = NotesChosen::Bars { track: "Synth".to_string(), start_bar: 1, end_bar: 1, pitches: String::new() };
        notes_transformed(session, NotesTransform { target: bar_1.target(), transforms: &[Transform::Transpose { semitones: 2 }], summary: "", into: None })
    }

    #[test]
    fn a_transforms_summary_reaches_the_tracks_it_changes() {
        let mut session = demo_session();
        let bar_1 = NotesChosen::Bars { track: "Synth".to_string(), start_bar: 1, end_bar: 1, pitches: String::new() };

        let up = NotesTransform { target: bar_1.target(), transforms: &[Transform::Transpose { semitones: 2 }], summary: "The synth up a tone.", into: None };
        notes_transformed(&mut session, up).unwrap();

        let rows = session.proposal().unwrap().rows(&session.project().locks());
        assert_eq!(rows.iter().map(|row| row.part.map(|part| part.summary.as_str())).collect::<Vec<_>>(), [Some("The synth up a tone.")]);
    }

    #[test]
    fn a_transform_over_an_open_proposal_says_it_set_that_one_aside_and_one_with_none_open_says_nothing() {
        let mut session = demo_session();
        let alone = transpose_bar_1(&mut session).unwrap();
        let open = session.proposal().unwrap().id;

        let over = transpose_bar_1(&mut session).unwrap();

        assert!(!alone.contains("was set aside"), "{alone}");
        assert_eq!(over, alone + &open_proposal_set_aside_in_words(Some(open)));
    }

    #[test]
    fn each_transform_is_said_in_a_few_words() {
        let done = |json: &str| what_the_transform_did(serde_json::from_str::<TransformAsked>(json).unwrap().into());
        assert_eq!(done(r#"{"type":"transpose","semitones":7}"#), "transposed up by 7 semitone(s)");
        assert_eq!(done(r#"{"type":"quantise","stepTicks":240}"#), "moved to the nearest step");
        assert_eq!(done(r#"{"type":"swing","stepTicks":480,"percent":60}"#), "swung at 60% on 1/8 steps");
        assert_eq!(done(r#"{"type":"snapEnds","stepTicks":240}"#), "ended on the nearest step");
        assert_eq!(done(r#"{"type":"setVelocity","velocity":90}"#), "set to velocity 90");
        assert_eq!(done(r#"{"type":"scaleVelocity","percent":80}"#), "played 80% as hard");
        assert_eq!(done(r#"{"type":"changeVelocity","amount":10}"#), "made 10 harder");
        assert_eq!(done(r#"{"type":"changeVelocity","amount":-20}"#), "made 20 softer");
        assert_eq!(done(r#"{"type":"move","ticks":-480}"#), "moved 480 tick(s) earlier (960 ticks to a quarter note)");
        assert_eq!(done(r#"{"type":"move","ticks":0}"#), "moved 0 tick(s) later (960 ticks to a quarter note)");
        assert_eq!(done(r#"{"type":"setLength","ticks":960}"#), "made 960 tick(s) long");
        assert_eq!(done(r#"{"type":"scaleLength","percent":50}"#), "made 50% as long");
        assert_eq!(done(r#"{"type":"changeLength","ticks":-240}"#), "made 240 tick(s) shorter (960 ticks to a quarter note)");
        assert_eq!(done(r#"{"type":"changeLength","ticks":240}"#), "made 240 tick(s) longer (960 ticks to a quarter note)");
        assert_eq!(done(r#"{"type":"shiftPad","pads":1}"#), "moved up 1 pad(s)");
        assert_eq!(done(r#"{"type":"shiftPad","pads":-2}"#), "moved down 2 pad(s)");
    }

    #[test]
    fn a_mix_change_from_the_model_becomes_the_cores() {
        let mix: MixAsked = serde_json::from_str(r#"{"track":"Bass","muted":null,"soloed":true,"volumePercent":null}"#).unwrap();
        assert_eq!(
            mix.as_change(),
            MixChange {
                track: "Bass",
                muted: None,
                soloed: Some(true),
                volume_percent: None,
            }
        );
    }

    fn first_track_muted(undoable: bool) -> serde_json::Value {
        let mut session = demo_session();
        session.set_mix_changes_undoable(undoable);
        let track = session.project().tracks()[0].name.clone();
        let done = session.mix_track_stepped(MixChange { track: &track, muted: Some(true), soloed: None, volume_percent: None }).unwrap();
        serde_json::to_value(MixResult::of(done, &session)).unwrap()
    }

    #[test]
    fn a_mix_change_that_is_an_undo_step_comes_back_with_its_step_and_card_lines() {
        let result = first_track_muted(true);

        assert!(result["step"].is_u64(), "{result}");
        assert_eq!(result["changes"], serde_json::json!(["Muted \"Synth\""]));
        assert!(result["summary"].as_str().unwrap().contains("is one undo step"), "{result}");
    }

    #[test]
    fn a_mix_change_that_is_not_an_undo_step_comes_back_with_no_step() {
        let result = first_track_muted(false);

        assert!(result["step"].is_null(), "{result}");
        assert!(result["summary"].as_str().unwrap().contains("is not an undo step"), "{result}");
    }

    #[test]
    fn a_mix_summary_says_the_change_is_saved_and_whether_it_is_an_undo_step() {
        let done = ["Muted \"Bass\"".to_string(), "Volume 60%".to_string()];
        assert_eq!(
            mix_summary(&done, false),
            "Done: Muted \"Bass\"; Volume 60%. It took effect at once and the user sees it in the track list. It is \
             saved with the project but is not an undo step: to take it back, set it back."
        );
        assert_eq!(
            mix_summary(&done, true),
            "Done: Muted \"Bass\"; Volume 60%. It took effect at once and the user sees it in the track list. It is \
             saved with the project and is one undo step: the user can undo it with Command-Z, or with the Undo on its card \
             in the chat while it is the latest change."
        );
    }

    #[test]
    fn a_copy_of_bars_from_the_model_becomes_the_cores() {
        let copy: BarsCopyDto = serde_json::from_str(
            r#"{"track":"Bass","toTrack":"Synth","fromStartBar":1,"fromEndBar":2,"toStartBar":3,"toBeat":3,"times":2,"variation":"A","into":null,"summary":"","onTop":true}"#,
        )
        .unwrap();
        assert_eq!(
            copy.as_copy(),
            BarsCopy {
                track: Some("Bass"),
                to_track: Some("Synth"),
                from_start_bar: 1,
                from_end_bar: 2,
                to_start_bar: 3,
                to_beat: 3,
                times: 2,
                variation: Some("A"),
                into: None,
                summary: "",
                on_top: true,
            }
        );
    }

    fn copied(filled: &[(&str, usize)], cleared: &[&str], replaced: usize) -> BarsCopied {
        BarsCopied {
            id: 1,
            to: "bars 5–8".to_string(),
            filled: filled.iter().map(|(track, notes)| (track.to_string(), *notes)).collect(),
            cleared: cleared.iter().map(|track| track.to_string()).collect(),
            replaced,
            on_top: false,
            copied_from: None,
        }
    }

    #[test]
    fn a_copy_on_top_says_how_many_notes_were_added_on_each_track_and_that_nothing_gave_way() {
        let on_top = BarsCopied { on_top: true, ..copied(&[("Bass", 8), ("Drums", 4)], &[], 0) };

        assert_eq!(
            copy_summary(&on_top),
            "Proposed: added on top of what is in bars 5–8 on \"Bass\" (8 note(s)), \"Drums\" (4 note(s)). Nothing that starts \
             there gives way, and a track with nothing to copy is left as it is. It is in the proposal with your other \
             calls; the user hears the whole and decides whether to accept it. The music has not changed. To vary a copy, \
             write_notes the bars that should differ: it rewrites those bars and keeps the rest."
        );
    }

    #[test]
    fn a_copy_to_another_track_names_the_track_copied_from_and_the_track_copied_to() {
        let across = BarsCopied { copied_from: Some("Bass".to_string()), ..copied(&[("Synth", 4)], &[], 0) };
        let on_top = BarsCopied { on_top: true, ..across.clone() };

        assert!(copy_summary(&across).starts_with("Proposed: copied from \"Bass\" to bars 5–8 on \"Synth\" (4 note(s))."));
        assert!(copy_summary(&on_top).starts_with("Proposed: added from \"Bass\" on top of what is in bars 5–8 on \"Synth\" (4 note(s))."));
    }

    #[test]
    fn a_copy_of_silence_to_another_track_says_the_track_copied_from_had_nothing_and_the_other_is_cleared() {
        let cleared = BarsCopied { copied_from: Some("Bass".to_string()), ..copied(&[], &["Synth"], 3) };

        assert!(copy_summary(&cleared).starts_with(
            "Proposed: copied from \"Bass\" to bars 5–8; nothing to copy from \"Bass\", so what starts there on \"Synth\" is cleared. 3"
        ));
    }

    const COPY_SUMMARY_END: &str = " note(s) that start there give way. Tracks with no notes in either place are left out. \
         It is in the proposal with your other calls; the user hears the whole and decides whether to accept it. The \
         music has not changed. To vary a copy, write_notes the bars that should differ: it rewrites those bars and \
         keeps the rest.";

    #[test]
    fn a_copy_summary_names_each_track_so_a_copy_of_silence_is_not_taken_for_a_copy_of_notes() {
        assert_eq!(
            copy_summary(&copied(&[("Bass", 8), ("Synth", 3)], &["Drums"], 2)),
            format!(
                "Proposed: copied to bars 5–8 on \"Bass\" (8 note(s)), \"Synth\" (3 note(s)); nothing to copy on \
                 \"Drums\", so what starts there is cleared. 2{COPY_SUMMARY_END}"
            )
        );
        assert_eq!(
            copy_summary(&copied(&[], &["Drums", "Bass"], 0)),
            format!("Proposed: copied to bars 5–8; nothing to copy on \"Drums\", \"Bass\", so what starts there is cleared. 0{COPY_SUMMARY_END}")
        );
        assert_eq!(
            copy_summary(&copied(&[("Bass", 8)], &[], 1)),
            format!("Proposed: copied to bars 5–8 on \"Bass\" (8 note(s)). 1{COPY_SUMMARY_END}")
        );
    }

    fn notes_write(track: &str, bar: u32, notes: &str, variation: Option<&str>, into: Option<u32>) -> NotesWriteDto {
        NotesWriteDto {
            track: track.to_string(),
            start_bar: bar,
            end_bar: bar,
            notes: notes.to_string(),
            variation: variation.map(str::to_string),
            into,
            summary: String::new(),
        }
    }

    #[test]
    fn the_models_words_for_a_write_are_the_ones_read_here() {
        let write: NotesWriteDto = serde_json::from_str(
            r#"{"track":"Synth","startBar":1,"endBar":2,"notes":"1.1.000 C4 1/4 v100","variation":" A ","into":3,"summary":"A climbing line."}"#,
        )
        .unwrap();
        assert_eq!(
            write.as_write(),
            NotesWrite {
                track: "Synth",
                start_bar: 1,
                end_bar: 2,
                notes: "1.1.000 C4 1/4 v100",
                variation: Some(" A "),
                into: Some(3),
                summary: "A climbing line.",
            }
        );
        assert_eq!(write.variation_label(), "A");
        assert_eq!(notes_write("Synth", 1, "", None, None).variation_label(), "");
    }

    #[test]
    fn a_write_summary_counts_the_notes_written_and_those_they_replace() {
        let mut session = demo_session();
        assert_eq!(
            notes_written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)),
            Ok("Proposed on the track \"Synth\": 2 note(s) in place of the 9 that start there now. The user sees the \
                proposal in their editor, can hear it, and decides whether to accept it. The music has not changed. The \
                card shows: \"Synth\": 11 note(s) (2 new, 9 removed)."
                .to_string())
        );
    }

    #[test]
    fn a_write_summary_names_the_variation_written_by_its_trimmed_label() {
        let mut session = demo_session();
        let first = notes_written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, Some("Busy"), None)).unwrap();
        let id = session.proposal().unwrap().id;
        let second = notes_written(&mut session, &notes_write("Synth", 1, "1.1.000 A3 1/1 v80", Some(" Sparse "), Some(id))).unwrap();
        assert_eq!(
            first,
            "Proposed on the track \"Synth\": 2 note(s) in place of the 9 that start there now. It is variation \"Busy\" of \
             1 in the proposal so far; the user switches between the variations, hears each, and decides whether to \
             accept one. The music has not changed. The card shows: \"Synth\": 11 note(s) (2 new, 9 removed)."
        );
        assert_eq!(
            second,
            "Proposed on the track \"Synth\": 1 note(s) in place of the 9 that start there now. It is variation \"Sparse\" \
             of 2 in the proposal so far; the user switches between the variations, hears each, and decides whether to \
             accept one. The music has not changed. The card shows: \"Synth\": 11 note(s) (2 new, 9 removed)."
        );
    }

    #[test]
    fn a_write_joining_another_tracks_proposal_names_every_track_the_variation_changes() {
        let mut session = demo_session();
        session.change_track(TrackChange::Add { name: Some("Bass"), sound: "bass" }).unwrap();
        notes_written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)).unwrap();
        let id = session.proposal().unwrap().id;
        assert_eq!(
            notes_written(&mut session, &notes_write("Bass", 1, "1.1.000 A1 1/1 v100", None, Some(id))),
            Ok("Proposed on the track \"Bass\": 1 note(s) in place of the 0 that start there now. It is one with what is \
                already proposed for other tracks: together they change \"Synth\", \"Bass\". The user sees the proposal \
                in their editor, can hear it, and decides whether to accept it. The music has not changed. The card \
                shows: \"Synth\": 11 note(s) (2 new, 9 removed); \"Bass\": 1 note(s) (1 new)."
                .to_string())
        );
    }

    fn says_it_set_aside(told: &str, open: u32) -> bool {
        told.ends_with(&open_proposal_set_aside_in_words(Some(open)))
    }

    #[test]
    fn a_write_that_starts_a_new_proposal_over_an_open_one_says_it_set_that_one_aside_and_one_that_joins_says_nothing() {
        let mut session = demo_session();
        let first = notes_written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)).unwrap();
        let open = session.proposal().unwrap().id;

        let joined = notes_written(&mut session, &notes_write("Synth", 2, "2.1.000 G4 1/4 v100", None, Some(open))).unwrap();
        let started = notes_written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)).unwrap();

        assert!(!first.contains("set aside"), "{first}");
        assert!(!joined.contains("set aside"), "{joined}");
        assert_eq!(started, first + &open_proposal_set_aside_in_words(Some(open)));
    }

    fn copy_bar_1_to_bar_2(into: Option<u32>) -> BarsCopyDto {
        BarsCopyDto {
            track: Some("Synth".to_string()),
            to_track: None,
            from_start_bar: 1,
            from_end_bar: 1,
            to_start_bar: 2,
            to_beat: 0,
            times: 1,
            variation: None,
            into,
            summary: String::new(),
            on_top: false,
        }
    }

    #[test]
    fn a_copy_that_starts_a_new_proposal_over_an_open_one_says_it_set_that_one_aside_and_one_that_joins_says_nothing() {
        let mut session = demo_session();
        let alone = bars_copied(&mut session, &copy_bar_1_to_bar_2(None)).unwrap();
        let open = session.proposal().unwrap().id;

        let joined = bars_copied(&mut session, &copy_bar_1_to_bar_2(Some(open))).unwrap();
        let started = bars_copied(&mut session, &copy_bar_1_to_bar_2(None)).unwrap();

        assert!(!alone.contains("set aside"), "{alone}");
        assert!(!joined.contains("set aside"), "{joined}");
        assert!(says_it_set_aside(&started, open), "{started}");
        assert_eq!(session.proposal().map(|now| now.id), Some(open + 1));
    }

    #[test]
    fn a_copy_of_the_selection_from_the_page_is_proposed_on_top_with_what_the_card_shows() {
        let mut session = demo_session();
        let first = session.project().timeline_notes()[0];
        let copy = format!(
            r#"{{"notes":[{{"clipId":{},"noteId":{}}}],"gridTicks":240,"track":null,"toStartBar":2,"toBeat":0,"times":1,"variation":null,"into":null,"summary":""}}"#,
            first.id.clip.0, first.id.note.0
        );

        let told = notes_copied(&mut session, serde_json::from_str(&copy).unwrap()).unwrap();

        assert!(told.starts_with("Proposed: added on top of what is in "), "{told}");
        assert!(told.contains("(1 note(s))"), "{told}");
        assert!(told.ends_with(" The card shows: \"Synth\": 1 note(s) (1 new)."), "{told}");
    }

    #[test]
    fn a_copy_of_the_selection_to_another_track_from_the_page_names_the_track_it_came_from() {
        let mut session = demo_session();
        session.edit(vec![Command::AddTrack { name: "Lead".to_string(), kind: TrackKind::Instrument(Sound::Synth) }]).unwrap();
        let first = session.project().timeline_notes()[0];
        let copy = format!(
            r#"{{"notes":[{{"clipId":{},"noteId":{}}}],"gridTicks":240,"track":null,"toTrack":"Lead","toStartBar":2,"toBeat":0,"times":1,"variation":null,"into":null,"summary":""}}"#,
            first.id.clip.0, first.id.note.0
        );

        let told = notes_copied(&mut session, serde_json::from_str(&copy).unwrap()).unwrap();

        assert!(told.starts_with("Proposed: added from \"Synth\" on top of what is in "), "{told}");
        assert!(told.ends_with(" The card shows: \"Lead\": 1 note(s) (1 new)."), "{told}");
    }

    #[test]
    fn a_copy_of_the_selection_with_no_grid_step_is_refused_before_the_core() {
        let copy = r#"{"notes":[],"gridTicks":0,"track":null,"toStartBar":3,"toBeat":0,"times":1,"variation":null,"into":null,"summary":""}"#;

        assert!(serde_json::from_str::<NotesCopyDto>(copy).is_err());
    }

    #[test]
    fn a_copy_is_told_what_the_card_shows() {
        let mut session = demo_session();

        let told = bars_copied(&mut session, &copy_bar_1_to_bar_2(None)).unwrap();

        assert!(told.ends_with(" The card shows: \"Synth\": 18 note(s) (9 new, 9 removed)."), "{told}");
        assert_eq!(as_picked_on_the_card(None, &Locks::none()), "");
    }

    #[test]
    fn a_copy_into_a_new_variation_is_told_what_the_card_shows_as_picked() {
        let mut session = demo_session();
        notes_written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, Some("Busy"), None)).unwrap();
        let id = session.proposal().unwrap().id;

        let told = bars_copied(&mut session, &BarsCopyDto { variation: Some("Copied".to_string()), ..copy_bar_1_to_bar_2(Some(id)) }).unwrap();

        assert_eq!(session.proposal().unwrap().variations.len(), 2);
        assert!(told.ends_with(" The card shows: \"Synth\": 11 note(s) (2 new, 9 removed)."), "{told}");
    }

    #[test]
    fn a_proposal_brought_back_is_told_with_what_its_card_shows() {
        let mut session = demo_session();
        let id = rewrite_bar_1(&mut session);
        session.reject();
        let brought = session.bring_back(id).unwrap();

        let told = brought_back_summary(&brought, session.proposal(), &session.project().locks());

        assert_eq!(told, format!("{brought} The card shows: \"Synth\": 11 note(s) (2 new, 9 removed)."));
        assert_eq!(brought_back_summary(&brought, None, &Locks::none()), brought.to_string());
    }

    const ODD_TRACK: &str = "Lead \"x\"\n<y>";
    const ODD_TRACK_QUOTED: &str = r#""Lead \"x\"\n\u003cy\u003e""#;
    const ODD_OTHER: &str = "Keys \"k\"\n<v>";
    const ODD_OTHER_QUOTED: &str = r#""Keys \"k\"\n\u003cv\u003e""#;
    const ODD_LABEL: &str = "Busy \"b\"\n<u>";
    const ODD_LABEL_QUOTED: &str = r#""Busy \"b\"\n\u003cu\u003e""#;

    fn holds_each_only_as_one_escaped_string(told: &str, raw: &[&str], quoted: &[&str]) {
        for name in quoted {
            assert!(told.contains(name), "{name} in {told}");
        }
        for name in raw {
            assert!(!told.contains(name), "{told}");
        }
        assert!(!told.contains('<') && !told.contains('>'), "{told}");
    }

    #[test]
    fn a_copy_summary_names_each_track_filled_or_cleared_as_one_escaped_string() {
        let summary = copy_summary(&copied(&[(ODD_TRACK, 8)], &[ODD_OTHER], 2));

        assert!(summary.contains(&format!("on {ODD_TRACK_QUOTED} (8 note(s)); nothing to copy on {ODD_OTHER_QUOTED},")), "{summary}");
        holds_each_only_as_one_escaped_string(&summary, &[ODD_TRACK, ODD_OTHER], &[ODD_TRACK_QUOTED, ODD_OTHER_QUOTED]);
    }

    #[test]
    fn a_write_summary_names_the_track_the_variation_and_the_tracks_it_joins_each_as_one_escaped_string() {
        let mut session = demo_session();
        session.change_track(TrackChange::Rename { track: "Synth", name: ODD_TRACK }).unwrap();
        session.change_track(TrackChange::Add { name: Some(ODD_OTHER), sound: "bass" }).unwrap();
        notes_written(&mut session, &notes_write(ODD_TRACK, 1, DEMO_BAR_1_REWRITE, Some(ODD_LABEL), None)).unwrap();
        let id = session.proposal().unwrap().id;

        let summary = notes_written(&mut session, &notes_write(ODD_OTHER, 1, "1.1.000 A1 1/1 v100", Some(ODD_LABEL), Some(id))).unwrap();

        assert!(summary.starts_with(&format!("Proposed on the track {ODD_OTHER_QUOTED}: ")), "{summary}");
        assert!(summary.contains(&format!("together they change {ODD_TRACK_QUOTED}, {ODD_OTHER_QUOTED}.")), "{summary}");
        assert!(summary.contains(&format!("It is variation {ODD_LABEL_QUOTED} of 1")), "{summary}");
        holds_each_only_as_one_escaped_string(&summary, &[ODD_TRACK, ODD_OTHER, ODD_LABEL], &[ODD_TRACK_QUOTED, ODD_OTHER_QUOTED, ODD_LABEL_QUOTED]);
    }

    #[test]
    fn a_write_summary_with_no_proposal_open_still_says_the_notes_were_written() {
        let session = demo_session();
        assert_eq!(
            write_summary(session.proposal(), session.project().tracks(), &session.project().locks(), &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)),
            "Written for the track \"Synth\", but the app cannot read back what the proposal does there. The music has not changed."
        );
    }

    #[test]
    fn a_write_summary_with_no_part_for_the_written_track_still_says_the_notes_were_written() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        assert_eq!(
            write_summary(session.proposal(), session.project().tracks(), &session.project().locks(), &notes_write("Bass", 1, DEMO_BAR_1_REWRITE, None, None)),
            "Written for the track \"Bass\", but the app cannot read back what the proposal does there. The music has not changed."
        );
    }

    #[test]
    fn the_play_problem_follows_what_was_written() {
        assert_eq!(
            with_the_play_problem("Proposed on the track \"Synth\".".to_string(), "audio lock poisoned"),
            "Proposed on the track \"Synth\". The notes were written, but the app could not get the project ready to play, so the user may not hear the proposal: audio lock poisoned."
        );
    }

    mod writing_through_the_app {
        use std::panic::{AssertUnwindSafe, catch_unwind};

        use super::*;
        use crate::testing::app_state_on_an_engine;

        const RATE: u32 = 48_000;

        fn synth_bar_1() -> NotesWriteDto {
            notes_write("Synth", 1, DEMO_BAR_1_REWRITE, None, None)
        }

        fn poisoned<T>(mutex: &Mutex<T>) {
            let _ = catch_unwind(AssertUnwindSafe(|| {
                let _held = mutex.lock();
                panic!("a crash elsewhere while holding the lock");
            }));
        }

        #[test]
        fn a_write_the_app_cannot_play_is_told_as_made_with_the_problem_and_the_proposal_shown() {
            let (state, _processor) = app_state_on_an_engine(demo_session(), RATE);
            let told = notes_written(&mut demo_session(), &synth_bar_1()).unwrap();
            poisoned(&state.audio);

            let result = page_json(write_asked(&state, synth_bar_1()).expect("a write that was made"));

            assert_eq!(result["summary"], format!("{told} The notes were written, but the app could not get the project ready to play, so the user may not hear the proposal: audio lock poisoned."));
            assert!(result["project"]["proposal"].is_object(), "{result}");
        }

        #[test]
        fn a_write_the_app_plays_is_told_as_before() {
            let (state, _processor) = app_state_on_an_engine(demo_session(), RATE);
            let told = notes_written(&mut demo_session(), &synth_bar_1()).unwrap();

            let result = page_json(write_asked(&state, synth_bar_1()).unwrap());

            assert_eq!(result["summary"], told);
        }

        #[test]
        fn a_refused_write_is_still_refused() {
            let (state, _processor) = app_state_on_an_engine(demo_session(), RATE);

            let answer = write_asked(&state, notes_write("Nowhere", 1, DEMO_BAR_1_REWRITE, None, None)).map(|_| ());

            assert_eq!(answer, Err("nothing was written: there is no track named \"Nowhere\". The tracks are: \"Synth\".".to_string()));
            assert!(session_taken_now(&state.session).unwrap().proposal().is_none());
        }
    }

    #[test]
    fn a_track_that_is_not_there_has_no_name() {
        let session = demo_session();
        assert_eq!(track_name(session.project().tracks(), session.project().tracks()[0].id), "Synth");
        assert_eq!(track_name(session.project().tracks(), TrackId(99)), "");
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_hand_check_refuses_one_accept_of_the_open_proposal_through_the_core_and_only_when_asked() {
        let spent = std::sync::atomic::AtomicBool::new(false);
        let mut session = demo_session();
        let id = rewrite_bar_1(&mut session);

        assert_eq!(refused_for_a_hand_check(&mut session, id, false, &spent), Ok(()));
        assert_eq!(refused_for_a_hand_check(&mut session, id + 1, true, &spent), Ok(()));
        assert_eq!(session.not_applied(), None);
        assert_eq!(refused_for_a_hand_check(&mut session, id, true, &spent), Err(REFUSED_FOR_A_HAND_CHECK.to_string()));
        assert_eq!(session.not_applied(), Some(REFUSED_FOR_A_HAND_CHECK));
        assert_eq!(refused_for_a_hand_check(&mut session, id, true, &spent), Ok(()));
        assert!(session.accept(id).unwrap().is_some());
    }

    #[test]
    fn an_accept_names_the_selected_variation_only_when_the_open_proposal_offers_a_choice() {
        let mut session = demo_session();
        assert_eq!(variation_to_be_accepted(session.proposal(), 1), None);
        notes_written(&mut session, &notes_write("Synth", 1, DEMO_BAR_1_REWRITE, Some("Busy"), None)).unwrap();
        let id = session.proposal().unwrap().id;
        assert_eq!(variation_to_be_accepted(session.proposal(), id), None, "one variation is no choice");
        notes_written(&mut session, &notes_write("Synth", 1, "1.1.000 A3 1/1 v80", Some("Sparse"), Some(id))).unwrap();
        assert_eq!(variation_to_be_accepted(session.proposal(), id), Some("Busy".to_string()));
        session.pick_variation(id, None, 1);
        assert_eq!(variation_to_be_accepted(session.proposal(), id), Some("Sparse".to_string()));
        assert_eq!(variation_to_be_accepted(session.proposal(), id + 1), None, "a proposal no longer open");
    }

    fn busy_and_sparse_on_synth_and_bass() -> (Session, u32, TrackId) {
        let mut session = demo_session();
        session.edit(vec![saw_core::Command::AddTrack { name: "Bass".to_string(), kind: saw_core::TrackKind::Instrument(saw_core::Sound::Bass) }]).unwrap();
        let bass = session.project().tracks()[1].id;
        let labelled = |track, notes, label, into| NotesWrite { variation: Some(label), into, ..NotesWrite::new(track, 1, 1, notes) };
        let id = session.write_notes(labelled("Synth", DEMO_BAR_1_REWRITE, "Busy", None)).unwrap().id;
        session.write_notes(labelled("Bass", "1.1.000 C2 1/4 v100", "Busy", Some(id))).unwrap();
        session.write_notes(labelled("Synth", "1.1.000 A3 1/1 v80", "Sparse", Some(id))).unwrap();
        session.write_notes(labelled("Bass", "1.1.000 D2 1/2 v90", "Sparse", Some(id))).unwrap();
        (session, id, bass)
    }

    #[test]
    fn an_accept_of_variations_picked_track_by_track_names_no_one_variation() {
        let (mut session, id, bass) = busy_and_sparse_on_synth_and_bass();

        session.pick_variation(id, Some(bass), 1);

        assert_eq!(variation_to_be_accepted(session.proposal(), id), None);
    }

    #[test]
    fn claude_s_pick_is_answered_with_what_was_picked_and_what_the_card_shows_now() {
        let (mut session, _, _) = busy_and_sparse_on_synth_and_bass();

        let picked = session.pick_variation_named("Bass", "Sparse").unwrap();

        assert_eq!(
            picked_summary(&picked, session.proposal(), &session.project().locks()),
            "Picked variation \"Sparse\" for the track \"Bass\". The user hears it and decides whether to accept; the music has not changed. \
             The card shows: \"Synth\": 11 note(s) (2 new, 9 removed); \"Bass\": 1 note(s) (1 new)."
        );
    }

    mod accepting_through_the_app {
        use serde_json::Value;

        use super::*;
        use crate::testing::app_state_on_an_engine;

        const RATE: u32 = 48_000;

        fn accepted_on(session: Session, id: u32) -> Value {
            let (state, _processor) = app_state_on_an_engine(session, RATE);
            page_json(proposal_accepted(&state, id).expect("an accept the app answers"))
        }

        #[test]
        fn a_proposal_of_one_variation_accepted_through_the_app_is_taken_in_and_names_no_variation() {
            let mut session = demo_session();
            let id = rewrite_bar_1(&mut session);

            let answer = accepted_on(session, id);

            assert_eq!(answer["accepted"], true, "{answer}");
            assert_eq!(answer["variation"], Value::Null, "{answer}");
            assert_eq!(answer["project"]["proposal"], Value::Null, "{answer}");
            assert!(answer["notes"].as_array().is_some_and(|notes| !notes.is_empty()), "{answer}");
        }

        #[test]
        fn a_choice_of_variations_accepted_through_the_app_names_the_one_picked() {
            let (mut session, id, _) = busy_and_sparse_on_synth_and_bass();
            session.pick_variation(id, None, 1);

            let answer = accepted_on(session, id);

            assert_eq!(answer["accepted"], true, "{answer}");
            assert_eq!(answer["variation"], "Sparse", "{answer}");
        }

        fn rows_on_the_card(session: &Session) -> Value {
            page_json(ProjectView::of(session))["proposal"]["tracks"].clone()
        }

        #[test]
        fn a_choice_of_variations_accepted_through_the_app_carries_the_rows_of_the_one_applied() {
            let (mut session, id, _) = busy_and_sparse_on_synth_and_bass();
            let busy_rows = rows_on_the_card(&session);
            session.pick_variation(id, None, 1);
            let sparse_rows = rows_on_the_card(&session);
            assert_ne!(busy_rows, sparse_rows);

            let answer = accepted_on(session, id);

            assert_eq!(answer["variation"], "Sparse", "{answer}");
            assert_eq!(answer["tracks"], sparse_rows, "{answer}");
        }

        #[test]
        fn variations_picked_track_by_track_are_accepted_with_the_rows_of_each_track_s_pick_and_no_one_name() {
            let (mut session, id, bass) = busy_and_sparse_on_synth_and_bass();
            session.pick_variation(id, Some(bass), 1);
            let mixed_rows = rows_on_the_card(&session);

            let answer = accepted_on(session, id);

            assert_eq!(answer["variation"], Value::Null, "{answer}");
            assert_eq!(answer["tracks"], mixed_rows, "{answer}");
            assert_eq!(answer["tracks"][1]["picked"], 1, "{answer}");
        }

        #[test]
        fn an_id_that_names_no_open_proposal_is_not_accepted_and_the_open_one_stays() {
            let (session, id, _) = busy_and_sparse_on_synth_and_bass();

            let answer = accepted_on(session, id + 1);

            assert_eq!(answer["accepted"], false, "{answer}");
            assert_eq!(answer["variation"], Value::Null, "{answer}");
            assert_eq!(answer["tracks"], serde_json::json!([]), "{answer}");
            assert_eq!(answer["project"]["proposal"]["id"], id, "{answer}");
        }
    }

    mod while_the_user_records {
        use serde::de::DeserializeOwned;
        use serde_json::json;

        use super::*;
        use crate::testing::{app_state_on_an_engine, settings_asked as settings, whatever_its_edition};
        use saw_core::tool_input::WAIT_WHILE_RECORDING;

        const RATE: u32 = 48_000;

        fn recording() -> AppState {
            recording_on(demo_session())
        }

        fn recording_on(session: Session) -> AppState {
            let (state, _processor) = app_state_on_an_engine(session, RATE);
            let first = session_taken_now(&state.session).unwrap().project().tracks()[0].id;
            assert!(state.keys.record_onto(first));
            state
        }

        fn project_now(state: &AppState) -> serde_json::Value {
            whatever_its_edition(&page_json(ProjectView::of(&session_taken_now(&state.session).unwrap())))
        }

        fn asked<T: DeserializeOwned>(json: serde_json::Value) -> T {
            serde_json::from_value(json).expect("the page's words")
        }

        fn write() -> NotesWriteDto {
            asked(json!({ "track": "Synth", "startBar": 1, "endBar": 1, "notes": DEMO_BAR_1_REWRITE, "variation": null, "into": null, "summary": "A test change." }))
        }

        fn refused_and_unchanged<T>(state: &AppState, command: impl FnOnce(&AppState) -> Result<T, String>, what: &str) {
            let before = project_now(state);
            let answer = command(state).map(|_| ());
            assert_eq!(answer, Err(WAIT_WHILE_RECORDING.to_string()), "{what}");
            assert_eq!(project_now(state), before, "{what} changed nothing");
        }

        #[test]
        fn each_change_that_would_move_the_take_or_close_a_proposal_is_refused_and_changes_nothing() {
            let state = recording();

            refused_and_unchanged(&state, |state| write_asked(state, write()), "write_notes");
            refused_and_unchanged(
                &state,
                |state| notes_transform_asked(state, asked(json!({ "notes": null, "track": "Synth", "startBar": 1, "endBar": 1, "transforms": [{ "type": "transpose", "semitones": 2 }], "into": null, "summary": "Up." }))),
                "transform_notes",
            );
            refused_and_unchanged(
                &state,
                |state| copy_asked(state, asked(json!({ "track": "Synth", "fromStartBar": 1, "fromEndBar": 1, "toStartBar": 2, "toBeat": 0, "times": 1, "variation": null, "into": null, "summary": "Again.", "onTop": false }))),
                "copy_bars",
            );
            refused_and_unchanged(&state, |state| clip_change_asked(state, asked(json!({ "type": "split", "track": "Synth", "bar": 1 }))), "change_clip");
            refused_and_unchanged(&state, |state| import_may_land(state, None, 1), "change_clip import, before the file panel");
            for change in [
                json!({ "type": "add", "name": null, "sound": "pad" }),
                json!({ "type": "duplicate", "track": "Synth", "name": null }),
                json!({ "type": "rename", "track": "Synth", "name": "Lead" }),
                json!({ "type": "delete", "track": "Synth" }),
                json!({ "type": "setSound", "track": "Synth", "sound": "pad" }),
            ] {
                refused_and_unchanged(&state, |state| track_change_asked(state, asked(change.clone())), &format!("change_track {change}"));
            }
            for change in [
                json!({ "tempoBpm": 100.0 }),
                json!({ "lengthBars": 12 }),
                json!({ "cycleStartBar": 1, "cycleEndBar": 2, "cycleStartBeat": 0, "cycleEndBeat": 0 }),
                json!({ "cycleOn": false }),
                json!({ "key": { "root": 0, "scale": "major" } }),
                json!({ "tempoBpm": 100.0, "masterVolume": 80 }),
            ] {
                refused_and_unchanged(&state, |state| project_set(state, settings(change.clone())), &format!("set_project {change}"));
            }
        }

        #[test]
        fn the_mix_still_works_while_the_user_records() {
            let mut bass = demo_session();
            bass.change_track(TrackChange::SetSound { track: "Synth", sound: "bass" }).unwrap();
            let state = recording_on(bass);

            assert!(mix_asked(&state, asked(json!({ "track": "Synth", "muted": true, "soloed": null, "volumePercent": 60 }))).is_ok());
            for change in [
                json!({ "type": "setPan", "track": "Synth", "pan": -20 }),
                json!({ "type": "setGlide", "track": "Synth", "ms": 120 }),
            ] {
                let answer = track_change_asked(&state, asked(change.clone())).map(|_| ());
                assert_eq!(answer, Ok(()), "change_track {change}");
            }
            assert!(project_set(&state, settings(json!({ "masterVolume": 80 }))).is_ok());
            let after = project_now(&state);
            assert_eq!(after["masterVolume"], 80, "{after}");
        }

        fn recording_with_one_set_aside() -> (AppState, u32) {
            let mut session = demo_session();
            let id = rewrite_bar_1(&mut session);
            session.reject();
            (recording_on(session), id)
        }

        #[test]
        fn claudes_bring_back_is_refused_and_brings_nothing_back() {
            let (state, id) = recording_with_one_set_aside();

            refused_and_unchanged(&state, |state| claude_brought_back(state, id).map_err(|refused| refused.said), "claude's bring_back");
        }

        #[test]
        fn the_users_own_bring_back_still_works_while_they_record() {
            let (state, id) = recording_with_one_set_aside();

            assert!(brought_back(&state, id).is_ok());
            assert!(project_now(&state)["proposal"].is_object());
        }

        #[test]
        fn claude_is_told_to_wait_before_the_file_panel_opens_for_an_import() {
            let state = recording();
            assert_eq!(claude_waits(&state), Err(WAIT_WHILE_RECORDING.to_string()));

            state.keys.take_ended();
            assert_eq!(claude_waits(&state), Ok(()));
        }

        #[test]
        fn once_the_take_ends_claude_can_bring_back_again() {
            let (state, id) = recording_with_one_set_aside();
            state.keys.take_ended();

            assert!(claude_brought_back(&state, id).is_ok());
        }

        #[test]
        fn once_the_take_ends_claude_can_write_again() {
            let state = recording();
            state.keys.take_ended();

            assert!(write_asked(&state, write()).is_ok());
        }

        #[test]
        fn once_the_take_ends_a_transform_asked_through_the_app_is_proposed_and_answered_in_words() {
            let state = recording();
            state.keys.take_ended();

            let answer = notes_transform_asked(&state, asked(json!({ "notes": null, "track": "Synth", "startBar": 1, "endBar": 1, "transforms": [{ "type": "transpose", "semitones": 2 }], "into": null, "summary": "Up." }))).unwrap();

            let answer = page_json(answer);
            assert_eq!(
                answer["summary"],
                "Proposed the notes transposed up by 2 semitone(s); every other note is untouched. The card shows: \"Synth\": 9 note(s) (9 transposed). The user sees the proposal in their editor, can hear it, and decides whether to accept it. The music has not changed.",
                "{answer}"
            );
            assert_eq!(answer["project"]["proposal"]["tracks"][0]["summary"], "Up.", "{answer}");
        }

        #[test]
        fn once_the_take_ends_a_clip_change_asked_through_the_app_is_made_and_answered_in_words() {
            let state = recording();
            state.keys.take_ended();

            let answer = page_json(clip_change_asked(&state, asked(json!({ "type": "split", "track": "Synth", "bar": 2 }))).unwrap());

            assert_eq!(
                answer["summary"],
                "Done: Split \"Synth\" (bars 1 to 2) into bar 1 and bar 2. It took effect at once; the user sees it in the chat and can undo it.",
                "{answer}"
            );
            assert_eq!(answer["changes"], json!(["Split \"Synth\" (bars 1 to 2) into bar 1 and bar 2"]), "{answer}");
            assert_eq!(answer["project"]["tracks"][0]["clips"].as_array().map(Vec::len), Some(2), "{answer}");
        }
    }

    const CLAUDE_CHANGES_A_TRACK_THROUGH: [(&str, &str); 11] = [
        ("set_project", ".set_project("),
        ("transform_notes", ".transform_notes_with("),
        ("put_words_on_notes", ".put_words_on_notes("),
        ("change_track", ".change_track("),
        ("change_clip", ".change_clip("),
        ("mix_track", ".mix_track("),
        ("copy_bars", ".copy_bars("),
        ("copy_notes", ".copy_notes("),
        ("write_notes", ".write_notes("),
        ("claude_brings_back", ".bring_back("),
        ("pick_variation_named", ".pick_variation_named("),
    ];

    const THE_USERS_OR_CHANGES_NO_TRACK: [&str; 16] = [
        "accept_proposal",
        "reject_proposal",
        "bring_back",
        "claude_may_import",
        "list_set_aside",
        "pick_variation",
        "leave_out",
        "take_only_bars",
        "set_hearing",
        "tool_request",
        "read_region",
        "chat_context",
        "clip_at",
        "notes_starting_in",
        "notes_named",
        "selection_in_words",
    ];

    fn commands_in(source: &str) -> Vec<String> {
        let lines: Vec<&str> = source.lines().collect();
        lines
            .windows(2)
            .filter(|pair| pair[0].trim_start().starts_with("#[tauri::command"))
            .filter_map(|pair| pair[1].split("fn ").nth(1)?.split('(').next().map(str::to_string))
            .collect()
    }

    #[test]
    fn every_command_claudes_tools_call_is_sorted_by_whether_it_changes_a_track_and_each_that_does_is_tried_on_a_kept_out_one() {
        let mut commands = commands_in(include_str!("tools.rs"));
        commands.sort();
        let mut sorted: Vec<String> = CLAUDE_CHANGES_A_TRACK_THROUGH.iter().map(|(command, _)| *command).chain(THE_USERS_OR_CHANGES_NO_TRACK).map(str::to_string).collect();
        sorted.sort();
        assert_eq!(commands, sorted);

        let kept_out_tests = include_str!("../../crates/saw-core/tests/all/keep_ai_out.rs");
        let untried: Vec<&str> = CLAUDE_CHANGES_A_TRACK_THROUGH.iter().filter(|(_, call)| !kept_out_tests.contains(call)).map(|(command, _)| *command).collect();
        assert_eq!(untried, Vec::<&str>::new());
    }
}
