//! A project's length in bars: `Command::SetLength`, observed through
//! `timeline_notes()`, the loop, the undo history and the text Claude reads.
//! Also the clip's own end, the other half of which notes are heard.

mod common;

use common::{BAR, C4, E4, G4, QUARTER, one_clip_project, project_with, refs, refs_of, summary};
use saw_core::{Clip, Command, CommandError, History, Note, NoteRef, NotesWrite, Project, Session, TimeSignature, TrackId, WriteError};

fn set_length(bars: u32) -> Command {
    Command::SetLength { bars }
}

/// The fixture (4 bars long, its clip at bars 3–4) with a note in bar 3 and one in bar 4.
fn two_notes() -> Project {
    project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, BAR, QUARTER, 100)]).0
}

#[test]
fn a_new_project_is_four_bars_long() {
    let p = Project::new(120.0, TimeSignature::new(4, 4));
    assert_eq!(p.length_bars(), 4);
    assert_eq!(p.length_ticks(), 4 * BAR);
    // The length is counted in bars of the project's own meter.
    assert_eq!(Project::new(120.0, TimeSignature::new(6, 8)).length_ticks(), 4 * 2_880);
}

#[test]
fn lengthening_makes_room_to_write_in_the_new_bars() {
    let (mut p, track) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let in_bar_7 = Command::AddNote { track, pitch: G4, start_tick: 6 * BAR, duration_ticks: QUARTER, velocity: 100 };
    assert!(matches!(p.apply(in_bar_7.clone()), Err(CommandError::NoClipAt { .. } | CommandError::OutOfRange(_))));

    p.apply(set_length(8)).unwrap();

    assert_eq!(p.length_bars(), 8);
    p.apply(in_bar_7).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100), (G4, 6 * BAR, QUARTER, 100)]);
}

#[test]
fn shortening_hides_notes_beyond_the_end_and_lengthening_brings_them_back() {
    let mut p = two_notes();
    let before = refs(&p);

    p.apply(set_length(3)).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100)]);

    p.apply(set_length(4)).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100), (E4, 3 * BAR, QUARTER, 100)]);
    // The same notes, not copies: references held before still name them.
    assert_eq!(refs(&p), before);
}

#[test]
fn a_note_that_starts_inside_and_rings_past_the_end_stays() {
    let (mut p, _) = project_with(vec![Note::new(C4, BAR - QUARTER, 2 * BAR, 100)]);
    p.apply(set_length(3)).unwrap();
    assert_eq!(summary(&p), [(C4, 3 * BAR - QUARTER, 2 * BAR, 100)]);
}

#[test]
fn only_the_notes_that_start_inside_their_clip_are_heard() {
    // A 4-bar project whose one clip is a bar long, at bar 2: the clip ends well before the project does.
    // No command makes a clip shorter than its notes yet, so it is built so.
    let last_tick_inside = Note::new(C4, BAR - 1, QUARTER, 100);
    let at_the_clips_end = Note::new(E4, BAR, QUARTER, 100);
    let past_the_clips_end = Note::new(G4, 2 * BAR, QUARTER, 100);
    let (p, _, clip) = one_clip_project(Clip::midi(BAR, vec![last_tick_inside, at_the_clips_end, past_the_clips_end]), BAR);

    // The note inside keeps its whole length, though it rings past the clip's end.
    assert_eq!(summary(&p), [(C4, 2 * BAR - 1, QUARTER, 100)]);
    // The others are hidden, not gone.
    assert_eq!(p.clip(clip).unwrap().notes().len(), 3);
}

fn one_note_in_bar_3_of_a_project_cut_to_3_bars() -> (Project, TrackId, NoteRef) {
    let (mut p, track) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    p.apply(set_length(3)).unwrap();
    let note = refs(&p)[0];
    (p, track, note)
}

#[test]
fn notes_cannot_be_added_or_moved_to_beyond_the_end() {
    let (mut p, track, note) = one_note_in_bar_3_of_a_project_cut_to_3_bars();

    // Bar 4 is still inside the clip, but no longer inside the project.
    let add = Command::AddNote { track, pitch: G4, start_tick: 3 * BAR, duration_ticks: QUARTER, velocity: 100 };
    assert_eq!(p.apply(add), Err(CommandError::OutOfRange(None)));
    let push_out = Command::MoveNotes { notes: vec![note], delta_ticks: BAR as i64, delta_pitch: 0 };
    assert_eq!(p.apply(push_out), Err(CommandError::OutOfRange(Some(note))));
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100)]);
}

#[test]
fn a_note_may_be_moved_up_to_the_projects_last_tick() {
    let (mut p, _, note) = one_note_in_bar_3_of_a_project_cut_to_3_bars();

    // Up to the last tick is fine.
    let to_the_edge = Command::MoveNotes { notes: vec![note], delta_ticks: BAR as i64 - 1, delta_pitch: 0 };
    p.apply(to_the_edge).unwrap();
}

#[test]
fn a_note_hidden_beyond_the_end_of_the_project_can_still_be_moved_and_stays_hidden() {
    let mut p = two_notes();
    let [_, hidden] = refs_of(&p);
    p.apply(set_length(3)).unwrap();

    let further = Command::MoveNotes { notes: vec![hidden], delta_ticks: QUARTER as i64, delta_pitch: 0 };
    p.apply(further).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100)]);

    p.apply(set_length(4)).unwrap();
    assert_eq!(summary(&p), [(C4, 2 * BAR, QUARTER, 100), (E4, 3 * BAR + QUARTER, QUARTER, 100)]);
}

#[test]
fn a_loop_over_the_whole_project_follows_its_length() {
    let mut p = two_notes();
    assert_eq!(p.loop_range(), (0, 4 * BAR));

    p.apply(set_length(8)).unwrap();
    assert_eq!(p.loop_range(), (0, 8 * BAR));

    p.apply(set_length(2)).unwrap();
    assert_eq!(p.loop_range(), (0, 2 * BAR));
}

fn loop_over_bars(p: &mut Project, first: u64, last: u64) {
    p.set_loop((first - 1) * BAR, last * BAR);
}

fn loop_over_bars_2_to_3_of_a_project_grown_to_8_bars() -> Project {
    let mut p = two_notes();
    loop_over_bars(&mut p, 2, 3);
    p.apply(set_length(8)).unwrap();
    p
}

#[test]
fn a_loop_over_part_of_the_project_stays_put_when_it_grows() {
    let p = loop_over_bars_2_to_3_of_a_project_grown_to_8_bars();
    assert_eq!(p.loop_range(), (BAR, 3 * BAR));
}

#[test]
fn a_new_end_inside_a_partial_loop_pulls_the_loops_end_back_to_it() {
    let mut p = loop_over_bars_2_to_3_of_a_project_grown_to_8_bars();

    p.apply(set_length(2)).unwrap();
    assert_eq!(p.loop_range(), (BAR, 2 * BAR));
}

#[test]
fn a_new_end_before_a_partial_loop_makes_the_loop_the_whole_project() {
    let mut p = loop_over_bars_2_to_3_of_a_project_grown_to_8_bars();
    p.apply(set_length(2)).unwrap();

    p.apply(set_length(1)).unwrap();
    assert_eq!(p.loop_range(), (0, BAR));
}

#[test]
fn a_length_that_makes_no_sense_is_refused_and_changes_nothing() {
    let mut p = two_notes();
    for bars in [0, 1_000, u32::MAX] {
        assert_eq!(p.apply(set_length(bars)), Err(CommandError::BadLength { bars }));
    }
    assert_eq!(p.length_bars(), 4);
    assert_eq!(p.loop_range(), (0, 4 * BAR));
}

#[test]
fn the_refusal_of_a_bad_length_names_1_to_999() {
    let message = CommandError::BadLength { bars: 0 }.to_string();
    assert!(message.contains("1 to 999"), "{message}");
}

#[test]
fn lengths_of_1_and_999_bars_are_accepted() {
    let mut p = two_notes();
    p.apply(set_length(1)).unwrap();
    p.apply(set_length(999)).unwrap();
}

#[test]
fn a_change_of_length_is_one_undo_step_that_restores_the_loop_and_the_notes() {
    let mut p = two_notes();
    loop_over_bars(&mut p, 3, 4);
    let mut history = History::new();

    history.apply(&mut p, vec![set_length(3)]).unwrap();
    assert_eq!((p.length_bars(), p.loop_range()), (3, (2 * BAR, 3 * BAR)));
    assert_eq!(summary(&p).len(), 1);

    history.undo(&mut p).unwrap();
    assert_eq!((p.length_bars(), p.loop_range()), (4, (2 * BAR, 4 * BAR)));
    assert_eq!(summary(&p).len(), 2);
    assert_eq!(history.undo(&mut p).unwrap(), None);

    history.redo(&mut p).unwrap();
    assert_eq!((p.length_bars(), p.loop_range()), (3, (2 * BAR, 3 * BAR)));
    assert_eq!(summary(&p).len(), 1);
}

#[test]
fn setting_the_length_it_already_has_records_nothing() {
    let mut p = two_notes();
    let mut history = History::new();
    history.apply(&mut p, vec![set_length(4)]).unwrap();
    assert_eq!(history.undo(&mut p).unwrap(), None);
}

#[test]
fn claude_is_told_the_length_and_shown_only_what_is_inside_it() {
    let mut p = two_notes();
    p.apply(set_length(3)).unwrap();

    let text = p.read_region(1, 9).unwrap();

    assert!(text.contains("The project is 3 bars long."), "{text}");
    assert!(text.contains("3.1.000 C4") && !text.contains("4.1.000 E4"), "{text}");
    assert!(text.contains("Notes sound in bar 3."), "{text}");

    p.apply(set_length(1)).unwrap();
    let text = p.read_region(1, 1).unwrap();
    assert!(text.contains("The project is 1 bar long."), "{text}");
    assert!(text.contains("The project has no notes."), "{text}");
}

#[test]
fn claude_cannot_write_beyond_the_end_and_is_told_how_long_the_project_is() {
    let mut s = Session::new(two_notes());
    s.edit(vec![set_length(3)]).unwrap();

    let beyond = s.write_notes(NotesWrite::new("Synth", 3, 4, "3.1.000 C4 1/4 v100")).unwrap_err();

    assert!(matches!(beyond, WriteError::BeyondProject { .. }));
    let message = beyond.to_string();
    assert!(message.contains("3 bars long"), "{message}");
    assert_eq!(s.proposal(), None);
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap();
}

#[test]
fn changing_the_length_by_hand_discards_an_open_proposal_only_if_it_cuts_it_off() {
    // (Until real-project ticket 06 any change of length discarded it.)
    let mut s = Session::new(two_notes());
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 G4 1/4 v100")).unwrap();
    s.edit(vec![set_length(8)]).unwrap();
    assert!(s.proposal().is_some(), "bar 3 is still there");
    s.edit(vec![set_length(2)]).unwrap();
    assert_eq!(s.proposal(), None);
}

// --- Exactness: undoing a change of length leaves nothing behind. ---

/// A 4-bar project whose only clip covers bar 1, so bars 2–4 cannot be written into yet.
fn short_clip() -> (Project, TrackId) {
    let (p, track, _) = one_clip_project(Clip::midi(BAR, vec![Note::new(C4, 0, QUARTER, 100)]), 0);
    (p, track)
}

fn add_in_bar_3(track: TrackId) -> Command {
    Command::AddNote { track, pitch: G4, start_tick: 2 * BAR, duration_ticks: QUARTER, velocity: 100 }
}

#[test]
fn undoing_a_lengthening_also_takes_back_the_room_it_made() {
    let (mut p, track) = short_clip();
    let mut history = History::new();
    assert!(p.apply(add_in_bar_3(track)).is_err());

    history.apply(&mut p, vec![set_length(8)]).unwrap();
    history.undo(&mut p).unwrap();

    // Exactly as before: bar 3 is not writable again.
    assert!(matches!(p.apply(add_in_bar_3(track)), Err(CommandError::NoClipAt { .. })));

    history.redo(&mut p).unwrap();
    p.apply(add_in_bar_3(track)).unwrap();
}

#[test]
fn setting_the_same_length_is_a_step_when_it_grows_a_short_clip_to_the_end() {
    let (mut p, track) = short_clip();
    let mut history = History::new();
    history.apply(&mut p, vec![set_length(4)]).unwrap();
    p.apply(add_in_bar_3(track)).unwrap();
    p.apply(Command::DeleteNotes { notes: vec![refs(&p)[1]] }).unwrap();
    assert_eq!(history.undo(&mut p).unwrap(), Some(vec![]));
    assert!(p.apply(add_in_bar_3(track)).is_err());
}

#[test]
fn setting_the_same_length_again_records_nothing_alone_or_in_a_batch() {
    let (mut p, _) = short_clip();
    let mut history = History::new();
    history.apply(&mut p, vec![set_length(4)]).unwrap();
    history.apply(&mut p, vec![set_length(4)]).unwrap();
    history.apply(&mut p, vec![set_length(4), set_length(4)]).unwrap();
    history.undo(&mut p).unwrap();
    assert_eq!(history.undo(&mut p).unwrap(), None);
}

#[test]
fn a_clip_placed_more_than_once_is_left_alone_when_the_project_grows() {
    // Growing it would make its copies overlap.
    let (mut p, track, clip) = one_clip_project(Clip::midi(BAR, vec![Note::new(C4, 0, QUARTER, 100)]), 0);
    p.place_clip(track, clip, BAR);

    p.apply(set_length(8)).unwrap();

    assert_eq!(summary(&p), [(C4, 0, QUARTER, 100), (C4, BAR, QUARTER, 100)]);
    assert!(matches!(p.apply(add_in_bar_3(track)), Err(CommandError::NoClipAt { .. })));
}

#[test]
fn a_loop_set_past_the_end_is_trimmed_to_it() {
    let mut p = two_notes();
    p.set_loop(BAR, 9 * BAR);
    assert_eq!(p.loop_range(), (BAR, 4 * BAR));
}

#[test]
fn a_loop_wholly_past_the_end_is_ignored() {
    let mut p = two_notes();
    p.set_loop(BAR, 9 * BAR);
    p.set_loop(5 * BAR, 6 * BAR); // wholly outside: ignored
    assert_eq!(p.loop_range(), (BAR, 4 * BAR));
}
