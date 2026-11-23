//! Tracks: adding one as an undoable edit, what it holds, and its name.
//! Observed through `Project`, `History` and `Session`.

mod common;

use common::{BAR, C4, E4, SIXTEENTH, summary};
use saw_core::{Command, CommandError, History, NotesWrite, Project, Session, Sound, TimeSignature};

fn empty() -> Project {
    Project::empty(TimeSignature::new(4, 4))
}

fn add(name: &str) -> Command {
    Command::AddTrack { name: name.to_string(), sound: Sound::Synth }
}

fn names(p: &Project) -> Vec<&str> {
    p.tracks().iter().map(|t| t.name.as_str()).collect()
}

/// A 1/16 note of `pitch` at the start of the project, on `track`.
fn note_on(track: saw_core::TrackId, pitch: u8) -> Command {
    Command::AddNote { track, pitch, start_tick: 0, duration_ticks: SIXTEENTH, velocity: 100 }
}

#[test]
fn a_project_starts_with_one_track_called_synth() {
    assert_eq!(names(&empty()), ["Synth"]);
    assert_eq!(names(&Project::demo()), ["Synth"]);
}

#[test]
fn adding_a_track_puts_it_last_with_room_to_write_anywhere_in_the_project() {
    let mut p = empty();

    p.apply(add("Bass")).unwrap();

    assert_eq!(names(&p), ["Synth", "Bass"]);
    let bass = p.tracks()[1].id;
    // The project is 4 bars long: a note in its last bar has somewhere to go.
    p.apply(Command::AddNote { track: bass, pitch: C4, start_tick: 3 * BAR, duration_ticks: SIXTEENTH, velocity: 100 })
        .unwrap();
    assert_eq!(summary(&p), vec![(C4, 3 * BAR, SIXTEENTH, 100)]);
}

#[test]
fn notes_on_different_tracks_are_kept_apart() {
    let mut p = empty();
    p.apply(add("Bass")).unwrap();
    let (synth, bass) = (p.tracks()[0].id, p.tracks()[1].id);

    p.apply(note_on(synth, E4)).unwrap();
    p.apply(note_on(bass, C4)).unwrap();

    let tracks_of: Vec<(u8, saw_core::TrackId)> = p.timeline_notes().iter().map(|n| (n.pitch, n.track)).collect();
    assert_eq!(tracks_of, [(C4, bass), (E4, synth)]);
}

#[test]
fn a_track_added_after_the_project_was_lengthened_reaches_its_end_and_grows_with_it() {
    let mut p = empty();
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    p.apply(add("Bass")).unwrap();
    let bass = p.tracks()[1].id;
    let in_bar = |bar: u64| Command::AddNote { track: bass, pitch: C4, start_tick: (bar - 1) * BAR, duration_ticks: SIXTEENTH, velocity: 100 };

    p.apply(in_bar(8)).unwrap();
    p.apply(Command::SetLength { bars: 12 }).unwrap();
    p.apply(in_bar(12)).unwrap();

    assert_eq!(summary(&p).len(), 2);
}

#[test]
fn a_name_must_be_something_and_not_one_another_track_has() {
    let mut p = empty();

    assert_eq!(p.apply(add("")), Err(CommandError::BadTrackName { name: String::new() }));
    assert_eq!(p.apply(add("   ")), Err(CommandError::BadTrackName { name: "   ".to_string() }));
    assert_eq!(p.apply(add("Synth")), Err(CommandError::BadTrackName { name: "Synth".to_string() }));
    assert_eq!(names(&p), ["Synth"]);
}

#[test]
fn a_name_is_kept_without_the_space_around_it() {
    let mut p = empty();
    p.apply(add("  Bass ")).unwrap();
    assert_eq!(names(&p), ["Synth", "Bass"]);
}

#[test]
fn the_next_name_for_a_kind_of_track_is_the_first_number_not_taken() {
    let mut p = empty();
    assert_eq!(p.next_track_name("Synth"), "Synth 2");
    assert_eq!(p.next_track_name("Bass"), "Bass");

    p.apply(add("Synth 2")).unwrap();
    p.apply(add("Synth 4")).unwrap();
    assert_eq!(p.next_track_name("Synth"), "Synth 3");
}

#[test]
fn undoing_an_add_takes_the_track_away_and_redo_brings_the_same_one_back() {
    let mut p = empty();
    let mut history = History::new();
    history.apply(&mut p, vec![add("Bass")]).unwrap();
    let bass = p.tracks()[1].id;
    history.apply(&mut p, vec![note_on(bass, C4)]).unwrap();
    let with_note = p.clone();

    history.undo(&mut p).unwrap();
    history.undo(&mut p).unwrap();
    assert_eq!(names(&p), ["Synth"]);
    assert!(summary(&p).is_empty());

    history.redo(&mut p).unwrap();
    assert_eq!(p.tracks()[1].id, bass, "the same track, not a new one");
    // The note's redo names the track by its id, so it only works if the id is the same.
    history.redo(&mut p).unwrap();
    assert_eq!(p, with_note);
}

#[test]
fn removing_a_track_takes_its_notes_and_undoing_that_puts_everything_back_exactly() {
    let mut p = empty();
    p.apply(add("Bass")).unwrap();
    p.apply(add("Lead")).unwrap();
    let bass = p.tracks()[1].id;
    p.apply(note_on(bass, C4)).unwrap();
    p.apply(note_on(bass, E4)).unwrap();
    let before = p.clone();
    let mut history = History::new();

    history.apply(&mut p, vec![Command::RemoveTrack { track: bass }]).unwrap();
    assert_eq!(names(&p), ["Synth", "Lead"]);
    assert!(summary(&p).is_empty(), "its notes went with it");

    let back = history.undo(&mut p).unwrap().expect("there was a step to undo");
    assert_eq!(back.len(), 2, "its notes come back to be selected");
    assert_eq!(p, before, "the track is back in its place, with its clip and its notes");
}

#[test]
fn the_last_track_cannot_be_removed() {
    let mut p = empty();
    let only = p.tracks()[0].id;
    assert_eq!(p.apply(Command::RemoveTrack { track: only }), Err(CommandError::LastTrack));
    assert_eq!(names(&p), ["Synth"]);
}

#[test]
fn a_new_track_is_saved_with_the_project_and_comes_back() {
    let mut p = Project::demo();
    p.apply(add("Bass")).unwrap();
    let bass = p.tracks()[1].id;
    p.apply(note_on(bass, C4)).unwrap();

    let back = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!(back, p);
    assert_eq!(names(&back), ["Synth", "Bass"]);
}

#[test]
fn adding_a_track_discards_an_open_proposal_and_counts_as_a_change_to_save() {
    let mut s = Session::new(empty());
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C4 1/4 v100")).unwrap();

    s.edit(vec![add("Bass")]).unwrap();

    assert!(s.proposal().is_none());
    assert!(s.has_unsaved_changes());
}

#[test]
fn a_proposal_says_which_track_it_is_for() {
    let mut s = Session::new(empty());
    s.edit(vec![add("Bass")]).unwrap();
    let bass = s.project().tracks()[1].id;

    let proposal = s.write_notes(NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100")).unwrap();

    assert_eq!(proposal.chosen().track, bass);
}

#[test]
fn a_file_whose_tracks_share_a_name_or_have_none_is_damaged() {
    let mut p = Project::demo();
    p.apply(add("Bass")).unwrap();
    for bad in ["Synth", "", "  "] {
        let mut file: serde_json::Value = serde_json::from_str(&p.to_file_text()).unwrap();
        file["tracks"][1]["name"] = serde_json::json!(bad);

        let refusal = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

        assert!(refusal.starts_with("it is damaged"), "\"{bad}\": {refusal}");
        assert!(refusal.contains("track"), "\"{bad}\": {refusal}");
    }
}

// Renaming a track.

fn rename(track: saw_core::TrackId, name: &str) -> Command {
    Command::RenameTrack { track, name: name.to_string() }
}

#[test]
fn renaming_a_track_changes_its_name_and_nothing_else() {
    let mut p = Project::demo();
    let synth = p.tracks()[0].id;
    let notes = p.timeline_notes();

    p.apply(rename(synth, "  Lead ")).unwrap();

    assert_eq!(names(&p), ["Lead"], "kept without the space around it");
    assert_eq!(p.tracks()[0].id, synth);
    assert_eq!(p.timeline_notes(), notes);
}

#[test]
fn a_track_cannot_be_renamed_to_nothing_or_to_another_tracks_name() {
    let mut p = empty();
    p.apply(add("Bass")).unwrap();
    let bass = p.tracks()[1].id;

    assert_eq!(p.apply(rename(bass, " ")), Err(CommandError::BadTrackName { name: " ".to_string() }));
    assert_eq!(p.apply(rename(bass, "Synth")), Err(CommandError::BadTrackName { name: "Synth".to_string() }));
    assert_eq!(
        p.apply(rename(saw_core::TrackId(99), "Lead")),
        Err(CommandError::UnknownTrack(saw_core::TrackId(99)))
    );
    assert_eq!(names(&p), ["Synth", "Bass"]);
}

#[test]
fn renaming_is_undone_and_redone_and_a_name_it_already_has_is_not_a_step() {
    let mut p = empty();
    let mut history = History::new();
    let synth = p.tracks()[0].id;

    history.apply(&mut p, vec![rename(synth, "Lead")]).unwrap();
    // The same name again, and the same with space around it.
    history.apply(&mut p, vec![rename(synth, "Lead")]).unwrap();
    history.apply(&mut p, vec![rename(synth, " Lead ")]).unwrap();

    history.undo(&mut p).unwrap();
    assert_eq!(names(&p), ["Synth"], "one undo is back to the first name");
    assert_eq!(history.undo(&mut p), Ok(None));
    history.redo(&mut p).unwrap();
    assert_eq!(names(&p), ["Lead"]);
}

#[test]
fn a_new_name_is_saved_with_the_project() {
    let mut p = Project::demo();
    let synth = p.tracks()[0].id;
    p.apply(rename(synth, "Lead")).unwrap();

    let back = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!(names(&back), ["Lead"]);
}

#[test]
fn renaming_a_track_keeps_an_open_proposal_for_it_and_counts_as_a_change_to_save() {
    let mut s = Session::new(empty());
    let synth = s.project().tracks()[0].id;
    let id = s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C4 1/4 v100")).unwrap().id;

    s.edit(vec![rename(synth, "Lead")]).unwrap();

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    assert!(s.has_unsaved_changes());
    assert!(s.accept(id).unwrap().is_some(), "and it can still be accepted, onto the renamed track");
    assert_eq!(s.project().timeline_notes().len(), 1);
}

// Deleting a track, through the session.

#[test]
fn deleting_a_track_discards_an_open_proposal_and_undo_brings_the_track_back_with_its_notes() {
    let mut s = Session::new(empty());
    s.edit(vec![add("Bass")]).unwrap();
    let bass = s.project().tracks()[1].id;
    s.edit(vec![note_on(bass, C4)]).unwrap();
    s.write_notes(NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100")).unwrap();

    s.edit(vec![Command::RemoveTrack { track: bass }]).unwrap();
    assert!(s.proposal().is_none());
    assert_eq!(names(s.project()), ["Synth"]);

    let back = s.undo().unwrap().expect("there was a step to undo");
    assert_eq!(names(s.project()), ["Synth", "Bass"]);
    assert_eq!(back.len(), 1, "its note is handed back to be selected");
}
