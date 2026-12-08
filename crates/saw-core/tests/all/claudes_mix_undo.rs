use crate::common;

use common::new_session;
use saw_core::{Command, MixChange, NotesWrite, REST_VOLUME, Session, Sound, TrackKind};

const CURSOR: &str = "Cursor";

fn with_bass() -> Session {
    let mut s = new_session();
    s.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Synth) }]).unwrap();
    s
}

fn bass_muted_at_60() -> MixChange<'static> {
    MixChange { track: "Bass", muted: Some(true), soloed: None, volume_percent: Some(60) }
}

fn bass(s: &Session) -> (bool, f32) {
    let track = &s.project().tracks()[1];
    (track.muted, track.volume)
}

#[test]
fn the_switch_starts_off() {
    assert!(!new_session().mix_changes_are_undo_steps());
}

#[test]
fn with_the_switch_off_neither_the_assistants_nor_an_apps_mix_change_is_an_undo_step() {
    let mut s = with_bass();
    let steps_before = s.done_step_ids();

    s.mix_track(bass_muted_at_60()).unwrap();
    s.outside_agent(CURSOR).mix_track(MixChange { track: "Bass", muted: None, soloed: Some(true), volume_percent: None }).unwrap();

    assert_eq!(s.done_step_ids(), steps_before);
    assert_eq!(s.app_changes()[0].step, None);
    assert!(s.has_unsaved_changes());
}

#[test]
fn with_the_switch_on_the_assistants_mix_change_is_one_undo_step() {
    let mut s = with_bass();
    s.set_mix_changes_undoable(true);
    let steps_before = s.done_step_ids().len();

    let done = s.mix_track(bass_muted_at_60()).unwrap();

    assert_eq!(done, ["\"Bass\" muted", "\"Bass\" volume 100% → 60%"]);
    assert_eq!(bass(&s), (true, 0.6 * REST_VOLUME));
    assert_eq!(s.done_step_ids().len(), steps_before + 1);
    s.undo().unwrap();
    assert_eq!(bass(&s), (false, REST_VOLUME), "one undo puts the whole change back");
    s.redo().unwrap();
    assert_eq!(bass(&s), (true, 0.6 * REST_VOLUME));
}

#[test]
fn with_the_switch_on_an_apps_mix_change_is_one_undo_step_recorded_with_its_step() {
    let mut s = with_bass();
    s.set_mix_changes_undoable(true);

    s.outside_agent(CURSOR).mix_track(bass_muted_at_60()).unwrap();

    let step = *s.done_step_ids().last().unwrap();
    assert_eq!(s.app_changes()[0].step, Some(step));
    assert_eq!(s.app_changes()[0].changes, ["\"Bass\" muted", "\"Bass\" volume 100% → 60%"]);
    s.undo().unwrap();
    assert_eq!(bass(&s), (false, REST_VOLUME));
}

#[test]
fn with_the_switch_on_a_mix_change_leaves_an_open_proposal_open_and_undoing_it_too() {
    let mut s = with_bass();
    s.set_mix_changes_undoable(true);
    let id = s.write_notes(NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100")).unwrap().id;

    s.mix_track(bass_muted_at_60()).unwrap();
    assert_eq!(s.proposal().map(|open| open.id), Some(id));
    s.undo().unwrap();
    assert_eq!(s.proposal().map(|open| open.id), Some(id));
}

#[test]
fn with_the_switch_on_only_what_changes_is_in_the_step_and_a_change_of_nothing_is_still_refused() {
    let mut s = with_bass();
    s.set_mix_changes_undoable(true);
    s.mix_track(MixChange { track: "Bass", muted: Some(true), soloed: None, volume_percent: None }).unwrap();
    let steps = s.done_step_ids().len();

    let done = s.mix_track(bass_muted_at_60()).unwrap();
    assert_eq!(done, ["\"Bass\" volume 100% → 60%"]);
    s.undo().unwrap();
    assert_eq!(bass(&s), (true, REST_VOLUME), "the mute made before stays");

    assert!(s.mix_track(MixChange { track: "Bass", muted: Some(true), soloed: None, volume_percent: None }).is_err());
    assert_eq!(s.done_step_ids().len(), steps);
}

#[test]
fn a_hand_mix_change_stays_outside_undo_with_the_switch_on() {
    let mut s = with_bass();
    s.set_mix_changes_undoable(true);
    let steps = s.done_step_ids();
    let bass_id = s.project().tracks()[1].id;

    s.set_track_setting(bass_id, saw_core::TrackSetting::Muted(true)).unwrap();

    assert_eq!(s.done_step_ids(), steps);
}

#[test]
fn claude_is_told_whether_its_mix_changes_are_undo_steps() {
    let mut s = with_bass();

    let off = s.chat_context(&[], None);
    s.set_mix_changes_undoable(true);
    let on = s.chat_context(&[], None);

    assert!(off.contains("\nYour mix_track changes are not undo steps: the Edit menu's Undo Claude's Mix Changes is off.\n"), "{off}");
    assert!(on.contains("\nYour mix_track changes are undo steps: the Edit menu's Undo Claude's Mix Changes is on.\n"), "{on}");
}
