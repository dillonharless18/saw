use saw_core::{ClipId, NoteId, NoteRef, NotesWrite, Project, Session};
use serde::Serialize;

use crate::{EditResult, NoteRefDto, ProjectView};

pub(crate) const DEMO_BAR_1_REWRITE: &str = "1.1.000 C4 1/4 v100\n1.2.000 E4 1/4 v90";

pub(crate) fn rewrite_bar_1(session: &mut Session) -> u32 {
    session.write_notes(NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE)).unwrap().id
}

pub(crate) fn keys_of(value: &serde_json::Value) -> Vec<&str> {
    value.as_object().expect("an object").keys().map(String::as_str).collect()
}

pub(crate) fn page_json(value: impl Serialize) -> serde_json::Value {
    serde_json::to_value(value).expect("the page's words")
}

pub(crate) fn demo_session() -> Session {
    Session::new(Project::demo())
}

pub(crate) fn note(clip: u32, note: u32) -> NoteRef {
    NoteRef {
        clip: ClipId(clip),
        note: NoteId(note),
    }
}

pub(crate) fn edit_result() -> EditResult {
    EditResult {
        project: ProjectView::of(&demo_session()),
        notes: vec![NoteRefDto::from(note(1, 2))],
    }
}
