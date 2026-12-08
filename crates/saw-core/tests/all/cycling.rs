use crate::common;

use common::{BAR, C4, QUARTER, new_session, project_with, saved_json};
use saw_core::{Command, CycleAsked, Cycling, Note, NotesWrite, Project, ProjectSettings, Session};
use serde_json::json;

fn cycle_off() -> Command {
    Command::SetCycling { cycling: Cycling::Off }
}

fn cycling(on_or_off: Cycling) -> ProjectSettings {
    ProjectSettings { cycling: Some(on_or_off), ..ProjectSettings::default() }
}

fn four_bars_with_c4_in_bar_1() -> Session {
    Session::new(project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0)
}

#[test]
fn a_new_project_cycles() {
    assert_eq!(new_session().project().cycling(), Cycling::On);
}

#[test]
fn turning_the_cycle_off_is_an_undo_step_that_undo_and_redo_flip() {
    let mut s = new_session();

    s.edit(vec![cycle_off()]).unwrap();
    assert_eq!(s.project().cycling(), Cycling::Off);

    s.undo().unwrap();
    assert_eq!(s.project().cycling(), Cycling::On);

    s.redo().unwrap();
    assert_eq!(s.project().cycling(), Cycling::Off);
}

#[test]
fn turning_the_cycle_off_when_it_is_off_already_is_no_step() {
    let mut s = new_session();
    s.edit(vec![cycle_off()]).unwrap();

    s.edit(vec![cycle_off()]).unwrap();
    s.undo().unwrap();

    assert_eq!(s.project().cycling(), Cycling::On, "the one step was the first");
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn the_cycle_off_is_saved_and_comes_back() {
    let mut s = new_session();
    s.edit(vec![cycle_off()]).unwrap();

    let back = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(saved_json(s.project())["cycle_on"], json!(false));
    assert_eq!(back.cycling(), Cycling::Off);
    assert_eq!(&back, s.project());
}

#[test]
fn the_cycle_on_is_left_out_of_the_file_so_a_file_without_it_opens_cycling() {
    let demo = Project::demo();
    let file = saved_json(&demo);
    assert_eq!(file.get("cycle_on"), None);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.cycling(), Cycling::On);
    assert_eq!(opened, demo);
}

#[test]
fn a_file_whose_cycle_is_not_on_or_off_does_not_open() {
    let mut file = saved_json(&Project::demo());
    file["cycle_on"] = json!("sometimes");

    assert!(Project::from_file_text(&file.to_string()).is_err());
}

#[test]
fn turning_the_cycle_off_with_a_proposal_open_keeps_the_proposal() {
    let mut s = four_bars_with_c4_in_bar_1();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 E4 1/4 v100")).unwrap().id;

    s.edit(vec![cycle_off()]).unwrap();

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    assert_eq!(s.project().cycling(), Cycling::Off);
}

#[test]
fn set_project_turns_the_cycle_off_and_on_and_says_so() {
    let mut s = four_bars_with_c4_in_bar_1();

    assert_eq!(s.set_project(cycling(Cycling::Off)).unwrap().changes, ["Cycle on → off"]);
    assert_eq!(s.project().cycling(), Cycling::Off);

    assert_eq!(s.set_project(cycling(Cycling::On)).unwrap().changes, ["Cycle off → on"]);
    assert_eq!(s.project().cycling(), Cycling::On);
}

#[test]
fn set_project_turns_the_cycle_off_with_its_bars_in_one_undo_step() {
    let mut s = four_bars_with_c4_in_bar_1();
    let settings = ProjectSettings { cycle: Some(CycleAsked::bars(2, 3)), cycling: Some(Cycling::Off), ..ProjectSettings::default() };

    let change = s.set_project(settings).unwrap();

    assert_eq!(change.changes, ["Cycle bars 1 to 4 → bars 2 to 3", "Cycle on → off"]);
    s.undo().unwrap();
    assert_eq!((s.project().loop_range(), s.project().cycling()), ((0, 4 * BAR), Cycling::On));
    assert_eq!(s.undo().unwrap(), None, "it was a single step");
}

#[test]
fn set_project_turning_the_cycle_off_keeps_an_open_proposal() {
    let mut s = four_bars_with_c4_in_bar_1();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 E4 1/4 v100")).unwrap().id;

    let change = s.set_project(cycling(Cycling::Off)).unwrap();

    assert_eq!(change.proposal_set_aside, None);
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn the_project_facts_say_when_the_cycle_is_off_and_that_play_runs_to_the_end() {
    let mut s = four_bars_with_c4_in_bar_1();
    assert!(!s.project().overview().contains("turned off"));

    s.edit(vec![cycle_off()]).unwrap();

    let text = s.project().overview();
    assert!(
        text.contains("Cycle: 1.1.000 up to 5.1.000, turned off, so play runs from the playhead to the end of the project."),
        "{text}"
    );
}

fn set_cycle(start_tick: u64, end_tick: u64) -> Command {
    Command::SetLoop { start_tick, end_tick }
}

fn four_bars_cycle_off() -> Session {
    let mut s = four_bars_with_c4_in_bar_1();
    s.edit(vec![cycle_off()]).unwrap();
    s
}

#[test]
fn setting_the_cycles_range_with_the_cycle_off_turns_it_on_and_one_undo_restores_both() {
    let mut s = four_bars_cycle_off();

    s.edit(vec![set_cycle(BAR, 3 * BAR)]).unwrap();
    assert_eq!((s.project().loop_range(), s.project().cycling()), ((BAR, 3 * BAR), Cycling::On));

    s.undo().unwrap();
    assert_eq!((s.project().loop_range(), s.project().cycling()), ((0, 4 * BAR), Cycling::Off));
}

#[test]
fn setting_the_range_already_set_with_the_cycle_off_still_turns_it_on() {
    let mut s = four_bars_cycle_off();

    s.edit(vec![set_cycle(0, 4 * BAR)]).unwrap();

    assert_eq!(s.project().cycling(), Cycling::On);
}

#[test]
fn setting_the_range_and_turning_the_cycle_off_in_one_edit_leaves_it_off() {
    let mut s = four_bars_with_c4_in_bar_1();

    s.edit(vec![set_cycle(BAR, 3 * BAR), cycle_off()]).unwrap();

    assert_eq!(s.project().cycling(), Cycling::Off);
}

#[test]
fn setting_the_range_with_the_cycle_on_adds_no_cycle_switch_to_the_step() {
    let mut s = four_bars_with_c4_in_bar_1();

    s.edit(vec![set_cycle(BAR, 3 * BAR)]).unwrap();
    s.edit(vec![cycle_off()]).unwrap();
    s.undo().unwrap();
    s.undo().unwrap();

    assert_eq!((s.project().loop_range(), s.project().cycling()), ((0, 4 * BAR), Cycling::On));
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn set_project_giving_the_cycles_bars_turns_the_cycle_on_and_says_so() {
    let mut s = four_bars_cycle_off();
    let settings = ProjectSettings { cycle: Some(CycleAsked::bars(2, 3)), ..ProjectSettings::default() };

    let change = s.set_project(settings).unwrap();

    assert_eq!(change.changes, ["Cycle bars 1 to 4 → bars 2 to 3", "Cycle off → on"]);
    s.undo().unwrap();
    assert_eq!((s.project().loop_range(), s.project().cycling()), ((0, 4 * BAR), Cycling::Off));
}

#[test]
fn set_project_giving_the_cycles_beats_turns_the_cycle_on() {
    let mut s = four_bars_cycle_off();
    let cycle = CycleAsked { start_beat: Some(2), end_beat: Some(3), ..CycleAsked::bars(2, 2) };

    s.set_project(ProjectSettings { cycle: Some(cycle), ..ProjectSettings::default() }).unwrap();

    assert_eq!((s.project().loop_range(), s.project().cycling()), ((BAR + QUARTER, BAR + 3 * QUARTER), Cycling::On));
}

#[test]
fn set_project_giving_the_cycles_bars_with_the_cycle_off_keeps_it_off() {
    let mut s = four_bars_cycle_off();
    let settings = ProjectSettings { cycle: Some(CycleAsked::bars(2, 3)), cycling: Some(Cycling::Off), ..ProjectSettings::default() };

    let change = s.set_project(settings).unwrap();

    assert_eq!(change.changes, ["Cycle bars 1 to 4 → bars 2 to 3"]);
    assert_eq!(s.project().cycling(), Cycling::Off);
}

#[test]
fn setting_the_range_with_the_cycle_off_keeps_an_open_proposal() {
    let mut s = four_bars_cycle_off();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 E4 1/4 v100")).unwrap().id;

    s.edit(vec![set_cycle(BAR, 3 * BAR)]).unwrap();

    assert_eq!(s.project().cycling(), Cycling::On);
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}
