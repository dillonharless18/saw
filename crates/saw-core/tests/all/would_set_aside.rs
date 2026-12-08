use crate::common;

use common::{BAR, C4, FIXTURE_CLIP_START, G4, QUARTER, add_sixteenth, project_with};
use saw_core::{Command, HandStep, Note, NotesWrite, Session, Sound, TrackId, TrackKind};

const BAR_4: u64 = FIXTURE_CLIP_START + BAR;
const BARS_NOW: u32 = 4;
const ONE_BAR_SHORT_OF_BAR_4: u32 = 3;
const LONGER: u32 = 8;

fn synth_with_a_note_in_bar_3() -> (Session, TrackId) {
    let (p, track) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    (Session::new(p), track)
}

fn propose_bar_4(s: &mut Session) {
    propose_bar(s, 4);
}

fn propose_bar(s: &mut Session, bar: u32) {
    let notes = format!("{bar}.1.000 G4 1/2 v90");
    s.write_notes(NotesWrite::new("Synth", bar, bar, &notes)).unwrap();
}

fn take(s: &mut Session, step: HandStep) {
    match step {
        HandStep::Edit(commands) => drop(s.edit(commands)),
        HandStep::Undo => drop(s.undo()),
        HandStep::Redo => drop(s.redo()),
        HandStep::UndoStep(id) => drop(s.undo_step(id)),
    }
}

fn asked_then_set_aside(s: &mut Session, step: HandStep) -> bool {
    let asked = s.would_set_aside(&step);
    let kept_before = s.set_aside().len();
    take(s, step);
    let set_aside = s.set_aside().len() > kept_before;
    assert_eq!(asked, set_aside, "the answer is what taking the step then does");
    asked
}

fn add_a_note(track: TrackId) -> HandStep {
    HandStep::Edit(vec![add_sixteenth(track, C4, BAR_4 + QUARTER)])
}

fn tempo(bpm: f64) -> HandStep {
    HandStep::Edit(vec![Command::SetTempo { bpm }])
}

fn length(bars: u32) -> HandStep {
    HandStep::Edit(vec![Command::SetLength { bars }])
}

fn a_loop_over_bar_3() -> HandStep {
    HandStep::Edit(vec![Command::SetLoop { start_tick: FIXTURE_CLIP_START, end_tick: BAR_4 }])
}

#[test]
fn nothing_would_be_set_aside_with_no_proposal_open() {
    let (s, synth) = synth_with_a_note_in_bar_3();

    assert!(!s.would_set_aside(&add_a_note(synth)));
    assert!(!s.would_set_aside(&HandStep::Undo));
    assert!(!s.would_set_aside(&length(1)));
}

#[test]
fn adding_a_note_with_a_proposal_open_would_set_it_aside() {
    let (mut s, synth) = synth_with_a_note_in_bar_3();
    propose_bar_4(&mut s);

    assert!(asked_then_set_aside(&mut s, add_a_note(synth)));
}

#[test]
fn a_loop_or_a_tempo_would_keep_the_proposal_open() {
    let (mut s, _) = synth_with_a_note_in_bar_3();
    propose_bar_4(&mut s);

    assert!(!asked_then_set_aside(&mut s, a_loop_over_bar_3()));
    assert!(!asked_then_set_aside(&mut s, tempo(96.0)));
    assert!(s.proposal().is_some());
}

#[test]
fn a_length_that_cuts_the_proposal_off_would_set_it_aside_and_one_that_does_not_would_not() {
    let (mut s, _) = synth_with_a_note_in_bar_3();
    propose_bar_4(&mut s);

    assert!(!asked_then_set_aside(&mut s, length(LONGER)));
    assert!(asked_then_set_aside(&mut s, length(ONE_BAR_SHORT_OF_BAR_4)));
}

#[test]
fn a_length_that_would_be_refused_would_set_nothing_aside() {
    let (mut s, _) = synth_with_a_note_in_bar_3();
    propose_bar_4(&mut s);

    assert!(!asked_then_set_aside(&mut s, length(0)));
}

#[test]
fn an_empty_edit_would_set_the_proposal_aside_as_taking_it_does() {
    let (mut s, _) = synth_with_a_note_in_bar_3();
    propose_bar_4(&mut s);

    assert!(asked_then_set_aside(&mut s, HandStep::Edit(Vec::new())));
}

#[test]
fn a_track_rename_would_keep_the_proposal_and_a_new_track_would_set_it_aside() {
    let (mut s, synth) = synth_with_a_note_in_bar_3();
    propose_bar_4(&mut s);
    let rename = HandStep::Edit(vec![Command::RenameTrack { track: synth, name: "Lead".into() }]);
    let new_track = HandStep::Edit(vec![Command::AddTrack { name: "Bass".into(), kind: TrackKind::Instrument(Sound::Bass) }]);

    assert!(!asked_then_set_aside(&mut s, rename));
    assert!(asked_then_set_aside(&mut s, new_track));
}

#[test]
fn undo_would_set_the_proposal_aside_when_the_step_it_takes_back_changes_notes() {
    let (mut s, synth) = synth_with_a_note_in_bar_3();
    s.edit(vec![add_sixteenth(synth, G4, BAR_4)]).unwrap();
    propose_bar_4(&mut s);

    assert!(asked_then_set_aside(&mut s, HandStep::Undo));
}

#[test]
fn undo_would_keep_the_proposal_when_the_step_it_takes_back_is_a_tempo() {
    let (mut s, _) = synth_with_a_note_in_bar_3();
    s.edit(vec![Command::SetTempo { bpm: 96.0 }]).unwrap();
    propose_bar_4(&mut s);

    assert!(!asked_then_set_aside(&mut s, HandStep::Undo));
}

#[test]
fn undo_would_set_the_proposal_aside_when_taking_back_a_longer_length_cuts_it_off() {
    let (mut s, _) = synth_with_a_note_in_bar_3();
    s.edit(vec![Command::SetLength { bars: LONGER }]).unwrap();
    propose_bar(&mut s, LONGER);

    assert!(asked_then_set_aside(&mut s, HandStep::Undo));
    assert_eq!(s.project().length_bars(), BARS_NOW);
}

#[test]
fn undo_with_nothing_to_take_back_would_set_the_proposal_aside_as_taking_it_does() {
    let (mut s, _) = synth_with_a_note_in_bar_3();
    propose_bar_4(&mut s);

    assert!(asked_then_set_aside(&mut s, HandStep::Undo));
}

#[test]
fn redo_would_set_the_proposal_aside_or_keep_it_as_the_step_it_puts_back_says() {
    let (mut s, synth) = synth_with_a_note_in_bar_3();
    s.edit(vec![add_sixteenth(synth, G4, BAR_4)]).unwrap();
    s.edit(vec![Command::SetTempo { bpm: 96.0 }]).unwrap();
    s.undo().unwrap();
    s.undo().unwrap();
    propose_bar_4(&mut s);

    assert!(asked_then_set_aside(&mut s, HandStep::Redo));
    propose_bar_4(&mut s);
    assert!(!asked_then_set_aside(&mut s, HandStep::Redo));
}

#[test]
fn a_cards_undo_would_set_the_proposal_aside_only_for_the_step_an_undo_would_take_back() {
    let (mut s, synth) = synth_with_a_note_in_bar_3();
    s.edit(vec![add_sixteenth(synth, G4, BAR_4)]).unwrap();
    s.edit(vec![add_sixteenth(synth, C4, BAR_4)]).unwrap();
    let [earlier, latest] = s.done_step_ids()[..] else { panic!("two steps were made") };
    propose_bar_4(&mut s);

    assert!(!asked_then_set_aside(&mut s, HandStep::UndoStep(earlier)));
    assert!(asked_then_set_aside(&mut s, HandStep::UndoStep(latest)));
}

#[test]
fn asking_changes_nothing() {
    let (mut s, synth) = synth_with_a_note_in_bar_3();
    propose_bar_4(&mut s);
    let project = s.project().clone();
    let open = s.proposal().cloned();

    s.would_set_aside(&length(ONE_BAR_SHORT_OF_BAR_4));
    s.would_set_aside(&add_a_note(synth));

    assert_eq!(s.project(), &project);
    assert_eq!(s.proposal().cloned(), open);
    assert!(s.set_aside().is_empty());
}
