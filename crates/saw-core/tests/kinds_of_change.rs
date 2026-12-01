mod common;

use common::{BAR, C4, C5, E4, EIGHTH, FIXTURE_CLIP_LENGTH, G4, OneClip, QUARTER, add_sixteenth, one_clip_project, project_with};
use saw_core::{
    BarsCopy, Clip, Command, Note, NoteRef, NotesWrite, Pad, Part, Session, Sound, TrackChange, TrackId, Transform, TransformTarget, Variation,
};

type Kinds = Vec<(&'static str, usize)>;

fn kinds(part: &Part) -> Kinds {
    part.changed.kinds.iter().map(|count| (count.kind.name, count.notes)).collect()
}

fn rows(variation: &Variation) -> Vec<(String, usize, Kinds)> {
    variation.parts_changed().map(|part| (part.track_name.clone(), part.changed.notes, kinds(part))).collect()
}

fn open_rows(s: &Session) -> Vec<(String, usize, Kinds)> {
    rows(s.proposal().expect("a proposal is open").chosen())
}

fn row(name: &str, notes: usize, kinds: &[(&'static str, usize)]) -> (String, usize, Kinds) {
    (name.to_string(), notes, kinds.to_vec())
}

fn synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4() -> Session {
    let (p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, QUARTER, QUARTER, 90), Note::new(G4, BAR, QUARTER, 100)]);
    Session::new(p)
}

fn bar_3_of(track: &str) -> TransformTarget<'_> {
    TransformTarget::Bars { track, start_bar: 3, end_bar: 3 }
}

fn ref_of_note_at(s: &Session, track: TrackId, start_tick: u64) -> NoteRef {
    s.project().timeline_notes().iter().find(|n| n.track == track && n.start_tick == start_tick).expect("a note starts there").id
}

const BAR_3: u64 = 2 * BAR;

#[test]
fn a_write_counts_its_new_notes_and_the_notes_it_replaces_but_not_a_note_written_again_as_it_was() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();

    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100\n3.3.000 G4 1/4 v100")).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 2, &[("new", 1), ("removed", 1)])]);
}

#[test]
fn a_write_that_only_clears_notes_counts_them_as_removed() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();

    s.write_notes(NotesWrite::new("Synth", 3, 3, "")).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 2, &[("removed", 2)])]);
}

#[test]
fn a_copy_counts_the_notes_it_lays_down_as_new() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    s.edit(vec![Command::SetLength { bars: 8 }]).unwrap();

    s.copy_bars(BarsCopy { track: Some("Synth"), from_start_bar: 3, from_end_bar: 3, to_start_bar: 5, times: 1, variation: None, into: None }).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 2, &[("new", 2)])]);
}

#[test]
fn a_transform_counts_only_the_notes_it_changes() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();

    s.transform_notes(bar_3_of("Synth"), Transform::SetVelocity { velocity: 100 }).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 1, &[("louder", 1)])]);
}

#[test]
fn each_transform_records_its_kind_of_change() {
    let cases: [(Transform, Kinds); 5] = [
        (Transform::Transpose { semitones: 2 }, vec![("transposed", 2)]),
        (Transform::Move { ticks: EIGHTH as i64 }, vec![("moved", 2)]),
        (Transform::ScaleLength { percent: 50 }, vec![("length", 2)]),
        (Transform::ChangeVelocity { amount: 10 }, vec![("louder", 2)]),
        (Transform::ChangeVelocity { amount: -10 }, vec![("quieter", 2)]),
    ];
    for (transform, expected) in cases {
        let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();

        s.transform_notes(bar_3_of("Synth"), transform).unwrap();

        assert_eq!(open_rows(&s), [("Synth".to_string(), 2, expected)], "{transform:?}");
    }
}

#[test]
fn a_pad_shift_on_a_kit_is_another_pad_not_a_transposition() {
    let mut s = Session::new(saw_core::Project::empty(saw_core::TimeSignature::new(4, 4)));
    s.edit(vec![Command::AddTrack { name: "Drums".to_string(), sound: Sound::DrumKit }]).unwrap();
    let drums = s.project().tracks()[1].id;
    s.edit(vec![add_sixteenth(drums, Pad::Kick.pitch(), 0), add_sixteenth(drums, Pad::Kick.pitch(), QUARTER)]).unwrap();

    s.transform_notes(TransformTarget::Bars { track: "Drums", start_bar: 1, end_bar: 1 }, Transform::ShiftPad { pads: 1 }).unwrap();

    assert_eq!(open_rows(&s), [row("Drums", 2, &[("pad", 2)])]);
}

#[test]
fn a_write_joining_the_open_proposal_counts_the_whole_part_again() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100\n3.2.000 E4 1/4 v90\n3.3.000 G4 1/4 v100")).unwrap().id;

    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Synth", 4, 4, "") }).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 2, &[("new", 1), ("removed", 1)])]);
}

#[test]
fn a_write_joining_the_open_proposal_over_the_same_bars_counts_only_what_the_part_now_holds() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.3.000 G4 1/4 v100")).unwrap().id;

    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100\n3.2.000 E4 1/4 v90") }).unwrap();

    assert_eq!(open_rows(&s), []);
}

#[test]
fn a_track_renamed_while_the_proposal_is_open_keeps_its_name_as_proposed() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    s.transform_notes(bar_3_of("Synth"), Transform::Transpose { semitones: 2 }).unwrap();

    s.change_track(TrackChange::Rename { track: "Synth", name: "Lead" }).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 2, &[("transposed", 2)])]);
}

#[test]
fn a_track_with_no_real_change_has_no_row_but_its_part_is_kept() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, QUARTER, QUARTER, 90)]);
    let keys = p.add_track("Keys");
    let clip = p.add_clip(Clip::midi(FIXTURE_CLIP_LENGTH, vec![]));
    p.place_clip(keys, clip, BAR_3);
    let mut s = Session::new(p);
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100\n3.2.000 E4 1/4 v90")).unwrap().id;

    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Keys", 3, 3, "3.1.000 C5 1/4 v100") }).unwrap();

    let chosen = s.proposal().unwrap().chosen();
    assert_eq!(chosen.parts.len(), 2);
    assert_eq!(rows(chosen), [row("Keys", 1, &[("new", 1)])]);
    assert_eq!(chosen.notes_changed(), 1);
    assert!(chosen.parts.iter().any(|part| part.track == keys));
}

#[test]
fn a_clip_heard_twice_has_its_notes_counted_once() {
    let OneClip { mut project, track, clip } = one_clip_project(Clip::midi(FIXTURE_CLIP_LENGTH, vec![Note::new(C4, 0, QUARTER, 100)]), 0);
    project.place_clip(track, clip, BAR_3);
    let mut s = Session::new(project);

    s.transform_notes(TransformTarget::Bars { track: "Synth", start_bar: 1, end_bar: 4 }, Transform::ChangeVelocity { amount: 10 }).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 1, &[("louder", 1)])]);
}

#[test]
fn a_transform_brought_back_counts_its_notes_as_they_are_now() {
    let (p, synth) = project_with([C4, E4, G4, C5].iter().zip(0..).map(|(&pitch, beat)| Note::new(pitch, beat * QUARTER, QUARTER, 100)).collect());
    let mut s = Session::new(p);
    let id = s.transform_notes(bar_3_of("Synth"), Transform::Transpose { semitones: 2 }).unwrap().id;
    s.reject();
    let c4 = ref_of_note_at(&s, synth, BAR_3);
    s.edit(vec![Command::MoveNotes { notes: vec![c4], delta_ticks: EIGHTH as i64, delta_pitch: 2 }]).unwrap();
    let e4 = ref_of_note_at(&s, synth, BAR_3 + QUARTER);
    s.edit(vec![Command::MoveNotes { notes: vec![e4], delta_ticks: 0, delta_pitch: 2 }]).unwrap();

    s.bring_back(id).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 3, &[("moved", 1), ("transposed", 2)])]);
}

#[test]
fn a_write_brought_back_counts_what_starts_in_its_bars_now() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    let synth = s.project().tracks()[0].id;
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100")).unwrap().id;
    s.reject();
    s.edit(vec![add_sixteenth(synth, G4, BAR_3 + 2 * QUARTER)]).unwrap();

    s.bring_back(id).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 2, &[("removed", 2)])]);
}

#[test]
fn claude_reads_the_rows_in_words_from_the_same_list_as_the_card() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100\n3.3.000 G4 1/4 v100")).unwrap();

    assert_eq!(s.proposal().unwrap().chosen().changes_in_words(), "\"Synth\": 2 note(s) (1 new, 1 removed)");
}

#[test]
fn a_proposal_that_changes_nothing_says_so_in_words() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/4 v100\n3.2.000 E4 1/4 v90")).unwrap();

    assert_eq!(s.proposal().unwrap().chosen().changes_in_words(), "no note changes");
}

#[test]
fn a_write_joining_a_transform_keeps_the_transformed_notes_paired_with_their_old_selves() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    let id = s.transform_notes(bar_3_of("Synth"), Transform::Transpose { semitones: 2 }).unwrap().id;

    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Synth", 4, 4, "") }).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 3, &[("removed", 1), ("transposed", 2)])]);
}

#[test]
fn a_joined_transform_brought_back_keeps_its_notes_paired() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    let id = s.transform_notes(bar_3_of("Synth"), Transform::Transpose { semitones: 2 }).unwrap().id;
    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Synth", 4, 4, "") }).unwrap();
    s.reject();

    s.bring_back(id).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 3, &[("removed", 1), ("transposed", 2)])]);
}

#[test]
fn the_cycle_adds_no_repeats_to_count() {
    let mut s = synth_with_c4_and_e4_in_bar_3_and_g4_in_bar_4();
    s.edit(vec![Command::SetLoop { start_tick: BAR_3, end_tick: BAR_3 + BAR }]).unwrap();

    s.transform_notes(TransformTarget::Bars { track: "Synth", start_bar: 1, end_bar: 4 }, Transform::ChangeVelocity { amount: 10 }).unwrap();

    assert_eq!(open_rows(&s), [row("Synth", 3, &[("louder", 3)])]);
}
