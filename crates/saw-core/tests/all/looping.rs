use crate::common;

use common::{BAR, project_with};
use saw_core::{Command, CommandError, Hearing, History, Lyric, NotesWrite, Project, Session};

const BEAT: u64 = 960;

fn set_loop(start_tick: u64, end_tick: u64) -> Command {
    Command::SetLoop { start_tick, end_tick }
}

fn four_bars_looped_whole() -> Project {
    project_with(Vec::new()).0
}

#[test]
fn the_loop_can_be_set_to_any_range_inside_the_project() {
    let mut p = four_bars_looped_whole();
    let (bar_3, end_of_bar_4) = (2 * BAR, 4 * BAR);
    p.apply(set_loop(bar_3, end_of_bar_4)).unwrap();
    assert_eq!(p.loop_range(), (2 * BAR, 4 * BAR));
}

#[test]
fn the_loop_need_not_sit_on_bar_lines() {
    let mut p = four_bars_looped_whole();
    p.apply(set_loop(BAR + BEAT, BAR + 3 * BEAT)).unwrap();
    assert_eq!(p.loop_range(), (BAR + BEAT, BAR + 3 * BEAT));
}

#[test]
fn an_empty_or_backwards_loop_is_refused() {
    let mut p = four_bars_looped_whole();
    for (start, end) in [(BAR, BAR), (2 * BAR, BAR)] {
        assert_eq!(
            p.apply(set_loop(start, end)),
            Err(CommandError::BadLoop { start_tick: start, end_tick: end, length_ticks: 4 * BAR })
        );
    }
    assert_eq!(p.loop_range(), (0, 4 * BAR));
}

#[test]
fn a_loop_that_leaves_the_project_is_refused_not_trimmed() {
    let mut p = four_bars_looped_whole();
    assert_eq!(
        p.apply(set_loop(3 * BAR, 5 * BAR)),
        Err(CommandError::BadLoop { start_tick: 3 * BAR, end_tick: 5 * BAR, length_ticks: 4 * BAR })
    );
    assert_eq!(p.loop_range(), (0, 4 * BAR));
    p.apply(set_loop(3 * BAR, 4 * BAR)).expect("up to the very end is inside");
}

#[test]
fn the_refusal_says_what_a_cycle_must_be() {
    let p = &mut four_bars_looped_whole();
    let error = p.apply(set_loop(BAR, BAR)).unwrap_err();
    assert_eq!(
        error.to_string(),
        "a cycle must have its end after its start and lie inside the project (ticks 0 to 15360); got 3840 to 3840"
    );
}

#[test]
fn setting_the_loop_is_one_undo_step() {
    let mut p = four_bars_looped_whole();
    let mut history = History::default();
    history.apply(&mut p, vec![set_loop(BAR, 2 * BAR)]).unwrap();
    history.apply(&mut p, vec![set_loop(2 * BAR, 4 * BAR)]).unwrap();

    history.undo(&mut p).unwrap();
    assert_eq!(p.loop_range(), (BAR, 2 * BAR));
    history.undo(&mut p).unwrap();
    assert_eq!(p.loop_range(), (0, 4 * BAR));

    history.redo(&mut p).unwrap();
    history.redo(&mut p).unwrap();
    assert_eq!(p.loop_range(), (2 * BAR, 4 * BAR));
}

#[test]
fn setting_the_loop_it_already_has_is_not_an_undo_step() {
    let mut p = four_bars_looped_whole();
    let mut history = History::default();
    history.apply(&mut p, vec![set_loop(BAR, 2 * BAR)]).unwrap();
    history.apply(&mut p, vec![set_loop(BAR, 2 * BAR)]).unwrap();

    history.undo(&mut p).unwrap();
    assert_eq!(p.loop_range(), (0, 4 * BAR));
    assert_eq!(history.undo(&mut p).unwrap(), None);
}

#[test]
fn a_loop_set_by_hand_survives_a_change_of_length_and_its_undo() {
    let mut p = four_bars_looped_whole();
    let mut history = History::default();
    history.apply(&mut p, vec![set_loop(BAR, 3 * BAR)]).unwrap();
    history.apply(&mut p, vec![Command::SetLength { bars: 2 }]).unwrap();
    assert_eq!(p.loop_range(), (BAR, 2 * BAR));

    history.undo(&mut p).unwrap();
    assert_eq!(p.loop_range(), (BAR, 3 * BAR));
}

#[test]
fn setting_the_loop_keeps_an_open_proposal_and_is_heard_with_it() {
    let mut s = Session::new(four_bars_looped_whole());
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap().id;

    s.edit(vec![set_loop(2 * BAR, 3 * BAR)]).unwrap();

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    assert_eq!(s.hearing(), Hearing::Proposal);
    let audible = s.audible();
    assert_eq!(audible.loop_range(), (2 * BAR, 3 * BAR));
    assert_eq!(audible.timeline_notes().len(), 1);
    assert!(s.accept(id).unwrap().is_some(), "accepting it afterwards still works");
}

#[test]
fn undoing_and_redoing_a_loop_change_keeps_an_open_proposal_too() {
    let mut s = Session::new(four_bars_looped_whole());
    s.edit(vec![set_loop(2 * BAR, 3 * BAR)]).unwrap();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap().id;

    s.undo().unwrap();
    assert_eq!(s.project().loop_range(), (0, 4 * BAR));
    s.redo().unwrap();
    assert_eq!(s.project().loop_range(), (2 * BAR, 3 * BAR));

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn undoing_a_change_to_the_notes_still_rejects_an_open_proposal() {
    let (project, track) = project_with(Vec::new());
    let mut s = Session::new(project);
    s.edit(vec![Command::AddNote { track, pitch: 60, start_tick: 2 * BAR, duration_ticks: BEAT, velocity: 100, lyric: Lyric::NONE }])
        .unwrap();
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap();

    s.undo().unwrap();

    assert!(s.proposal().is_none());
}

#[test]
fn an_edit_of_nothing_at_all_still_rejects_an_open_proposal() {
    let mut s = Session::new(four_bars_looped_whole());
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap();
    s.edit(Vec::new()).unwrap();
    assert!(s.proposal().is_none());
}

#[test]
fn a_cycle_shorter_than_a_beat_is_refused_and_one_a_beat_long_is_set() {
    let mut p = four_bars_looped_whole();
    for end in [BAR + 1, BAR + BEAT - 1] {
        assert_eq!(
            p.apply(set_loop(BAR, end)),
            Err(CommandError::CycleShorterThanABeat { start_tick: BAR, end_tick: end, ticks_per_beat: BEAT })
        );
    }
    assert_eq!(p.loop_range(), (0, 4 * BAR));
    let error = p.apply(set_loop(BAR, BAR + 1)).unwrap_err();
    assert_eq!(error.to_string(), "a cycle must be at least one beat (960 ticks) long; got 3840 to 3841");

    p.apply(set_loop(BAR, BAR + BEAT)).unwrap();
    assert_eq!(p.loop_range(), (BAR, BAR + BEAT));
}
