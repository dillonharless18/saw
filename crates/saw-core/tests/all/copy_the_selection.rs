use std::num::NonZeroU64;

use crate::common;

use common::{BAR, C4, E4, EIGHTH, G4, QUARTER, SIXTEENTH, add_a_quarter_by_hand, clips_on_track, four_four_bars_long, ref_of_note_at};
use saw_core::{CopyError, NoteRef, NotesCopy, Session, TrackId};

const AT_2_1_060: u64 = BAR + 60;
const AT_2_1_360: u64 = BAR + 360;
const AT_6_1_000: u64 = 5 * BAR;
const AT_6_1_060: u64 = AT_6_1_000 + 60;
const A_SIXTEENTH: NonZeroU64 = NonZeroU64::new(SIXTEENTH).unwrap();

struct Selected {
    session: Session,
    synth: TrackId,
    bass: TrackId,
    notes: Vec<NoteRef>,
}

fn eight_bars_with_c4_and_e4_selected_from_2_1_060() -> Selected {
    let mut project = four_four_bars_long(8);
    let synth = project.add_track("Synth");
    let bass = project.add_track("Bass");
    let mut session = Session::new(project);
    add_a_quarter_by_hand(&mut session, bass, C4, 3 * BAR);
    add_a_quarter_by_hand(&mut session, synth, C4, AT_2_1_060);
    add_a_quarter_by_hand(&mut session, synth, E4, AT_2_1_360);
    let notes = vec![ref_of_note_at(&session, synth, AT_2_1_060), ref_of_note_at(&session, synth, AT_2_1_360)];
    Selected { session, synth, bass, notes }
}

fn copy_of(notes: &[NoteRef], to_start_bar: u32, to_beat: u32, times: u32) -> NotesCopy<'_> {
    NotesCopy {
        notes,
        grid_ticks: A_SIXTEENTH,
        track: None,
        to_track: None,
        to_start_bar,
        to_beat,
        times,
        variation: None,
        into: None,
        summary: "",
    }
}

fn starts_on(s: &Session, track: TrackId) -> Vec<(u8, u64)> {
    s.project().timeline_notes().iter().filter(|n| n.track == track).map(|n| (n.pitch, n.start_tick)).collect()
}

#[test]
fn at_a_sixteenth_grid_the_first_note_keeps_its_offset_from_its_grid_step_and_the_second_its_offset_from_the_first() {
    let Selected { mut session, synth, notes, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();

    let copied = session.copy_notes(copy_of(&notes, 6, 0, 1)).unwrap();
    session.accept(copied.id).unwrap();

    assert_eq!(
        starts_on(&session, synth),
        [(C4, AT_2_1_060), (E4, AT_2_1_360), (C4, AT_6_1_060), (E4, AT_6_1_060 + AT_2_1_360 - AT_2_1_060)],
        "2.1.060 lands on 6.1.060"
    );
}

#[test]
fn copies_go_back_to_back_spaced_by_the_selection_rounded_up_to_whole_grid_steps() {
    let Selected { mut session, synth, notes, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();
    let selection_long = AT_2_1_360 + QUARTER - AT_2_1_060;
    let apart = selection_long.div_ceil(SIXTEENTH) * SIXTEENTH;
    assert_eq!(apart, 6 * SIXTEENTH, "1260 ticks round up to six sixteenths");

    let copied = session.copy_notes(copy_of(&notes, 6, 0, 3)).unwrap();
    session.accept(copied.id).unwrap();

    let c4s: Vec<u64> = starts_on(&session, synth).into_iter().filter(|(pitch, _)| *pitch == C4).map(|(_, start)| start).collect();
    assert_eq!(c4s, [AT_2_1_060, AT_6_1_060, AT_6_1_060 + apart, AT_6_1_060 + 2 * apart]);
}

#[test]
fn a_copy_is_added_on_top_of_what_is_there() {
    let Selected { mut session, synth, notes, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();
    add_a_quarter_by_hand(&mut session, synth, G4, AT_6_1_000);

    let copied = session.copy_notes(copy_of(&notes, 6, 0, 1)).unwrap();

    assert!(copied.on_top);
    assert_eq!(copied.replaced, 0);
    session.accept(copied.id).unwrap();
    assert_eq!(starts_on(&session, synth).len(), 5, "the two selected, the G4 and the two copies");
}

#[test]
fn a_copy_that_would_overlap_the_selections_own_stretch_is_refused_in_words() {
    let Selected { mut session, notes, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();

    let refused = session.copy_notes(copy_of(&notes, 2, 2, 1)).unwrap_err();

    assert!(matches!(refused, CopyError::OntoTheSelection { .. }), "{refused:?}");
    assert_eq!(
        refused.to_string(),
        "nothing was copied: the copies would fill the stretch from 2.2.060 up to 2.3.360, which overlaps the selection \
         itself (the stretch from 2.1.060 up to 2.2.360). Copy it to a place that starts after the selection ends, or to \
         copies that end before it starts."
    );
    assert!(session.proposal().is_none());
}

#[test]
fn into_a_bar_with_no_clip_the_clip_is_made_on_accept() {
    let Selected { mut session, synth, notes, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();
    let in_bar_6 = |s: &Session| clips_on_track(s.project(), synth).iter().any(|on| (on.placement.start_tick..on.placement.start_tick + on.clip.length_ticks).contains(&AT_6_1_060));
    assert!(!in_bar_6(&session));

    let copied = session.copy_notes(copy_of(&notes, 6, 0, 1)).unwrap();
    assert!(!in_bar_6(&session), "a proposal makes no clip");
    session.accept(copied.id).unwrap();

    assert!(in_bar_6(&session));
}

#[test]
fn nothing_selected_is_refused_suggesting_bars() {
    let Selected { mut session, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();

    let refused = session.copy_notes(copy_of(&[], 6, 0, 1)).unwrap_err();

    assert_eq!(refused, CopyError::NothingSelected);
    assert!(refused.to_string().contains("source \"bars\""));
}

#[test]
fn a_selection_on_several_tracks_or_a_track_not_the_selections_is_refused() {
    let Selected { mut session, bass, notes, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();
    let on_two_tracks = [notes.clone(), vec![ref_of_note_at(&session, bass, 3 * BAR)]].concat();

    assert_eq!(session.copy_notes(copy_of(&on_two_tracks, 6, 0, 1)).unwrap_err(), CopyError::SelectionOnSeveralTracks);
    let elsewhere = session.copy_notes(NotesCopy { track: Some("Bass"), ..copy_of(&notes, 6, 0, 1) }).unwrap_err();
    assert_eq!(
        elsewhere.to_string(),
        "nothing was copied: the selection is on \"Synth\", not on \"Bass\", and track names the track the selection is on. Give track \"\" or \"Synth\", and to copy the selection onto \"Bass\", give it as to_track."
    );
    assert!(session.copy_notes(NotesCopy { track: Some("Synth"), ..copy_of(&notes, 6, 0, 1) }).is_ok());
}

#[test]
fn a_copy_past_the_end_of_the_project_is_refused() {
    let Selected { mut session, notes, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();

    let refused = session.copy_notes(copy_of(&notes, 8, 4, 1)).unwrap_err();

    assert!(matches!(refused, CopyError::BeyondProject { .. }), "{refused:?}");
}

#[test]
fn a_copy_whose_notes_end_inside_the_project_is_made_though_its_spacing_runs_past_the_end() {
    let Selected { mut session, synth, notes, .. } = eight_bars_with_c4_and_e4_selected_from_2_1_060();
    let c4_alone = [notes[0]];
    let a_half_note = NonZeroU64::new(2 * QUARTER).unwrap();
    let at_8_3_060 = 7 * BAR + 2 * QUARTER + 60;

    let copied = session.copy_notes(NotesCopy { grid_ticks: a_half_note, ..copy_of(&c4_alone, 8, 3, 1) }).unwrap();
    session.accept(copied.id).unwrap();

    assert!(starts_on(&session, synth).contains(&(C4, at_8_3_060)), "the C4 ends 900 ticks before the end, as paste would put it");
}

const AN_EIGHTH: NonZeroU64 = NonZeroU64::new(EIGHTH).unwrap();
const STRAIGHT_AFTER_THE_SELECTION: (u32, u32) = (0, 0);

fn a_selection_from_1_1_000_to_1_2_120() -> (Session, TrackId, Vec<NoteRef>) {
    let mut project = four_four_bars_long(4);
    let synth = project.add_track("Synth");
    let mut session = Session::new(project);
    add_a_quarter_by_hand(&mut session, synth, C4, 0);
    add_a_quarter_by_hand(&mut session, synth, E4, 120);
    let notes = vec![ref_of_note_at(&session, synth, 0), ref_of_note_at(&session, synth, 120)];
    (session, synth, notes)
}

fn duplicated(notes: &[NoteRef], times: u32) -> NotesCopy<'_> {
    let (to_start_bar, to_beat) = STRAIGHT_AFTER_THE_SELECTION;
    NotesCopy { grid_ticks: AN_EIGHTH, ..copy_of(notes, to_start_bar, to_beat, times) }
}

#[test]
fn bar_0_duplicates_the_selection_straight_after_itself_spaced_by_its_length_rounded_up_to_the_grid() {
    let (mut session, synth, notes) = a_selection_from_1_1_000_to_1_2_120();
    let at_1_2_480 = QUARTER + EIGHTH;

    let copied = session.copy_notes(duplicated(&notes, 1)).unwrap();
    session.accept(copied.id).unwrap();

    assert_eq!(starts_on(&session, synth), [(C4, 0), (E4, 120), (C4, at_1_2_480), (E4, at_1_2_480 + 120)], "1080 ticks round up to three eighths");
}

#[test]
fn bar_0_twice_makes_two_copies_evenly_spaced_after_the_selection() {
    let (mut session, synth, notes) = a_selection_from_1_1_000_to_1_2_120();
    let apart = 3 * EIGHTH;

    let copied = session.copy_notes(duplicated(&notes, 2)).unwrap();
    session.accept(copied.id).unwrap();

    let c4s: Vec<u64> = starts_on(&session, synth).into_iter().filter(|(pitch, _)| *pitch == C4).map(|(_, start)| start).collect();
    assert_eq!(c4s, [0, apart, 2 * apart]);
}

#[test]
fn bar_0_with_a_beat_is_refused_as_no_bar() {
    let (mut session, _, notes) = a_selection_from_1_1_000_to_1_2_120();

    let refused = session.copy_notes(copy_of(&notes, 0, 2, 1)).unwrap_err();

    assert!(matches!(refused, CopyError::Region(_)), "{refused:?}");
    assert!(session.proposal().is_none());
}
