use std::num::NonZeroU64;

use crate::common;

use common::{BAR, C4, E4, QUARTER, SIXTEENTH, add_a_quarter_by_hand, four_four_bars_long, ref_of_note_at};
use saw_core::{Command, CopyError, NoteRef, NotesCopy, Session, Sound, TrackId, TrackKind};

const AT_2_1_060: u64 = BAR + 60;
const AT_2_1_360: u64 = BAR + 360;
const AT_6_1_060: u64 = 5 * BAR + 60;
const STRAIGHT_AFTER_THE_SELECTION: u32 = 0;
const A_SIXTEENTH: NonZeroU64 = NonZeroU64::new(SIXTEENTH).unwrap();
const SNARE: u8 = 38;

struct Selected {
    session: Session,
    synth: TrackId,
    strings: TrackId,
    notes: Vec<NoteRef>,
    hits: Vec<NoteRef>,
}

fn a_synth_figure_and_a_snare_hit_selected_from_2_1_060() -> Selected {
    let mut project = four_four_bars_long(8);
    let synth = project.add_track_playing("Synth", Sound::Synth);
    let strings = project.add_track_playing("Strings", Sound::Synth);
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let mut session = Session::new(project);
    add_a_quarter_by_hand(&mut session, synth, C4, AT_2_1_060);
    add_a_quarter_by_hand(&mut session, synth, E4, AT_2_1_360);
    add_a_quarter_by_hand(&mut session, drums, SNARE, AT_2_1_060);
    session.edit(vec![Command::AddTrack { name: "Vocals".to_string(), kind: TrackKind::Audio }]).expect("an audio track can be added");
    let notes = vec![ref_of_note_at(&session, synth, AT_2_1_060), ref_of_note_at(&session, synth, AT_2_1_360)];
    let hits = vec![ref_of_note_at(&session, drums, AT_2_1_060)];
    Selected { session, synth, strings, notes, hits }
}

fn copy_of<'a>(notes: &'a [NoteRef], to_track: &'a str, to_start_bar: u32) -> NotesCopy<'a> {
    NotesCopy {
        notes,
        grid_ticks: A_SIXTEENTH,
        track: None,
        to_track: Some(to_track),
        to_start_bar,
        to_beat: 0,
        times: 1,
        variation: None,
        into: None,
        summary: "",
    }
}

fn starts_on(s: &Session, track: TrackId) -> Vec<(u8, u64)> {
    s.project().timeline_notes().iter().filter(|n| n.track == track).map(|n| (n.pitch, n.start_tick)).collect()
}

#[test]
fn a_selection_copied_to_bar_6_of_another_track_lands_there_as_paste_places_it_and_leaves_its_own_track_alone() {
    let Selected { mut session, synth, strings, notes, .. } = a_synth_figure_and_a_snare_hit_selected_from_2_1_060();
    let synth_before = starts_on(&session, synth);

    let copied = session.copy_notes(copy_of(&notes, "Strings", 6)).unwrap();
    session.accept(copied.id).unwrap();

    assert_eq!(copied.copied_from.as_deref(), Some("Synth"));
    assert_eq!(copied.filled, vec![("Strings".to_string(), 2)]);
    assert_eq!(starts_on(&session, strings), [(C4, AT_6_1_060), (E4, AT_6_1_060 + AT_2_1_360 - AT_2_1_060)]);
    assert_eq!(starts_on(&session, synth), synth_before);
}

#[test]
fn a_selection_copied_straight_after_itself_onto_another_track_lands_there_just_after_its_stretch() {
    let Selected { mut session, strings, notes, .. } = a_synth_figure_and_a_snare_hit_selected_from_2_1_060();
    let stretch = AT_2_1_360 + QUARTER - AT_2_1_060;
    let spaced = stretch.div_ceil(SIXTEENTH) * SIXTEENTH;

    let copied = session.copy_notes(copy_of(&notes, "Strings", STRAIGHT_AFTER_THE_SELECTION)).unwrap();
    session.accept(copied.id).unwrap();

    assert_eq!(starts_on(&session, strings), [(C4, AT_2_1_060 + spaced), (E4, AT_2_1_360 + spaced)]);
}

#[test]
fn a_selection_copied_onto_its_own_bars_of_another_track_is_not_refused_as_landing_on_the_selection() {
    let Selected { mut session, strings, notes, .. } = a_synth_figure_and_a_snare_hit_selected_from_2_1_060();

    let copied = session.copy_notes(copy_of(&notes, "Strings", 2)).unwrap();
    session.accept(copied.id).unwrap();

    assert_eq!(starts_on(&session, strings), [(C4, AT_2_1_060), (E4, AT_2_1_360)]);
}

#[test]
fn a_selection_copied_to_an_audio_track_is_refused_with_the_words_any_note_write_there_gets() {
    let Selected { mut session, notes, .. } = a_synth_figure_and_a_snare_hit_selected_from_2_1_060();

    let refused = session.copy_notes(copy_of(&notes, "Vocals", 6)).unwrap_err().to_string();

    assert_eq!(refused, "nothing was copied: \"Vocals\" is an audio track: it holds no notes, so it stays empty until audio is imported");
    assert!(session.proposal().is_none());
}

#[test]
fn a_selection_is_refused_between_a_drum_kit_and_a_pitched_track_either_way() {
    let Selected { mut session, notes, hits, .. } = a_synth_figure_and_a_snare_hit_selected_from_2_1_060();

    let pitches_onto_the_kit = session.copy_notes(copy_of(&notes, "Drums", 6)).unwrap_err();
    let hits_onto_pitches = session.copy_notes(copy_of(&hits, "Strings", 6)).unwrap_err();

    assert!(matches!(pitches_onto_the_kit, CopyError::AcrossTheKit { .. }), "{pitches_onto_the_kit:?}");
    assert!(matches!(hits_onto_pitches, CopyError::AcrossTheKit { .. }), "{hits_onto_pitches:?}");
}

#[test]
fn a_selection_copied_to_its_own_track_named_as_to_track_is_still_refused_landing_on_itself() {
    let Selected { mut session, notes, .. } = a_synth_figure_and_a_snare_hit_selected_from_2_1_060();

    let refused = session.copy_notes(copy_of(&notes, "Synth", 2)).unwrap_err();

    assert!(matches!(refused, CopyError::OntoTheSelection { .. }), "{refused:?}");
}
