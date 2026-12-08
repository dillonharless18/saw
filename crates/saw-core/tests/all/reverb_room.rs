use crate::common;

use common::{C4, QUARTER, project_with};
use saw_core::{Command, CommandError, HandStep, LiveSetting, Note, NotesWrite, Project, ProjectSettings, REVERB_AT_REST, ReverbPart, Session, SettingsError};

const BAR_3: &str = "3.1.000 C4 1/4 v100";
const EIGHTY: u8 = 80;
const THIRTY: u8 = 30;
const PARTS: [ReverbPart; 2] = [ReverbPart::Size, ReverbPart::Mix];

fn session() -> Session {
    Session::new(project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0)
}

fn reverb(part: ReverbPart, percent: u8) -> Command {
    Command::SetReverb { part, percent }
}

fn live(part: ReverbPart, percent: u8) -> LiveSetting {
    LiveSetting::Reverb { part, percent }
}

fn with_a_proposal_open(s: &mut Session) -> u32 {
    s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3)).unwrap().id
}

fn reverb_asked(size: Option<u8>, mix: Option<u8>) -> ProjectSettings {
    ProjectSettings { reverb_size: size, reverb_mix: mix, ..ProjectSettings::default() }
}

#[test]
fn a_new_project_and_the_demo_start_at_size_50_and_mix_50() {
    assert_eq!(REVERB_AT_REST, 50);
    for part in PARTS {
        assert_eq!(session().project().reverb(part), REVERB_AT_REST);
        assert_eq!(Project::demo().reverb(part), REVERB_AT_REST);
    }
}

#[test]
fn setting_the_size_or_the_mix_is_an_undo_step_that_redo_puts_back() {
    for part in PARTS {
        let mut s = session();

        s.edit(vec![reverb(part, EIGHTY)]).unwrap();
        assert_eq!(s.project().reverb(part), EIGHTY);
        assert_eq!(s.done_step_ids().len(), 1);

        s.undo().unwrap();
        assert_eq!(s.project().reverb(part), REVERB_AT_REST);
        s.redo().unwrap();
        assert_eq!(s.project().reverb(part), EIGHTY);
    }
}

#[test]
fn the_size_and_the_mix_are_set_apart() {
    let mut s = session();

    s.edit(vec![reverb(ReverbPart::Size, EIGHTY)]).unwrap();

    assert_eq!(s.project().reverb(ReverbPart::Mix), REVERB_AT_REST);
}

#[test]
fn a_size_or_a_mix_above_100_is_refused_and_changes_nothing() {
    for part in PARTS {
        let mut s = session();

        assert_eq!(s.edit(vec![reverb(part, 101)]), Err(CommandError::BadReverb { part }));
        assert_eq!(s.project().reverb(part), REVERB_AT_REST);
        assert!(s.done_step_ids().is_empty());
    }
    assert_eq!(
        CommandError::BadReverb { part: ReverbPart::Size }.to_string(),
        "the reverb's size is from 0 (a small room) to 100 (a large hall)"
    );
    assert_eq!(
        CommandError::BadReverb { part: ReverbPart::Mix }.to_string(),
        "the reverb's mix is from 0 (none of it heard) to 100 (as loud as it goes)"
    );
}

#[test]
fn setting_it_to_what_it_already_is_makes_no_step() {
    let mut s = session();

    s.edit(vec![reverb(ReverbPart::Size, REVERB_AT_REST)]).unwrap();

    assert!(s.done_step_ids().is_empty());
}

#[test]
fn an_open_proposal_stays_open_when_the_reverb_is_set_by_hand_and_is_not_asked_about() {
    for part in PARTS {
        let mut s = session();
        let id = with_a_proposal_open(&mut s);

        assert!(!s.would_set_aside(&HandStep::Edit(vec![reverb(part, EIGHTY)])));
        s.edit(vec![reverb(part, EIGHTY)]).unwrap();
        assert_eq!(s.proposal().map(|p| p.id), Some(id));

        s.drag(live(part, THIRTY)).unwrap();
        s.end_drag();
        assert_eq!(s.proposal().map(|p| p.id), Some(id), "after a drag too");
    }
}

#[test]
fn a_drag_of_either_slider_is_one_undo_step_back_to_where_it_started() {
    for part in PARTS {
        let mut s = session();

        for percent in [60, 75, EIGHTY] {
            s.drag(live(part, percent)).unwrap();
            assert_eq!(s.project().reverb(part), percent, "heard at once");
        }
        assert!(s.done_step_ids().is_empty(), "not a step while dragging");
        s.end_drag();

        assert_eq!(s.done_step_ids().len(), 1);
        s.undo().unwrap();
        assert_eq!(s.project().reverb(part), REVERB_AT_REST);
        s.redo().unwrap();
        assert_eq!(s.project().reverb(part), EIGHTY);
    }
}

#[test]
fn a_live_value_above_100_is_refused_and_the_drag_goes_on() {
    let mut s = session();
    s.drag(live(ReverbPart::Mix, THIRTY)).unwrap();

    assert_eq!(s.drag(live(ReverbPart::Mix, 101)), Err(CommandError::BadReverb { part: ReverbPart::Mix }));
    assert_eq!(s.project().reverb(ReverbPart::Mix), THIRTY);
    s.end_drag();
    s.undo().unwrap();
    assert_eq!(s.project().reverb(ReverbPart::Mix), REVERB_AT_REST);
}

#[test]
fn a_mix_drag_after_a_size_drag_ends_the_size_drag_so_each_is_its_own_step() {
    let mut s = session();

    s.drag(live(ReverbPart::Size, EIGHTY)).unwrap();
    s.drag(live(ReverbPart::Mix, THIRTY)).unwrap();
    s.end_drag();

    assert_eq!(s.done_step_ids().len(), 2);
    s.undo().unwrap();
    assert_eq!((s.project().reverb(ReverbPart::Size), s.project().reverb(ReverbPart::Mix)), (EIGHTY, REVERB_AT_REST));
    s.undo().unwrap();
    assert_eq!(s.project().reverb(ReverbPart::Size), REVERB_AT_REST);
}

#[test]
fn set_project_sets_the_size_alone_and_its_card_says_so() {
    let mut s = session();

    let change = s.set_project(reverb_asked(Some(EIGHTY), None)).unwrap();

    assert_eq!(change.changes, vec!["Reverb size 50 → 80".to_string()]);
    assert_eq!(s.project().reverb(ReverbPart::Mix), REVERB_AT_REST);
}

#[test]
fn set_project_sets_the_master_the_size_and_the_mix_in_one_step() {
    let mut s = session();

    let change = s
        .set_project(ProjectSettings { master_volume: Some(70), ..reverb_asked(Some(EIGHTY), Some(THIRTY)) })
        .unwrap();

    assert_eq!(
        change.changes,
        vec!["Master volume 100% → 70%".to_string(), "Reverb size 50 → 80".to_string(), "Reverb mix 50 → 30".to_string()]
    );
    assert_eq!(s.done_step_ids(), vec![change.step]);
    s.undo().unwrap();
    let p = s.project();
    assert_eq!((p.master_volume(), p.reverb(ReverbPart::Size), p.reverb(ReverbPart::Mix)), (100, REVERB_AT_REST, REVERB_AT_REST));
}

#[test]
fn set_project_refuses_a_size_above_100_with_the_reason_and_changes_nothing() {
    let mut s = session();

    let refused = s.set_project(ProjectSettings { tempo_bpm: Some(96.0), ..reverb_asked(Some(150), None) }).unwrap_err();

    assert_eq!(refused, SettingsError::Refused(CommandError::BadReverb { part: ReverbPart::Size }));
    assert!(refused.to_string().contains("a large hall"), "{refused}");
    assert!(s.done_step_ids().is_empty());
    assert_eq!(s.project().tempo_bpm(), 120.0);
}

#[test]
fn set_project_keeps_an_open_proposal_open_when_it_sets_the_reverb() {
    let mut s = session();
    let id = with_a_proposal_open(&mut s);

    let change = s.set_project(reverb_asked(Some(EIGHTY), Some(THIRTY))).unwrap();

    assert_eq!(change.proposal_set_aside, None);
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn claude_is_told_the_reverbs_size_and_mix_only_when_they_are_not_at_50() {
    let mut s = session();
    assert!(!s.project().overview().contains("Reverb"));

    s.edit(vec![reverb(ReverbPart::Size, EIGHTY)]).unwrap();
    assert!(s.project().overview().contains(" Reverb size 80.\n"), "{}", s.project().overview());
    assert!(!s.project().overview().contains("Reverb mix"));

    s.edit(vec![reverb(ReverbPart::Mix, THIRTY), Command::SetMasterVolume { percent: 70 }]).unwrap();
    assert!(s.project().overview().contains(" Master volume 70%. Reverb size 80. Reverb mix 30.\n"), "{}", s.project().overview());
}
