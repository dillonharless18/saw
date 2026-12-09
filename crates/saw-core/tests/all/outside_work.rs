use crate::common;

use common::{BAR, C4, E4, QUARTER, project_with};
use saw_core::{MixChange, Note, NotesWrite, OutsideWork, ProjectSettings, Session, SteppedChange};

const CURSOR: &str = "Cursor";

fn synth() -> Session {
    let (p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, BAR, QUARTER, 100)]);
    Session::new(p)
}

const ONE_NOTE_IN_BAR: [&str; 4] = ["", "1.1.000 C3 1/4 v100", "2.1.000 C3 1/4 v100", "3.1.000 C3 1/4 v100"];

fn one_note_in_bar(bar: u32) -> NotesWrite<'static> {
    NotesWrite::new("Synth", bar, bar, ONE_NOTE_IN_BAR[bar as usize])
}

fn worked(s: &mut Session, app: &str, work: impl FnOnce(&mut Session)) -> OutsideWork {
    let mark = s.work_mark();
    work(s);
    s.outside_work_since(&mark, app)
}

fn nothing_by(app: &str) -> OutsideWork {
    OutsideWork { app: app.to_string(), proposal: None, brought_back_from: None, settings: vec![], mixed: vec![] }
}

#[test]
fn a_proposal_an_app_opens_is_its_work() {
    let mut s = synth();

    let work = worked(&mut s, CURSOR, |s| {
        s.outside_agent(CURSOR).write_notes(one_note_in_bar(1)).unwrap();
    });

    assert_eq!(work, OutsideWork { proposal: Some(1), ..nothing_by(CURSOR) });
}

#[test]
fn a_proposal_an_app_joins_is_no_new_proposal() {
    let mut s = synth();
    s.outside_agent(CURSOR).write_notes(one_note_in_bar(1)).unwrap();

    let work = worked(&mut s, CURSOR, |s| {
        s.outside_agent(CURSOR).write_notes(one_note_in_bar(2)).unwrap();
    });

    assert_eq!(work, nothing_by(CURSOR));
}

#[test]
fn an_apps_proposal_that_takes_over_from_saws_assistants_is_new() {
    let mut s = synth();
    s.write_notes(one_note_in_bar(1)).unwrap();

    let work = worked(&mut s, CURSOR, |s| {
        s.outside_agent(CURSOR).write_notes(one_note_in_bar(2)).unwrap();
    });

    assert_eq!(work.proposal, Some(2));
}

#[test]
fn an_apps_stepped_changes_and_mix_are_its_work() {
    let mut s = synth();

    let work = worked(&mut s, CURSOR, |s| {
        let mut agent = s.outside_agent(CURSOR);
        agent.set_project(ProjectSettings { tempo_bpm: Some(90.0), ..ProjectSettings::default() }).unwrap();
        agent.mix_track(MixChange { track: "Synth", muted: Some(true), soloed: None, volume_percent: None }).unwrap();
    });

    let stepped = s.done_step_ids()[0];
    assert_eq!(work.settings, [SteppedChange { step: stepped, changes: vec!["Tempo 120 → 90 bpm".to_string()] }]);
    assert_eq!(work.mixed, ["Muted \"Synth\""]);
}

#[test]
fn changes_made_before_the_mark_are_not_the_work() {
    let mut s = synth();
    s.outside_agent(CURSOR).set_project(ProjectSettings { tempo_bpm: Some(90.0), ..ProjectSettings::default() }).unwrap();

    let work = worked(&mut s, CURSOR, |_| {});

    assert_eq!(work, nothing_by(CURSOR));
}
