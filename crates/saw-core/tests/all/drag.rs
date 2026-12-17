use crate::common;

use common::{C4, FIXTURE_CLIP_START, QUARTER, project_with};
use saw_core::{Command, Key, KeyChange, LiveSetting, Lyric, Note, NotesWrite, PluginRef, ProjectSettings, Session, StripKey};

const AT_START_BPM: f64 = 120.0;
const BAR_3: &str = "3.1.000 C4 1/4 v100";

fn c_major() -> Key {
    Key::new(0, "major").expect("C major is a key")
}

fn saved_session_at_120_bpm_with_c4_in_bar_3() -> Session {
    let mut s = Session::new(project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0);
    save_as_the_app_does(&mut s);
    s
}

fn tempo(bpm: f64) -> Vec<Command> {
    vec![Command::SetTempo { bpm }]
}

fn drag_tempo_through(s: &mut Session, bpms: &[f64]) {
    for &bpm in bpms {
        s.drag(LiveSetting::Tempo { bpm }).unwrap();
    }
}

fn save_as_the_app_does(s: &mut Session) {
    let point_noted_before_writing = s.save_point();
    s.mark_saved(point_noted_before_writing);
}

fn a_note_added_by_hand_on_beat_2_of_bar_3(s: &Session) -> Vec<Command> {
    let track = s.project().tracks()[0].id;
    let start_tick = FIXTURE_CLIP_START + QUARTER;
    vec![Command::AddNote { track, pitch: C4, start_tick, duration_ticks: QUARTER, velocity: 100, lyric: Lyric::NONE }]
}

#[test]
fn each_live_change_is_heard_at_once_and_is_outside_the_undo_history() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();

    drag_tempo_through(&mut s, &[125.0, 131.0]);

    assert_eq!(s.project().tempo_bpm(), 131.0);
    assert!(s.done_step_ids().is_empty());
}

#[test]
fn an_open_drag_is_unsaved_only_while_it_stands_away_from_its_start() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();

    drag_tempo_through(&mut s, &[131.0]);
    assert!(s.has_unsaved_changes(), "moved away");
    drag_tempo_through(&mut s, &[AT_START_BPM]);
    assert!(!s.has_unsaved_changes(), "back at the start");
}

#[test]
fn saving_mid_drag_keeps_the_drag_so_far_and_what_follows_is_a_change_to_save() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[131.0]);

    save_as_the_app_does(&mut s);
    drag_tempo_through(&mut s, &[AT_START_BPM]);
    s.end_drag();

    assert_eq!(s.done_step_ids().len(), 2, "the drag up to the save, then the rest of it");
    assert!(s.has_unsaved_changes(), "the file holds 131 bpm");
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), 131.0);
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
fn undoing_a_step_by_its_card_mid_drag_keeps_the_drag_and_undoes_nothing() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    let card = s.set_project(ProjectSettings { key: Some(KeyChange::Set(c_major())), ..ProjectSettings::default() }).unwrap().step;
    drag_tempo_through(&mut s, &[131.0]);

    assert_eq!(s.undo_step(card), Ok(false), "the card's step is no longer the latest: the drag is");

    assert_eq!(s.done_step_ids().len(), 2);
    assert_eq!((s.project().tempo_bpm(), s.project().key()), (131.0, Some(c_major())));
}

#[test]
fn a_refused_live_change_changes_nothing_and_the_drag_goes_on() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    drag_tempo_through(&mut s, &[131.0]);

    assert!(s.drag(LiveSetting::Tempo { bpm: 900.0 }).is_err());
    assert_eq!(s.project().tempo_bpm(), 131.0);
    drag_tempo_through(&mut s, &[140.0]);
    s.end_drag();

    assert_eq!(s.done_step_ids().len(), 1);
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), AT_START_BPM);
}

fn a_reverb(state: Vec<u8>) -> PluginRef {
    PluginRef { id: "saw:reverb".to_string(), state }
}

fn reverb_dragged(s: &mut Session, place: usize, state: Vec<u8>) {
    s.drag(LiveSetting::Effect { strip: StripKey::Master, place, effect: a_reverb(state) }).unwrap();
}

fn master_effect_states(s: &Session) -> Vec<Vec<u8>> {
    s.project().strip(StripKey::Master).expect("the master").effects.iter().map(|effect| effect.state.clone()).collect()
}

#[test]
fn an_effects_control_dragged_is_heard_as_it_moves_and_is_one_undo_step() {
    let mut s = saved_session_at_120_bpm_with_c4_in_bar_3();
    s.edit(vec![Command::AddEffect { strip: StripKey::Master, effect: a_reverb(Vec::new()) }, Command::AddEffect { strip: StripKey::Master, effect: a_reverb(Vec::new()) }]).unwrap();
    let before = s.done_step_ids().len();

    reverb_dragged(&mut s, 0, vec![40, 50]);
    reverb_dragged(&mut s, 0, vec![30, 50]);
    assert_eq!(master_effect_states(&s), vec![vec![30, 50], Vec::new()]);
    assert_eq!(s.done_step_ids().len(), before, "not yet a step");

    reverb_dragged(&mut s, 1, vec![50, 10]);
    assert_eq!(s.done_step_ids().len(), before + 1, "another effect's control ends the first drag");
    s.end_drag();
    assert_eq!(s.done_step_ids().len(), before + 2);

    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(master_effect_states(&s), vec![Vec::<u8>::new(), Vec::new()]);
}
