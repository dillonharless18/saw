//! Notes hidden past their clip's end: a clip shorter than what it holds
//! keeps the notes beyond its end, hidden, and a hidden note may be edited
//! and stay hidden, as one beyond the project's end may.

mod common;

use common::{BAR, C4, E4, SIXTEENTH, add_sixteenth, project_with, refs, refs_of, set_clip_length, summary};
use saw_core::{ClipId, Command, CommandError, History, Note, NoteRef, Project};

struct OneHidden {
    project: Project,
    clip: ClipId,
    heard: NoteRef,
    hidden: NoteRef,
}

/// The fixture (its 2-bar clip at bars 3–4) with a note in bar 3 and one in
/// bar 4, the clip then cut to bar 3 alone: the note in bar 4 is hidden.
fn clip_cut_to_bar_3_hiding_a_note_in_bar_4_at(clip_tick: u64) -> OneHidden {
    let (mut project, _) = project_with(vec![Note::new(C4, 0, SIXTEENTH, 100), Note::new(E4, clip_tick, SIXTEENTH, 100)]);
    let [heard, hidden] = refs_of(&project);
    set_clip_length(&mut project, heard.clip, BAR);
    assert_eq!(refs(&project), [heard], "the note in bar 4 is hidden");
    OneHidden { project, clip: heard.clip, heard, hidden }
}

fn one_hidden() -> OneHidden {
    clip_cut_to_bar_3_hiding_a_note_in_bar_4_at(BAR)
}

fn start_in_clip(p: &Project, clip: ClipId, r: NoteRef) -> u64 {
    let notes = p.clip(clip).unwrap().notes();
    notes.iter().find(|(id, _)| *id == r.note).map(|(_, n)| n.start_tick).expect("the note is kept")
}

#[test]
fn a_shortened_clip_keeps_its_hidden_notes_and_lengthening_brings_them_back() {
    let OneHidden { project: mut p, clip, heard, hidden } = one_hidden();
    assert_eq!(summary(&p), [(C4, 2 * BAR, SIXTEENTH, 100)]);
    assert_eq!(p.clip(clip).unwrap().notes().len(), 2, "hidden, not deleted");

    set_clip_length(&mut p, clip, 2 * BAR);

    assert_eq!(summary(&p), [(C4, 2 * BAR, SIXTEENTH, 100), (E4, 3 * BAR, SIXTEENTH, 100)]);
    // The same notes, not copies: references held before still name them.
    assert_eq!(refs(&p), [heard, hidden]);
}

#[test]
fn a_hidden_note_can_be_moved_and_resized_and_stays_hidden() {
    let OneHidden { project: mut p, clip, heard, hidden } = one_hidden();

    p.apply(Command::MoveNotes { notes: vec![hidden], delta_ticks: SIXTEENTH as i64, delta_pitch: 2 }).unwrap();
    p.apply(Command::ResizeNotes { notes: vec![hidden], delta_ticks: SIXTEENTH as i64 }).unwrap();

    assert_eq!(refs(&p), [heard], "still hidden");
    set_clip_length(&mut p, clip, 2 * BAR);
    assert_eq!(summary(&p)[1], (E4 + 2, 3 * BAR + SIXTEENTH, 2 * SIXTEENTH, 100));
}

#[test]
fn a_hidden_note_moved_back_inside_its_clip_is_heard_again() {
    let OneHidden { project: mut p, heard, hidden, .. } = one_hidden();

    p.apply(Command::MoveNotes { notes: vec![hidden], delta_ticks: -(SIXTEENTH as i64), delta_pitch: 0 }).unwrap();

    assert_eq!(refs(&p), [heard, hidden]);
    assert_eq!(summary(&p)[1], (E4, 3 * BAR - SIXTEENTH, SIXTEENTH, 100));
}

#[test]
fn a_heard_note_still_may_not_be_moved_past_its_clips_end() {
    let OneHidden { project: mut p, heard, .. } = one_hidden();
    let before = summary(&p);

    let result = p.apply(Command::MoveNotes { notes: vec![heard], delta_ticks: BAR as i64, delta_pitch: 0 });

    assert_eq!(result, Err(CommandError::OutOfRange(Some(heard))));
    assert_eq!(summary(&p), before);
}

#[test]
fn a_hidden_note_moved_absurdly_far_is_refused_and_nothing_changes() {
    let OneHidden { project: mut p, clip, hidden, .. } = one_hidden();

    let result = p.apply(Command::MoveNotes { notes: vec![hidden], delta_ticks: i64::MAX, delta_pitch: 0 });

    assert_eq!(result, Err(CommandError::OutOfRange(Some(hidden))));
    assert_eq!(start_in_clip(&p, clip, hidden), BAR);
}

#[test]
fn a_hidden_note_can_be_quantised_and_the_undo_puts_it_back_exactly() {
    let OneHidden { project: mut p, clip, heard, hidden } = clip_cut_to_bar_3_hiding_a_note_in_bar_4_at(BAR + 200);
    let mut history = History::new();

    history.apply(&mut p, vec![Command::QuantiseNotes { notes: vec![hidden], step_ticks: SIXTEENTH }]).unwrap();
    // To the nearest sixteenth, though the clip ends before it; and still hidden.
    assert_eq!(start_in_clip(&p, clip, hidden), BAR + SIXTEENTH);
    assert_eq!(refs(&p), [heard]);

    assert_eq!(history.undo(&mut p), Ok(Some(vec![hidden])));
    assert_eq!(start_in_clip(&p, clip, hidden), BAR + 200);
}

#[test]
fn undoing_the_deletion_of_a_hidden_note_puts_it_back_hidden() {
    let OneHidden { project: mut p, clip, heard, hidden } = one_hidden();
    let mut history = History::new();

    history.apply(&mut p, vec![Command::DeleteNotes { notes: vec![hidden] }]).unwrap();
    assert_eq!(p.clip(clip).unwrap().notes().len(), 1);

    assert_eq!(history.undo(&mut p), Ok(Some(vec![hidden])));
    assert_eq!(refs(&p), [heard], "back, and still hidden");
    assert_eq!(start_in_clip(&p, clip, hidden), BAR);

    history.redo(&mut p).unwrap();
    assert_eq!(p.clip(clip).unwrap().notes().len(), 1);
}

#[test]
fn a_new_note_still_has_to_start_inside_its_clip() {
    let OneHidden { project: mut p, clip, heard, .. } = one_hidden();
    let track = p.tracks()[0].id;
    let before = p.clip(clip).unwrap().notes().len();

    // Bar 4, where the clip no longer reaches.
    let result = p.apply(add_sixteenth(track, C4, 3 * BAR));

    assert!(matches!(result, Err(CommandError::NoClipAt { .. })), "{result:?}");
    assert_eq!(p.clip(clip).unwrap().notes().len(), before);
    assert_eq!(refs(&p), [heard]);
}
