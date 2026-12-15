use std::future::{Future, ready};
use std::ops::Range;

use saw_core::tool_input::ViewChangeAsked;
use saw_core::{ClipId, MissingAudio, NoteRef, OutsideWork, Project, Session, TrackId, quoted_name};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selected {
    Notes(Vec<NoteRef>),
    Clip(ClipId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub selected: Selected,
    pub showing: Option<TrackId>,
    pub in_view: Option<Range<u64>>,
}

pub type LinesDone = Vec<String>;

pub trait Editor: Send + Sync + 'static {
    fn seen(&self) -> impl Future<Output = Result<Seen, String>> + Send;
    fn show(&self, change: ViewChangeAsked) -> impl Future<Output = Result<LinesDone, String>> + Send;
    type Shown: Send;
    fn shown(&self, session: &Session) -> Self::Shown;
    fn worked(&self, work: OutsideWork, shown: Self::Shown);
}

pub const NO_EDITOR: &str = "SAW has no editor window to ask, so what the user has selected and sees cannot be read or \
changed. Nothing was changed or proposed. Name the notes yourself: target \"bars\" with track, start_bar and end_bar.";

pub const NO_EDITOR_TO_SHOW: &str = "SAW has no editor window to change, so the view was not changed. Nothing was changed \
or proposed. Tell the user to open SAW's window and try again, or to change the view by hand.";

pub struct NoEditor;

impl Editor for NoEditor {
    fn seen(&self) -> impl Future<Output = Result<Seen, String>> + Send {
        ready(Err(NO_EDITOR.to_string()))
    }

    fn show(&self, _: ViewChangeAsked) -> impl Future<Output = Result<LinesDone, String>> + Send {
        ready(Err(NO_EDITOR_TO_SHOW.to_string()))
    }

    type Shown = ();
    fn shown(&self, _: &Session) {}
    fn worked(&self, _: OutsideWork, (): ()) {}
}

pub const NOTHING_SELECTED: &str = "Nothing is selected in SAW's editor: the user has no notes or clip selected. When the \
user speaks of \"these\" or \"the selected\" notes, ask them to select the notes in SAW and ask again, or name the notes \
yourself: transform_notes with target \"bars\", or set_view to select them.\n";

pub const NO_NOTES_SELECTED: &str = "INVALID_INPUT: the user has no notes selected in SAW, so there is no selection to \
transform. Nothing was proposed. Ask the user to select the notes in SAW, or name them: target \"bars\" with track, \
start_bar and end_bar.";

pub const ONLY_THE_VIEW: &str = "This is the user's view of the project: the music has not changed, and there is nothing here to undo.";

pub fn seen_in_words(project: &Project, missing: &MissingAudio, seen: &Seen) -> String {
    let selected = match &seen.selected {
        Selected::Notes(notes) => match still_there(project, notes).as_slice() {
            [] => NOTHING_SELECTED.to_string(),
            notes => project.selection_in_words(notes),
        },
        Selected::Clip(clip) => project.selected_clip_words(*clip, missing),
    };
    selected + &view_in_words(project, seen)
}

fn still_there(project: &Project, notes: &[NoteRef]) -> Vec<NoteRef> {
    project.timeline_notes().into_iter().map(|note| note.id).filter(|id| notes.contains(id)).collect()
}

fn view_in_words(project: &Project, seen: &Seen) -> String {
    let track = seen.showing.and_then(|showing| project.tracks().iter().find(|track| track.id == showing));
    let showing = track.map_or("The editor shows no track".to_string(), |track| format!("The editor shows the track {}", quoted_name(&track.name)));
    let in_view = seen.in_view.as_ref().map(|ticks| format!(", with {} in view", bars_in_view(project, ticks))).unwrap_or_default();
    format!("{showing}{in_view}.\n")
}

fn bars_in_view(project: &Project, ticks: &Range<u64>) -> String {
    let per_bar = project.time_signature().ticks_per_bar();
    let first = ticks.start / per_bar + 1;
    let last = first.max(ticks.end.div_ceil(per_bar));
    if first == last { format!("bar {first}") } else { format!("bars {first} to {last}") }
}

pub fn selected_notes(seen: &Seen) -> Result<&[NoteRef], String> {
    match &seen.selected {
        Selected::Notes(notes) if !notes.is_empty() => Ok(notes),
        _ => Err(NO_NOTES_SELECTED.to_string()),
    }
}

pub const SAVED_NOT_AN_UNDO_STEP: &str = "It is saved with the project and is not an undo step.";

fn kept_as(change: &ViewChangeAsked) -> String {
    match change {
        ViewChangeAsked::View(_) => String::new(),
        ViewChangeAsked::NotesBehind(_) => format!("{SAVED_NOT_AN_UNDO_STEP} "),
    }
}

pub fn shown_in_words(change: &ViewChangeAsked, done: &[String]) -> String {
    format!("Done: {}. {}{ONLY_THE_VIEW}", done.join("; "), kept_as(change))
}
