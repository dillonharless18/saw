use crate::common;

use common::{BAR, C4, E4, EIGHTH, FIXTURE_CLIP_START, OneClip, QUARTER, SIXTEENTH, a_note_not_in_the_clip_of, one_clip_project, project_with, refs, summary};
use saw_core::{Clip, Command, CommandError, History, Lyric, Note, Pad, Project, Session, Sound, TimeSignature, TrackKind, Transform, TransformTarget};

fn lengths_after_snapping(notes: Vec<Note>, step: u64) -> Vec<(u64, u64)> {
    let (mut p, _) = project_with(notes);
    let notes = refs(&p);
    p.apply(Command::SnapNoteEnds { notes, step_ticks: step }).expect("snapping should succeed");
    summary(&p).iter().map(|(_, start, length, _)| (start - FIXTURE_CLIP_START, *length)).collect()
}

#[test]
fn snapping_moves_each_end_to_the_nearest_line_of_the_step_and_keeps_the_start() {
    let lengths = lengths_after_snapping(vec![Note::new(C4, 0, 1_060, 100), Note::new(E4, 100, 1_000, 100)], SIXTEENTH);

    assert_eq!(lengths, vec![(0, 960), (100, 1_100)]);
}

#[test]
fn an_end_whose_nearest_line_is_on_or_before_its_start_goes_to_the_first_line_after_it() {
    assert_eq!(lengths_after_snapping(vec![Note::new(C4, 10, 90, 100)], SIXTEENTH), vec![(10, 230)]);
}

#[test]
fn snapping_follows_the_step_it_is_given() {
    assert_eq!(lengths_after_snapping(vec![Note::new(C4, 0, 500, 100)], SIXTEENTH), vec![(0, 480)]);
    assert_eq!(lengths_after_snapping(vec![Note::new(C4, 0, 500, 100)], QUARTER), vec![(0, 960)]);
}

#[test]
fn a_snapped_end_that_runs_into_the_next_note_is_left_overlapping_it() {
    let lengths = lengths_after_snapping(vec![Note::new(C4, 0, 300, 100), Note::new(C4, 400, 80, 100)], EIGHTH);

    assert_eq!(lengths, vec![(0, 480), (400, 80)]);
}

#[test]
fn snapping_keeps_pitch_and_velocity_and_returns_the_notes() {
    let (mut p, _) = project_with(vec![Note::new(E4, 250, 700, 77)]);
    let notes = refs(&p);

    let touched = p.apply(Command::SnapNoteEnds { notes: notes.clone(), step_ticks: SIXTEENTH });

    assert_eq!(touched, Ok(notes));
    assert_eq!(summary(&p), vec![(E4, 2 * BAR + 250, 710, 77)]);
}

#[test]
fn snapping_measures_on_the_timeline_not_inside_the_clip() {
    let a_hundred_ticks_into_the_project = 100;
    let OneClip { project: mut p, .. } = one_clip_project(Clip::midi(BAR, vec![Note::new(C4, 0, 300, 100)]), a_hundred_ticks_into_the_project);
    let notes = refs(&p);

    p.apply(Command::SnapNoteEnds { notes, step_ticks: SIXTEENTH }).expect("snapping should succeed");

    assert_eq!(summary(&p), vec![(C4, 100, 380, 100)], "the end goes from 400 to 480 on the timeline");
}

#[test]
fn snapping_with_no_step_or_a_note_that_is_not_there_changes_nothing() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, 100, 100)]);
    let note = refs(&p)[0];
    let missing = a_note_not_in_the_clip_of(note);
    let before = summary(&p);

    let no_step = p.apply(Command::SnapNoteEnds { notes: vec![note], step_ticks: 0 });
    let unknown = p.apply(Command::SnapNoteEnds { notes: vec![note, missing], step_ticks: SIXTEENTH });

    assert_eq!(no_step, Err(CommandError::NoStep));
    assert_eq!(unknown, Err(CommandError::UnknownNote(missing)));
    assert_eq!(summary(&p), before);
}

#[test]
fn a_note_on_a_drum_track_has_no_length_to_snap() {
    let mut p = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    p.apply(Command::AddTrack { name: "Drums".to_string(), kind: TrackKind::Instrument(Sound::DrumKit) }).unwrap();
    let drums = p.tracks()[1].id;
    let drum_note = p.apply(Command::AddNote { track: drums, pitch: Pad::Kick.pitch(), start_tick: 0, duration_ticks: 100, velocity: 100, lyric: Lyric::NONE }).unwrap()[0];
    let before = summary(&p);

    let refused = p.apply(Command::SnapNoteEnds { notes: vec![drum_note], step_ticks: SIXTEENTH });

    assert_eq!(refused, Err(CommandError::DrumNotesHaveNoLength(drum_note)));
    assert_eq!(summary(&p), before);
}

#[test]
fn undoing_a_snap_puts_back_every_length_even_of_a_note_listed_twice() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, 1_060, 100), Note::new(E4, 10, 90, 100)]);
    let [first, second] = [refs(&p)[0], refs(&p)[1]];
    let before = p.clone();
    let mut history = History::new();

    history.apply(&mut p, vec![Command::SnapNoteEnds { notes: vec![first, second, first], step_ticks: SIXTEENTH }]).unwrap();
    history.undo(&mut p).unwrap().expect("there was a step to undo");

    assert_eq!(p, before);
}

#[test]
fn a_snap_that_would_change_nothing_is_no_undo_step() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let notes = refs(&p);
    let mut history = History::new();

    history.apply(&mut p, vec![Command::SnapNoteEnds { notes, step_ticks: SIXTEENTH }]).unwrap();

    assert!(history.undo(&mut p).unwrap().is_none());
}

#[test]
fn a_snap_by_hand_leaves_the_lengths_claudes_snap_ends_proposes() {
    let notes = vec![Note::new(C4, 0, 1_060, 100), Note::new(E4, 10, 90, 100), Note::new(C4, 1_500, 1_100, 100)];
    let (mut by_hand, _) = project_with(notes.clone());
    let all = refs(&by_hand);
    by_hand.apply(Command::SnapNoteEnds { notes: all, step_ticks: SIXTEENTH }).unwrap();
    let mut by_claude = Session::new(project_with(notes).0);
    let id = by_claude.transform_notes(TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 4, pitches: "" }, Transform::SnapEnds { step_ticks: SIXTEENTH }).unwrap().id;
    by_claude.accept(id).unwrap();

    assert_eq!(summary(by_claude.project()), summary(&by_hand));
}
