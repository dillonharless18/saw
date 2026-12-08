use crate::common;

use common::{C4, QUARTER, project_with};
use saw_core::{Command, CommandError, HandStep, LiveSetting, MASTER_AT_REST, Note, NotesWrite, Project, ProjectSettings, Session, SettingsError};

const BAR_3: &str = "3.1.000 C4 1/4 v100";
const SEVENTY: u8 = 70;
const HALF: u8 = 50;

fn session() -> Session {
    Session::new(project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0)
}

fn master(percent: u8) -> Command {
    Command::SetMasterVolume { percent }
}

fn with_a_proposal_open(s: &mut Session) -> u32 {
    s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id
}

fn master_asked(percent: u8) -> ProjectSettings {
    ProjectSettings { master_volume: Some(percent), ..ProjectSettings::default() }
}

#[test]
fn a_new_project_and_the_demo_play_the_master_as_written() {
    assert_eq!(MASTER_AT_REST, 100);
    assert_eq!(session().project().master_volume(), MASTER_AT_REST);
    assert_eq!(Project::demo().master_volume(), MASTER_AT_REST);
    assert_eq!(session().project().master_level(), 1.0);
}

#[test]
fn the_masters_level_rises_with_the_square_of_its_position_as_a_track_faders_does() {
    let mut s = session();
    s.edit(vec![master(HALF)]).unwrap();

    assert_eq!(s.project().master_level(), 0.25);
    s.edit(vec![master(0)]).unwrap();
    assert_eq!(s.project().master_level(), 0.0);
}

#[test]
fn setting_the_master_volume_is_an_undo_step_that_redo_puts_back() {
    let mut s = session();

    s.edit(vec![master(SEVENTY)]).unwrap();
    assert_eq!(s.project().master_volume(), SEVENTY);
    assert_eq!(s.done_step_ids().len(), 1);

    s.undo().unwrap();
    assert_eq!(s.project().master_volume(), MASTER_AT_REST);
    s.redo().unwrap();
    assert_eq!(s.project().master_volume(), SEVENTY);
}

#[test]
fn a_master_volume_above_100_is_refused_and_changes_nothing() {
    let mut s = session();

    assert_eq!(s.edit(vec![master(101)]), Err(CommandError::BadMasterVolume));
    assert_eq!(s.project().master_volume(), MASTER_AT_REST);
    assert!(s.done_step_ids().is_empty());
    assert_eq!(
        CommandError::BadMasterVolume.to_string(),
        "the master volume is from 0 (silent) to 100 (as written): it turns the whole song down and cannot make it louder"
    );
}

#[test]
fn setting_it_to_what_it_already_is_makes_no_step() {
    let mut s = session();

    s.edit(vec![master(MASTER_AT_REST)]).unwrap();

    assert!(s.done_step_ids().is_empty());
}

#[test]
fn an_open_proposal_stays_open_when_the_master_volume_is_set_by_hand_and_is_not_asked_about() {
    let mut s = session();
    let id = with_a_proposal_open(&mut s);

    assert!(!s.would_set_aside(&HandStep::Edit(vec![master(SEVENTY)])));
    s.edit(vec![master(SEVENTY)]).unwrap();
    assert_eq!(s.proposal().map(|p| p.id), Some(id));

    s.drag(LiveSetting::MasterVolume { percent: HALF }).unwrap();
    s.end_drag();
    assert_eq!(s.proposal().map(|p| p.id), Some(id), "after a drag too");
}

#[test]
fn a_drag_of_the_master_fader_is_one_undo_step_back_to_where_it_started() {
    let mut s = session();

    for percent in [90, 70, 40] {
        s.drag(LiveSetting::MasterVolume { percent }).unwrap();
        assert_eq!(s.project().master_volume(), percent, "heard at once");
    }
    assert!(s.done_step_ids().is_empty(), "not a step while dragging");
    s.end_drag();

    assert_eq!(s.done_step_ids().len(), 1);
    s.undo().unwrap();
    assert_eq!(s.project().master_volume(), MASTER_AT_REST);
    s.redo().unwrap();
    assert_eq!(s.project().master_volume(), 40);
}

#[test]
fn a_live_master_value_above_100_is_refused_and_the_drag_goes_on() {
    let mut s = session();
    s.drag(LiveSetting::MasterVolume { percent: SEVENTY }).unwrap();

    assert_eq!(s.drag(LiveSetting::MasterVolume { percent: 101 }), Err(CommandError::BadMasterVolume));
    assert_eq!(s.project().master_volume(), SEVENTY);
    s.end_drag();
    s.undo().unwrap();
    assert_eq!(s.project().master_volume(), MASTER_AT_REST);
}

#[test]
fn a_master_drag_after_a_tempo_drag_ends_the_tempo_drag_so_each_is_its_own_step() {
    let mut s = session();
    let tempo_at_start = s.project().tempo_bpm();

    s.drag(LiveSetting::Tempo { bpm: 90.0 }).unwrap();
    s.drag(LiveSetting::MasterVolume { percent: SEVENTY }).unwrap();
    s.end_drag();

    assert_eq!(s.done_step_ids().len(), 2);
    s.undo().unwrap();
    assert_eq!((s.project().tempo_bpm(), s.project().master_volume()), (90.0, MASTER_AT_REST));
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), tempo_at_start);
}

#[test]
fn set_project_sets_the_master_volume_in_its_one_step_and_its_card_says_so() {
    let mut s = session();

    let change = s.set_project(ProjectSettings { tempo_bpm: Some(96.0), ..master_asked(SEVENTY) }).unwrap();

    assert_eq!(change.changes, vec!["Tempo 120 → 96 bpm".to_string(), "Master volume 100% → 70%".to_string()]);
    assert_eq!(s.done_step_ids(), vec![change.step]);
    s.undo().unwrap();
    assert_eq!((s.project().tempo_bpm(), s.project().master_volume()), (120.0, MASTER_AT_REST));
}

#[test]
fn set_project_with_only_the_master_volume_asks_for_something() {
    let mut s = session();

    let change = s.set_project(master_asked(0)).unwrap();

    assert_eq!(change.changes, vec!["Master volume 100% → 0%".to_string()]);
}

#[test]
fn set_project_refuses_a_master_volume_above_100_with_the_reason() {
    let mut s = session();

    let refused = s.set_project(master_asked(120)).unwrap_err();

    assert_eq!(refused, SettingsError::Refused(CommandError::BadMasterVolume));
    assert!(refused.to_string().contains("cannot make it louder"), "{refused}");
    assert!(s.done_step_ids().is_empty());
}

#[test]
fn set_project_keeps_an_open_proposal_open_when_it_sets_the_master_volume() {
    let mut s = session();
    let id = with_a_proposal_open(&mut s);

    let change = s.set_project(master_asked(SEVENTY)).unwrap();

    assert_eq!(change.proposal_set_aside, None);
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn claude_is_told_the_master_volume_only_when_it_is_turned_down() {
    let mut s = session();
    assert!(!s.project().overview().contains("Master volume"));

    s.edit(vec![master(SEVENTY)]).unwrap();

    assert!(s.project().overview().contains(" Master volume 70%.\n"), "{}", s.project().overview());
}
