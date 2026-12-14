use crate::common;

use common::{BAR, C4, E4, G4, QUARTER, new_session, saved_json, summary};
use saw_core::{Clip, Command, LeftOut, Note, NoteRef, Project, Session, TimeSignature, TrackId};
use serde_json::json;

const EIGHTH: u64 = QUARTER / 2;
const BARS: u32 = 4;
const PROJECT_END: u64 = BARS as u64 * BAR;

fn keys_on_four_bars() -> (Session, TrackId) {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Keys");
    let clip = project.add_clip(Clip::midi(PROJECT_END, vec![]));
    project.place_clip(track, clip, 0);
    (Session::new(project), track)
}

fn starts_and_lengths(s: &Session, added: &[NoteRef]) -> Vec<(u8, u64, u64)> {
    let notes = s.project().timeline_notes();
    added
        .iter()
        .map(|r| notes.iter().find(|n| n.id == *r).map(|n| (n.pitch, n.start_tick, n.duration_ticks)).expect("an added note is on the timeline"))
        .collect()
}

fn played_loosely() -> [Note; 3] {
    [Note::new(C4, 70, 400, 90), Note::new(E4, QUARTER + 300, 700, 90), Note::new(G4, BAR - 100, 123, 90)]
}

#[test]
fn a_new_project_starts_with_snap_off() {
    assert!(!new_session().project().record_snap());
}

#[test]
fn with_snap_on_a_pass_lands_its_starts_on_the_step_keeps_its_lengths_and_one_undo_takes_it_all_back() {
    let (mut s, track) = keys_on_four_bars();
    s.set_record_snap(true);
    let before = summary(s.project());
    let steps_before = s.done_step_ids().len();

    let joined = s.record_pass(track, &played_loosely(), Some(EIGHTH)).unwrap();

    assert_eq!(starts_and_lengths(&s, &joined.added), [(C4, 0, 400), (E4, QUARTER + EIGHTH, 700), (G4, BAR, 123)]);
    assert_eq!(s.done_step_ids().len(), steps_before + 1, "the pass and its snap are one undo step");
    s.undo().unwrap();
    assert_eq!(summary(s.project()), before);
}

#[test]
fn with_snap_off_a_pass_keeps_its_timing_whatever_step_is_given() {
    let (mut s, track) = keys_on_four_bars();

    let joined = s.record_pass(track, &played_loosely(), Some(EIGHTH)).unwrap();

    assert_eq!(starts_and_lengths(&s, &joined.added), [(C4, 70, 400), (E4, QUARTER + 300, 700), (G4, BAR - 100, 123)]);
}

#[test]
fn with_snap_on_but_no_step_given_a_pass_keeps_its_timing() {
    let (mut s, track) = keys_on_four_bars();
    s.set_record_snap(true);

    let joined = s.record_pass(track, &played_loosely(), None).unwrap();

    assert_eq!(starts_and_lengths(&s, &joined.added), [(C4, 70, 400), (E4, QUARTER + 300, 700), (G4, BAR - 100, 123)]);
}

#[test]
fn a_start_whose_nearest_step_is_the_project_end_goes_to_the_step_before_it() {
    let (mut s, track) = keys_on_four_bars();
    s.set_record_snap(true);

    let joined = s.record_pass(track, &[Note::new(C4, PROJECT_END - 10, 5, 90)], Some(EIGHTH)).unwrap();

    assert_eq!(starts_and_lengths(&s, &joined.added), [(C4, PROJECT_END - EIGHTH, 5)]);
}

#[test]
fn a_note_snapped_onto_a_looped_clips_repeat_is_judged_where_it_lands_and_left_out() {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Keys");
    let clip = project.add_clip(Clip::midi(BAR, vec![]));
    project.place_clip(track, clip, 0);
    project.apply(Command::LoopClip { clip, end_tick: 2 * BAR }).expect("a clip can loop into empty bars");
    let mut s = Session::new(project);
    s.set_record_snap(true);

    let joined = s.record_pass(track, &[Note::new(C4, BAR - 10, 5, 90)], Some(EIGHTH)).unwrap();

    assert!(joined.added.is_empty());
    assert_eq!(joined.left_out, LeftOut { on_repeats: 1, ..LeftOut::default() });
}

#[test]
fn turning_snap_on_is_saved_but_is_not_a_step_to_undo() {
    let mut s = new_session();
    let saved = s.save_point();
    s.mark_saved(saved);

    assert!(s.set_record_snap(true));

    assert!(s.project().record_snap());
    assert!(s.has_unsaved_changes());
    assert_eq!(s.undo().unwrap(), None, "no step to undo");
    assert!(s.project().record_snap());
    assert!(!s.set_record_snap(true), "already on: no change");
}

#[test]
fn snap_on_is_saved_with_the_project_and_comes_back() {
    let mut s = new_session();
    s.set_record_snap(true);

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["record_snap"], json!(true));
    assert!(back.record_snap());
    assert_eq!(&back, s.project());
}

#[test]
fn snap_off_is_left_out_of_the_file_so_an_old_file_opens_with_it_off() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("record_snap"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(!opened.record_snap());
    assert_eq!(opened, demo);
}

#[test]
fn the_project_facts_say_when_snap_is_on() {
    let mut s = new_session();
    assert!(!s.project().overview().contains("Snap"), "nothing said while it is off");

    s.set_record_snap(true);

    let text = s.project().overview();
    assert!(text.contains(" Snap is on: each pass recorded lands its notes' starts on the Grid step.\n"), "{text}");
}
