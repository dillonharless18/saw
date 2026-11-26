//! Project settings set in one go, as the AI does it: length, loop and tempo
//! through `Session::set_project`, and undoing exactly that step.

mod common;

use common::{BAR, C4, project_with};
use saw_core::{Command, Note, NotesWrite, ProjectSettings, Session, SettingsError};

const QUARTER: u64 = 960;

/// A session over the fixture: 4 bars at 120 bpm, looping whole, one note at bar 3.
fn session() -> Session {
    Session::new(project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0)
}

fn length(bars: u32) -> ProjectSettings {
    ProjectSettings { length_bars: Some(bars), ..ProjectSettings::default() }
}

fn looping(first_bar: u32, last_bar: u32) -> ProjectSettings {
    ProjectSettings { loop_bars: Some((first_bar, last_bar)), ..ProjectSettings::default() }
}

fn tempo(bpm: f64) -> ProjectSettings {
    ProjectSettings { tempo_bpm: Some(bpm), ..ProjectSettings::default() }
}

#[test]
fn each_setting_is_applied_and_described_as_before_and_after() {
    let mut s = session();

    assert_eq!(s.set_project(tempo(132.0)).unwrap().changes, ["Tempo 120 → 132 bpm"]);
    assert_eq!(s.project().tempo_bpm(), 132.0);

    assert_eq!(s.set_project(looping(3, 4)).unwrap().changes, ["Loop bars 1 to 4 → bars 3 to 4"]);
    assert_eq!(s.project().loop_range(), (2 * BAR, 4 * BAR));

    // The loop was not the whole project, so it stays where it is.
    assert_eq!(s.set_project(length(8)).unwrap().changes, ["Length 4 → 8 bars"]);
    assert_eq!(s.project().length_bars(), 8);
}

#[test]
fn a_loop_that_follows_a_change_of_length_is_reported_too() {
    let mut s = session();
    let change = s.set_project(length(1)).unwrap();
    assert_eq!(change.changes, ["Length 4 bars → 1 bar", "Loop bars 1 to 4 → bar 1"]);
}

#[test]
fn several_settings_in_one_call_are_one_undo_step() {
    let mut s = session();
    let settings = ProjectSettings { length_bars: Some(8), loop_bars: Some((7, 8)), tempo_bpm: Some(90.0), key: None };

    let change = s.set_project(settings).unwrap();

    // The loop is checked against the new length: bars 7 to 8 exist only after lengthening.
    assert_eq!(change.changes, ["Length 4 → 8 bars", "Loop bars 1 to 4 → bars 7 to 8", "Tempo 120 → 90 bpm"]);
    s.undo().unwrap();
    let p = s.project();
    assert_eq!((p.length_bars(), p.loop_range(), p.tempo_bpm()), (4, (0, 4 * BAR), 120.0));
    assert_eq!(s.undo().unwrap(), None, "it was a single step");
}

#[test]
fn a_bad_value_changes_nothing_at_all_and_says_what_is_allowed() {
    let mut s = session();
    let cases = [
        (
            ProjectSettings { length_bars: Some(8), tempo_bpm: Some(900.0), ..ProjectSettings::default() },
            "nothing was changed: the tempo must be 20 to 300 bpm",
        ),
        (length(0), "nothing was changed: a project must be 1 to 999 bars long (got 0)"),
        (
            looping(3, 6),
            "nothing was changed: the loop must run from one bar to the same or a later bar, within bars 1 to 4 \
             (got 3 to 6). Make the project longer in the same call if the loop should reach further.",
        ),
        (looping(3, 2), "nothing was changed: the loop must run from one bar to the same or a later bar, within bars 1 to 4 (got 3 to 2). Make the project longer in the same call if the loop should reach further."),
        (looping(0, 2), "nothing was changed: the loop must run from one bar to the same or a later bar, within bars 1 to 4 (got 0 to 2). Make the project longer in the same call if the loop should reach further."),
        (
            ProjectSettings::default(),
            "nothing was changed: give at least one of the length, the loop, the tempo and the key",
        ),
    ];
    for (settings, message) in cases {
        let error = s.set_project(settings).unwrap_err();
        assert_eq!(error.to_string(), message);
        let p = s.project();
        assert_eq!((p.length_bars(), p.loop_range(), p.tempo_bpm()), (4, (0, 4 * BAR), 120.0));
    }
    assert_eq!(s.undo().unwrap(), None, "no step was recorded");
}

#[test]
fn settings_the_project_already_has_are_not_a_change() {
    let mut s = session();
    let same = ProjectSettings { length_bars: Some(4), loop_bars: Some((1, 4)), tempo_bpm: Some(120.0), key: None };
    assert_eq!(s.set_project(same).unwrap_err(), SettingsError::AlreadySo);
    assert_eq!(
        SettingsError::AlreadySo.to_string(),
        "nothing was changed: the project already has those settings"
    );
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn a_loop_off_the_bar_lines_is_described_by_its_positions() {
    let mut s = session();
    s.edit(vec![Command::SetLoop { start_tick: QUARTER, end_tick: BAR }]).unwrap();
    let change = s.set_project(looping(2, 2)).unwrap();
    assert_eq!(change.changes, ["Loop 1.2.000 up to 2.1.000 → bar 2"]);
}

// Undoing exactly the step a change made.

#[test]
fn a_change_can_be_undone_by_name_while_it_is_the_latest_step() {
    let mut s = session();
    let change = s.set_project(tempo(90.0)).unwrap();
    assert_eq!(s.done_step_ids(), [change.step]);

    assert!(s.undo_step(change.step).unwrap());

    assert_eq!(s.project().tempo_bpm(), 120.0);
    // It is now the step a redo would bring back, under the same name.
    assert_eq!((s.done_step_ids(), s.redo_step_id()), (vec![], Some(change.step)));
    s.redo().unwrap();
    assert_eq!(s.done_step_ids(), [change.step]);
}

#[test]
fn undoing_by_name_does_nothing_once_another_step_has_been_made() {
    let mut s = session();
    let change = s.set_project(tempo(90.0)).unwrap();
    s.edit(vec![Command::SetLength { bars: 6 }]).unwrap();

    assert!(!s.undo_step(change.step).unwrap());

    assert_eq!((s.project().tempo_bpm(), s.project().length_bars()), (90.0, 6));
    // Nor once it has already been undone.
    s.undo().unwrap();
    s.undo().unwrap();
    assert!(!s.undo_step(change.step).unwrap());
}

#[test]
fn every_step_has_its_own_name() {
    let mut s = session();
    let first = s.set_project(tempo(90.0)).unwrap().step;
    let second = s.set_project(tempo(100.0)).unwrap().step;
    assert_ne!(first, second);
    s.edit(vec![Command::SetLength { bars: 6 }]).unwrap();
    // The steps in effect, oldest first.
    let done = s.done_step_ids();
    assert_eq!(done[..2], [first, second]);
    assert!(![first, second].contains(&done[2]));
}

// What becomes of a proposal that is open when the settings change.

const BAR_3: &str = "3.1.000 C4 1/4 v100\n3.2.000 E4 1/4 v100";

#[test]
fn a_change_of_loop_or_tempo_keeps_an_open_proposal() {
    let mut s = session();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    let settings = ProjectSettings { loop_bars: Some((3, 3)), tempo_bpm: Some(90.0), ..ProjectSettings::default() };

    let change = s.set_project(settings).unwrap();

    assert!(!change.proposal_discarded);
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn a_change_of_length_keeps_an_open_proposal_that_still_fits() {
    let mut s = session();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;

    // Longer, and shorter but still covering bar 3.
    assert!(!s.set_project(length(8)).unwrap().proposal_discarded);
    assert!(!s.set_project(length(3)).unwrap().proposal_discarded);

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    assert!(s.accept(id).unwrap().is_some(), "and it can still be accepted");
}

#[test]
fn a_change_of_length_discards_an_open_proposal_that_reaches_past_the_new_end() {
    let mut s = session();
    s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap();

    let change = s.set_project(length(2)).unwrap();

    assert!(change.proposal_discarded);
    assert!(s.proposal().is_none());
}

#[test]
fn a_refused_change_leaves_an_open_proposal_alone() {
    let mut s = session();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    s.set_project(length(0)).unwrap_err();
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn undoing_and_redoing_a_change_of_length_keeps_a_proposal_that_still_fits() {
    let mut s = session();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    let change = s.set_project(length(8)).unwrap();

    assert!(s.undo_step(change.step).unwrap());
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    s.redo().unwrap();
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn undoing_a_change_of_length_discards_a_proposal_written_in_the_bars_that_go() {
    let mut s = session();
    let change = s.set_project(length(8)).unwrap();
    s.edit(vec![Command::AddNote { track: saw_core::TrackId(s.project().tracks()[0].id.0), pitch: C4, start_tick: 6 * BAR, duration_ticks: QUARTER, velocity: 100 }]).unwrap();
    s.undo().unwrap();
    s.write_notes(NotesWrite::new("Synth", 7, 7, "7.1.000 C4 1/4 v100")).unwrap();

    assert!(s.undo_step(change.step).unwrap());

    assert!(s.proposal().is_none());
}

#[test]
fn a_change_of_length_by_hand_treats_an_open_proposal_the_same_way() {
    let mut s = session();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id;
    s.edit(vec![Command::SetLength { bars: 6 }]).unwrap();
    assert_eq!(s.proposal().map(|p| p.id), Some(id), "it still fits");
    s.edit(vec![Command::SetLength { bars: 2 }]).unwrap();
    assert!(s.proposal().is_none(), "bar 3 is gone");
}

#[test]
fn a_change_that_only_makes_room_to_write_says_so() {
    // The fixture's clip ends at bar 4; a second, shorter track makes "4 bars" worth applying again.
    let (mut project, _) = project_with(Vec::new());
    let clip = project.add_clip(saw_core::Clip::midi(BAR, Vec::new()));
    let track = project.add_track("Bass");
    project.place_clip(track, clip, 0);
    let mut s = Session::new(project);

    let change = s.set_project(length(4)).unwrap();

    assert_eq!(change.changes, ["Room made to write up to the end of the project"]);
}

#[test]
fn a_length_out_of_range_is_refused_as_a_length_even_beside_a_loop() {
    let mut s = session();
    let refused = s.set_project(ProjectSettings { length_bars: Some(0), loop_bars: Some((1, 2)), ..ProjectSettings::default() }).unwrap_err();
    assert_eq!(refused.to_string(), "nothing was changed: a project must be 1 to 999 bars long (got 0)");
}

#[test]
fn a_bad_loop_is_said_before_a_bad_tempo() {
    let mut s = session();
    let refused = s.set_project(ProjectSettings { tempo_bpm: Some(900.0), ..looping(3, 6) }).unwrap_err();
    assert_eq!(refused, SettingsError::BadLoopBars { first: 3, last: 6, length_bars: 4 });
}

#[test]
fn a_value_the_project_refuses_is_said_before_settings_it_already_has() {
    let mut s = session();
    let refused = s.set_project(ProjectSettings { tempo_bpm: Some(900.0), ..length(4) }).unwrap_err();
    assert_eq!(refused.to_string(), "nothing was changed: the tempo must be 20 to 300 bpm");
}

#[test]
fn a_loop_is_judged_against_the_length_set_in_the_same_call() {
    let mut s = session();
    let lengthened = ProjectSettings { length_bars: Some(8), ..looping(7, 8) };

    s.set_project(lengthened).unwrap();

    assert_eq!(s.project().loop_range(), (6 * BAR, 8 * BAR));
}
