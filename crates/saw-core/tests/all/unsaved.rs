use saw_core::{Command, Lyric, NotesWrite, Project, ProjectSettings, Session, TimeSignature};

fn session() -> Session {
    Session::new(Project::empty_with_track_named("Synth", TimeSignature::new(4, 4)))
}

fn add_a_quarter_note_by_hand(s: &mut Session, start_tick: u64) {
    let track = s.project().tracks()[0].id;
    s.edit(vec![Command::AddNote { track, pitch: 60, start_tick, duration_ticks: 960, velocity: 100, lyric: Lyric::NONE }]).unwrap();
}

fn save_as_the_app_does(s: &mut Session) {
    let point_noted_before_writing = s.save_point();
    s.mark_saved(point_noted_before_writing);
}

#[test]
fn a_project_just_made_or_opened_has_nothing_unsaved() {
    assert!(!session().has_unsaved_changes());
    assert!(!Session::new(Project::demo()).has_unsaved_changes());
}

#[test]
fn an_edit_makes_it_unsaved_and_saving_clears_that() {
    let mut s = session();
    add_a_quarter_note_by_hand(&mut s, 0);
    assert!(s.has_unsaved_changes());
    save_as_the_app_does(&mut s);
    assert!(!s.has_unsaved_changes());
}

#[test]
fn undoing_back_to_the_saved_state_clears_it_and_redoing_past_it_sets_it_again() {
    let mut s = session();
    add_a_quarter_note_by_hand(&mut s, 0);
    save_as_the_app_does(&mut s);
    add_a_quarter_note_by_hand(&mut s, 960);
    assert!(s.has_unsaved_changes());

    s.undo().unwrap();
    assert!(!s.has_unsaved_changes());
    s.undo().unwrap();
    assert!(s.has_unsaved_changes(), "one step behind what was saved");
    s.redo().unwrap();
    assert!(!s.has_unsaved_changes());
    s.redo().unwrap();
    assert!(s.has_unsaved_changes());
}

#[test]
fn undoing_everything_in_a_never_saved_project_leaves_nothing_unsaved() {
    let mut s = session();
    add_a_quarter_note_by_hand(&mut s, 0);
    s.undo().unwrap();
    assert!(!s.has_unsaved_changes());
}

#[test]
fn a_different_edit_after_undoing_past_the_save_is_unsaved_for_good() {
    let mut s = session();
    add_a_quarter_note_by_hand(&mut s, 0);
    save_as_the_app_does(&mut s);
    s.undo().unwrap();
    add_a_quarter_note_by_hand(&mut s, 1_920);
    assert!(s.has_unsaved_changes(), "a new step, not the saved one: the saved state can no longer be reached");
    s.undo().unwrap();
    assert!(s.has_unsaved_changes());
}

#[test]
fn an_edit_made_while_the_save_was_being_written_stays_unsaved() {
    let mut s = session();
    add_a_quarter_note_by_hand(&mut s, 0);
    let point = s.save_point();
    add_a_quarter_note_by_hand(&mut s, 960);
    s.mark_saved(point);
    assert!(s.has_unsaved_changes());
    s.undo().unwrap();
    assert!(!s.has_unsaved_changes());
}

#[test]
fn settings_and_accepted_proposals_count_but_an_open_proposal_does_not() {
    let mut s = session();
    let id = s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C4 1/4 v100")).unwrap().id;
    assert!(!s.has_unsaved_changes(), "a proposal is not part of the project");
    s.accept(id).unwrap();
    assert!(s.has_unsaved_changes());
    save_as_the_app_does(&mut s);

    s.set_project(ProjectSettings { length_bars: Some(8), ..ProjectSettings::default() }).unwrap();
    assert!(s.has_unsaved_changes());
}

#[test]
fn an_edit_that_changes_nothing_leaves_it_saved() {
    let mut s = session();
    s.edit(vec![Command::SetTempo { bpm: s.project().tempo_bpm() }]).unwrap();
    assert!(!s.has_unsaved_changes());
}
