mod common;

use common::{C4, FIXTURE_CLIP_START, QUARTER, project_with};
use saw_core::{Command, Key, KeyChange, Note, NotesWrite, ProjectSettings, Session};

const AT_START_BPM: f64 = 120.0;
const BAR_3: &str = "3.1.000 C4 1/4 v100";

fn c_major() -> Key {
    Key::new(0, "major").expect("C major is a key")
}

fn saved_session_at_120_bpm_with_c4_in_bar_3() -> Session {
    let mut s = Session::new(project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0);
    let saved = s.save_point();
    s.mark_saved(saved);
    s
}

fn tempo(bpm: f64) -> Vec<Command> {
    vec![Command::SetTempo { bpm }]
}

fn drag_tempo_through(s: &mut Session, bpms: &[f64]) {
    for &bpm in bpms {
        s.drag(tempo(bpm)).unwrap();
    }
}

fn a_note_added_by_hand_on_beat_2_of_bar_3(s: &Session) -> Vec<Command> {
    let track = s.project().tracks()[0].id;
    let start_tick = FIXTURE_CLIP_START + QUARTER;
    vec![Command::AddNote { track, pitch: C4, start_tick, duration_ticks: QUARTER, velocity: 100 }]
}

#[test]
fn each_live_change_is_heard_at_once_and_is_outside_the_undo_history() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();

    drag_tempo_through(&mut s, &[125.0, 131.0]);

    assert_eq!(s.project().tempo_bpm(), 131.0);
    assert!(s.done_step_ids().is_empty());
    assert!(!s.has_unsaved_changes());
}

#[test]
fn several_live_changes_then_the_end_of_the_drag_make_exactly_one_undo_step() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[125.0, 131.0, 140.0]);

    let step = s.end_drag();

    assert_eq!(s.done_step_ids().len(), 1);
    assert_eq!(step, s.done_step_ids().last().copied());
    assert!(s.has_unsaved_changes());
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), AT_START_BPM, "undo returns to the value at the start");
    assert!(s.done_step_ids().is_empty());
    assert!(!s.has_unsaved_changes());
    s.redo().unwrap();
    assert_eq!(s.project().tempo_bpm(), 140.0, "redo returns to the value at the end");
}

#[test]
fn a_drag_that_ends_at_its_start_leaves_no_step_and_nothing_unsaved() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[125.0, 90.0, AT_START_BPM]);

    assert_eq!(s.end_drag(), None);

    assert!(s.done_step_ids().is_empty());
    assert!(!s.has_unsaved_changes());
    assert_eq!(s.project().tempo_bpm(), AT_START_BPM);
}

#[test]
fn a_drag_keeps_what_redo_would_have_done_only_when_it_makes_a_step() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    s.edit(tempo(100.0)).unwrap();
    s.undo().unwrap();

    drag_tempo_through(&mut s, &[125.0, AT_START_BPM]);
    s.end_drag();
    assert!(s.redo_step_id().is_some(), "a drag back to its start leaves redo alone");

    drag_tempo_through(&mut s, &[125.0]);
    s.end_drag();
    assert_eq!(s.redo_step_id(), None, "a kept drag is a new step, so there is nothing to redo");
}

#[test]
fn an_open_proposal_stays_open_through_a_drag_and_its_end() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;

    drag_tempo_through(&mut s, &[125.0, 131.0]);
    assert_eq!(s.proposal().map(|p| p.id), Some(id), "while dragging");
    s.end_drag();

    assert_eq!(s.proposal().map(|p| p.id), Some(id), "once the drag is kept");
}

#[test]
fn an_undo_mid_drag_ends_the_drag_first_and_then_undoes_it() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[125.0, 131.0]);

    s.undo().unwrap();

    assert_eq!(s.project().tempo_bpm(), AT_START_BPM);
    assert!(s.done_step_ids().is_empty());
    s.redo().unwrap();
    assert_eq!(s.project().tempo_bpm(), 131.0, "the drag was kept as a step up to where it had got");
    assert_eq!(s.end_drag(), None, "the drag is over, so ending it again keeps nothing");
}

#[test]
fn another_change_mid_drag_ends_the_drag_first_and_comes_after_it() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[125.0, 131.0]);

    s.set_project(ProjectSettings { key: Some(KeyChange::Set(c_major())), ..ProjectSettings::default() }).unwrap();

    assert_eq!(s.done_step_ids().len(), 2);
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), 131.0, "undo takes back the later change only");
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), AT_START_BPM);
}

#[test]
fn a_hand_edit_mid_drag_ends_the_drag_first() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[131.0]);

    let edit = a_note_added_by_hand_on_beat_2_of_bar_3(&s);
    s.edit(edit).unwrap();

    assert_eq!(s.done_step_ids().len(), 2);
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), 131.0, "undo takes back the note and leaves the drag");
}

#[test]
fn an_undo_mid_drag_undoes_the_drag_and_so_keeps_an_open_proposal() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    let edit = a_note_added_by_hand_on_beat_2_of_bar_3(&s);
    s.edit(edit).unwrap();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    drag_tempo_through(&mut s, &[131.0]);

    s.undo().unwrap();

    assert_eq!(s.project().tempo_bpm(), AT_START_BPM);
    assert_eq!(s.proposal().map(|p| p.id), Some(id), "the step undone is the drag, which leaves the notes alone");
}

#[test]
fn a_hand_edit_made_after_a_drag_ends_is_its_own_step() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[125.0, 131.0]);
    s.end_drag();

    s.edit(tempo(90.0)).unwrap();

    assert_eq!(s.done_step_ids().len(), 2);
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), 131.0, "undo takes back the hand edit and leaves the drag");
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), AT_START_BPM);
}

#[test]
fn a_live_change_of_another_setting_ends_the_drag_first() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[131.0]);

    s.drag(vec![Command::SetKey { key: Some(c_major()) }]).unwrap();
    s.end_drag();

    assert_eq!(s.done_step_ids().len(), 2);
    s.undo().unwrap();
    assert_eq!((s.project().tempo_bpm(), s.project().key()), (131.0, None), "the key drag is undone on its own");
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), AT_START_BPM);
}

#[test]
fn a_refused_live_change_changes_nothing_and_the_drag_goes_on() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[131.0]);

    assert!(s.drag(tempo(900.0)).is_err());
    assert_eq!(s.project().tempo_bpm(), 131.0);
    drag_tempo_through(&mut s, &[140.0]);
    s.end_drag();

    assert_eq!(s.done_step_ids().len(), 1);
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), AT_START_BPM);
}

#[test]
fn a_live_change_of_the_same_setting_on_another_track_ends_the_drag_first() {
    let mut project = project_with(Vec::new()).0;
    let synth = project.tracks()[0].id;
    let bass = project.add_track("Bass");
    let mut s = Session::new(project);
    let rename = |track, name: &str| vec![Command::RenameTrack { track, name: name.to_string() }];

    s.drag(rename(synth, "Lead")).unwrap();
    s.drag(rename(bass, "Low")).unwrap();
    s.end_drag();

    assert_eq!(s.done_step_ids().len(), 2);
    s.undo().unwrap();
    let names: Vec<&str> = s.project().tracks().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Lead", "Bass"]);
}
