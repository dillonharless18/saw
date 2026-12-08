use crate::common;

use common::{BAR, C4, project_with, summary};
use saw_core::{Command, CommandError, History, Note, NotesWrite, Project, Session};

const QUARTER: u64 = 960;
const SAMPLE_RATE: u32 = 48_000;

fn set_tempo(bpm: f64) -> Command {
    Command::SetTempo { bpm }
}

fn one_quarter_at_bar_3_at_120_bpm() -> Project {
    project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0
}

#[test]
fn the_tempo_can_be_changed_and_fractions_are_kept() {
    let mut p = one_quarter_at_bar_3_at_120_bpm();
    p.apply(set_tempo(97.5)).unwrap();
    assert_eq!(p.tempo_bpm(), 97.5);
}

#[test]
fn notes_keep_their_musical_places_and_only_their_timing_in_seconds_changes() {
    let mut p = one_quarter_at_bar_3_at_120_bpm();
    let before = summary(&p);
    let bar_3 = 2 * BAR;
    assert_eq!(p.frame_at_tick(bar_3, SAMPLE_RATE), 4 * 48_000, "at 120 bpm bar 3 starts 4 s in");

    p.apply(set_tempo(60.0)).unwrap();

    assert_eq!(summary(&p), before);
    assert_eq!((p.length_bars(), p.loop_range()), (4, (0, 4 * BAR)));
    assert_eq!(p.frame_at_tick(bar_3, SAMPLE_RATE), 8 * 48_000, "at 60 bpm it starts 8 s in");
}

#[test]
fn a_tempo_outside_20_to_300_bpm_is_refused() {
    let mut p = one_quarter_at_bar_3_at_120_bpm();
    for bpm in [19.99, 300.01, 0.0, -120.0, f64::NAN, f64::INFINITY] {
        assert_eq!(p.apply(set_tempo(bpm)), Err(CommandError::BadTempo), "{bpm} bpm");
    }
    assert_eq!(p.tempo_bpm(), 120.0);
    p.apply(set_tempo(20.0)).expect("the lowest end of the range is allowed");
    p.apply(set_tempo(300.0)).expect("the highest end of the range is allowed");
}

#[test]
fn the_refusal_states_the_range() {
    assert_eq!(CommandError::BadTempo.to_string(), "the tempo must be 20 to 300 bpm");
}

#[test]
fn a_change_of_tempo_is_one_undo_step() {
    let mut p = one_quarter_at_bar_3_at_120_bpm();
    let mut history = History::default();
    history.apply(&mut p, vec![set_tempo(90.0)]).unwrap();
    history.apply(&mut p, vec![set_tempo(140.0)]).unwrap();

    history.undo(&mut p).unwrap();
    assert_eq!(p.tempo_bpm(), 90.0);
    history.undo(&mut p).unwrap();
    assert_eq!(p.tempo_bpm(), 120.0);
    history.redo(&mut p).unwrap();
    assert_eq!(p.tempo_bpm(), 90.0);
}

#[test]
fn setting_the_tempo_it_already_has_is_not_an_undo_step() {
    let mut p = one_quarter_at_bar_3_at_120_bpm();
    let mut history = History::default();
    history.apply(&mut p, vec![set_tempo(120.0)]).unwrap();
    assert_eq!(history.undo(&mut p).unwrap(), None);
}

#[test]
fn changing_the_tempo_leaves_the_notes_so_keeps_an_open_proposal_and_is_heard_with_it() {
    let mut s = Session::new(one_quarter_at_bar_3_at_120_bpm());
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap().id;

    s.edit(vec![set_tempo(80.0)]).unwrap();

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    assert_eq!(s.audible().tempo_bpm(), 80.0);
    s.undo().unwrap();
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn the_text_claude_reads_gives_the_new_tempo() {
    let mut s = Session::new(one_quarter_at_bar_3_at_120_bpm());
    s.edit(vec![set_tempo(97.5)]).unwrap();
    assert!(s.chat_context(&[], None).contains("Tempo 97.5 bpm"), "{}", s.chat_context(&[], None));
}
