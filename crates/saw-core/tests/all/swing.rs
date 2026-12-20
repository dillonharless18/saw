use crate::common;

use common::{BAR, C4, EIGHTH, FIXTURE_CLIP_START, QUARTER, SIXTEENTH, project_with, refs, summary};
use saw_core::{Clip, Command, CommandError, Lyric, Note, Session, Sound, TimeSignature, TrackKind, Transform, TransformError, TransformTarget};

const BAR_3: u64 = FIXTURE_CLIP_START;
const TRIPLET_EIGHTH: u64 = 320;
const A_TENTH_OF_A_QUARTER: u64 = QUARTER / 10;

fn session_with(notes: Vec<Note>) -> Session {
    Session::new(project_with(notes).0)
}

fn bar_3() -> TransformTarget<'static> {
    TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" }
}

fn swing(step_ticks: u64, percent: u32) -> Transform {
    Transform::Swing { step_ticks, percent }
}

fn every_sixteenth_of_a_bar() -> Vec<Note> {
    (0..16).map(|n| Note::new(C4, n * SIXTEENTH, SIXTEENTH, 100)).collect()
}

fn starts_and_lengths_if_accepted(s: &Session) -> Vec<(u64, u64)> {
    summary(&s.audible()).iter().map(|n| (n.1 - BAR_3, n.2)).collect()
}

#[test]
fn sixteenths_swung_at_fifty_percent_do_not_move() {
    let mut s = session_with(every_sixteenth_of_a_bar());

    let refused = s.transform_notes(bar_3(), swing(SIXTEENTH, 50)).unwrap_err();

    assert_eq!(refused, TransformError::NothingToChange);
}

#[test]
fn sixteenths_swung_at_sixty_seven_percent_put_the_second_of_each_pair_within_two_ticks_of_the_triplet() {
    let mut s = session_with(every_sixteenth_of_a_bar());

    s.transform_notes(bar_3(), swing(SIXTEENTH, 67)).unwrap();

    for (n, (start, _)) in starts_and_lengths_if_accepted(&s).into_iter().enumerate() {
        let pair_start = (n as u64 / 2) * 2 * SIXTEENTH;
        if n % 2 == 0 {
            assert_eq!(start, pair_start, "the first of pair {n} stays");
        } else {
            assert!(start.abs_diff(pair_start + TRIPLET_EIGHTH) <= 2, "the second of pair {n} landed at {start}");
        }
    }
}

#[test]
fn eighths_swung_at_sixty_on_a_drum_track_put_every_and_a_tenth_of_a_quarter_late() {
    let mut s = Session::new(saw_core::Project::empty_with_track_named("Synth", TimeSignature::new(4, 4)));
    s.edit(vec![Command::AddTrack { name: "Drums".to_string(), kind: TrackKind::Instrument(Sound::DrumKit) }]).unwrap();
    let drums = s.project().tracks()[1].id;
    let hat = saw_core::Pad::ClosedHat.pitch();
    let hats = (0..8)
        .map(|n| Command::AddNote { track: drums, pitch: hat, start_tick: n * EIGHTH, duration_ticks: SIXTEENTH, velocity: 100, lyric: Lyric::NONE })
        .collect();
    s.edit(hats).unwrap();

    s.transform_notes(TransformTarget::Bars { track: "Drums", start_bar: 1, end_bar: 1, pitches: "" }, swing(EIGHTH, 60)).unwrap();

    let starts: Vec<u64> = summary(&s.audible()).iter().map(|n| n.1).collect();
    let expected: Vec<u64> = (0..8).map(|n| n * EIGHTH + if n % 2 == 1 { A_TENTH_OF_A_QUARTER } else { 0 }).collect();
    assert_eq!(starts, expected);
}

#[test]
fn swinging_twice_at_sixty_gives_the_same_notes_as_swinging_once() {
    let mut s = session_with(vec![Note::new(C4, 0, EIGHTH, 100), Note::new(C4, 500, EIGHTH, 100), Note::new(C4, 1400, EIGHTH, 100)]);
    let id = s.transform_notes(bar_3(), swing(EIGHTH, 60)).unwrap().id;
    s.accept(id).unwrap();
    let once = summary(s.project());

    let again = s.transform_notes(bar_3(), swing(EIGHTH, 60)).unwrap_err();

    assert_eq!(again, TransformError::NothingToChange);
    assert_eq!(summary(s.project()), once);
}

#[test]
fn each_end_stays_where_it_was_unless_the_start_moves_onto_or_past_it() {
    let late_and_shortened = Note::new(C4, EIGHTH, EIGHTH, 100);
    let early_and_lengthened = Note::new(C4, 700, 100, 100);
    let short_and_moved_past_its_end = Note::new(C4, 2 * QUARTER + 400, 50, 100);
    let mut s = session_with(vec![late_and_shortened, early_and_lengthened, short_and_moved_past_its_end]);

    s.transform_notes(bar_3(), swing(EIGHTH, 60)).unwrap();

    assert_eq!(
        starts_and_lengths_if_accepted(&s),
        [(576, QUARTER - 576), (576, 800 - 576), (2 * QUARTER + 576, 50)],
    );
}

#[test]
fn a_swing_on_any_step_but_an_eighth_or_a_sixteenth_or_outside_fifty_to_seventy_five_percent_is_refused_saying_why() {
    let mut s = session_with(every_sixteenth_of_a_bar());

    for (refused, says) in [
        (swing(QUARTER, 60), "1/8 or 1/16"),
        (swing(SIXTEENTH / 2, 60), "1/8 or 1/16"),
        (swing(SIXTEENTH, 49), "50"),
        (swing(SIXTEENTH, 76), "75"),
    ] {
        let words = s.transform_notes(bar_3(), refused).unwrap_err().to_string();
        assert!(words.contains(says), "{refused:?}: {words}");
        assert!(s.proposal().is_none());
    }
}

#[test]
fn swing_by_hand_is_one_undo_step_that_keeps_the_notes_selected() {
    let mut s = session_with(vec![Note::new(C4, 0, EIGHTH, 100), Note::new(C4, EIGHTH, EIGHTH, 100)]);
    let before = summary(s.project());
    let notes = refs(s.project());

    let changed = s.edit(vec![Command::SwingNotes { notes: notes.clone(), step_ticks: EIGHTH, percent: 60 }]).unwrap();

    assert_eq!(changed, notes);
    let starts: Vec<(u64, u64)> = summary(s.project()).iter().map(|n| (n.1 - BAR_3, n.2)).collect();
    assert_eq!(starts, [(0, EIGHTH), (576, QUARTER - 576)]);
    s.undo().unwrap();
    assert_eq!(summary(s.project()), before);
    s.redo().unwrap();
    assert_eq!(summary(s.project()).iter().map(|n| n.1 - BAR_3).collect::<Vec<_>>(), [0, 576]);
}

#[test]
fn swing_by_hand_on_a_grid_it_cannot_swing_is_refused_and_changes_nothing() {
    let mut s = session_with(vec![Note::new(C4, EIGHTH, EIGHTH, 100)]);
    let before = summary(s.project());
    let notes = refs(s.project());

    let refused = s.edit(vec![Command::SwingNotes { notes, step_ticks: QUARTER, percent: 60 }]).unwrap_err();

    assert!(matches!(refused, CommandError::BadSwing(_)), "{refused:?}");
    assert!(refused.to_string().contains("1/8 or 1/16"), "{refused}");
    assert_eq!(summary(s.project()), before);
}

fn one_clip_of(length: u64, notes: Vec<Note>, placed_at: &[u64], meter: TimeSignature) -> Session {
    let mut p = saw_core::Project::new(120.0, meter);
    let clip = p.add_clip(Clip::midi(length, notes));
    let track = p.add_track("Synth");
    for at in placed_at {
        p.place_clip(track, clip, *at);
    }
    Session::new(p)
}

fn synth_bars(start_bar: u32, end_bar: u32) -> TransformTarget<'static> {
    TransformTarget::Bars { track: "Synth", start_bar, end_bar, pitches: "" }
}

#[test]
fn a_note_heard_in_two_places_swings_alike_in_both() {
    let mut s = one_clip_of(BAR, vec![Note::new(C4, EIGHTH, EIGHTH, 100)], &[0, BAR], TimeSignature::new(4, 4));

    let id = s.transform_notes(synth_bars(1, 2), swing(EIGHTH, 60)).unwrap().id;
    s.accept(id).unwrap();

    assert_eq!(summary(s.project()).iter().map(|n| n.1).collect::<Vec<_>>(), [576, BAR + 576]);
}

#[test]
fn in_seven_eight_pairs_start_again_each_bar_and_the_seventh_eighth_stays_straight() {
    const BAR_OF_SEVEN_EIGHTHS: u64 = 7 * EIGHTH;
    let eighths = (0..14).map(|n| Note::new(C4, n * EIGHTH, SIXTEENTH, 100)).collect();
    let mut s = one_clip_of(2 * BAR_OF_SEVEN_EIGHTHS, eighths, &[0], TimeSignature::new(7, 8));

    s.transform_notes(synth_bars(1, 2), swing(EIGHTH, 60)).unwrap();

    let in_each_bar: Vec<u64> = [0, 576, 960, 960 + 576, 1920, 1920 + 576, 2880].to_vec();
    let expected: Vec<u64> = in_each_bar.iter().chain(&in_each_bar).enumerate().map(|(n, at)| if n < 7 { *at } else { BAR_OF_SEVEN_EIGHTHS + at }).collect();
    assert_eq!(summary(&s.audible()).iter().map(|n| n.1).collect::<Vec<_>>(), expected);
}

#[test]
fn a_swung_point_past_the_clips_end_sends_the_note_to_the_pairs_start_instead() {
    let mut s = one_clip_of(3_450, vec![Note::new(C4, 3_400, 40, 100)], &[0], TimeSignature::new(4, 4));

    s.transform_notes(synth_bars(1, 1), swing(EIGHTH, 60)).unwrap();

    assert_eq!(summary(&s.audible()).iter().map(|n| (n.1, n.2)).collect::<Vec<_>>(), [(3 * QUARTER, 3_440 - 3 * QUARTER)]);
}
