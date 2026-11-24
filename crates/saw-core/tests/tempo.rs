//! The tempo as an edit: `Command::SetTempo`, observed through the project's
//! tempo, its timeline, its tick↔frame conversions and the undo history.

mod common;

use common::{BAR, C4, project_with, summary};
use saw_core::{Command, CommandError, History, Note, NotesWrite, Project, Session};

const QUARTER: u64 = 960;
const SAMPLE_RATE: u32 = 48_000;

fn set_tempo(bpm: f64) -> Command {
    Command::SetTempo { bpm }
}

/// The fixture (120 bpm) with one quarter note at bar 3.
fn one_note() -> Project {
    project_with(vec![Note::new(C4, 0, QUARTER, 100)]).0
}

#[test]
fn the_tempo_can_be_changed_and_fractions_are_kept() {
    let mut p = one_note();
    p.apply(set_tempo(97.5)).unwrap();
    assert_eq!(p.tempo_bpm(), 97.5);
}

#[test]
fn notes_keep_their_musical_places_and_only_their_timing_in_seconds_changes() {
    let mut p = one_note();
    let before = summary(&p);
    // At 120 bpm bar 3 starts 4 s in.
    assert_eq!(p.frame_at_tick(2 * BAR, SAMPLE_RATE), 4 * 48_000);

    p.apply(set_tempo(60.0)).unwrap();

    assert_eq!(summary(&p), before);
    assert_eq!((p.length_bars(), p.loop_range()), (4, (0, 4 * BAR)));
    // At 60 bpm it starts 8 s in.
    assert_eq!(p.frame_at_tick(2 * BAR, SAMPLE_RATE), 8 * 48_000);
}

#[test]
fn a_tempo_outside_20_to_300_bpm_is_refused() {
    let mut p = one_note();
    for bpm in [19.99, 300.01, 0.0, -120.0, f64::NAN, f64::INFINITY] {
        assert_eq!(p.apply(set_tempo(bpm)), Err(CommandError::BadTempo), "{bpm} bpm");
    }
    assert_eq!(p.tempo_bpm(), 120.0);
    // The ends of the range are allowed.
    p.apply(set_tempo(20.0)).unwrap();
    p.apply(set_tempo(300.0)).unwrap();
}

#[test]
fn the_refusal_states_the_range() {
    assert_eq!(CommandError::BadTempo.to_string(), "the tempo must be 20 to 300 bpm");
}

#[test]
fn a_change_of_tempo_is_one_undo_step() {
    let mut p = one_note();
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
    let mut p = one_note();
    let mut history = History::default();
    history.apply(&mut p, vec![set_tempo(120.0)]).unwrap();
    assert_eq!(history.undo(&mut p).unwrap(), None);
}

#[test]
fn changing_the_tempo_keeps_an_open_proposal_and_is_heard_with_it() {
    // The notes are untouched, and hearing a proposal slower is a fair thing to want.
    let mut s = Session::new(one_note());
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap().id;

    s.edit(vec![set_tempo(80.0)]).unwrap();

    assert_eq!(s.proposal().map(|p| p.id), Some(id));
    assert_eq!(s.audible().tempo_bpm(), 80.0);
    s.undo().unwrap();
    assert_eq!(s.proposal().map(|p| p.id), Some(id));
}

#[test]
fn the_text_claude_reads_gives_the_new_tempo() {
    let mut s = Session::new(one_note());
    s.edit(vec![set_tempo(97.5)]).unwrap();
    assert!(s.chat_context(&[], None).contains("Tempo 97.5 bpm"), "{}", s.chat_context(&[], None));
}
