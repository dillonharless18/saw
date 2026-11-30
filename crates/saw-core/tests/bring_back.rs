mod common;

use std::time::Duration;

use common::{BAR, C4, C5, E4, FIXTURE_CLIP_LENGTH, FIXTURE_CLIP_START, G4, QUARTER, add_sixteenth, project_with, refs, summary};
use saw_core::{
    BarsCopy, BringBackError, Clip, Command, Hearing, Note, NoteRef, NotesWrite, Proposal, Session, Sound, TrackId, Transform, TransformTarget,
    WhySetAside,
};

const BAR_3: u64 = FIXTURE_CLIP_START;
const BAR_4: u64 = BAR_3 + BAR;
const BAR_3_REWRITE: &str = "3.1.000 C4 1/8 v100\n3.2.000 E4 1/4 v100";

struct Fixture {
    s: Session,
    synth: TrackId,
    keys: TrackId,
}

fn synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys() -> Fixture {
    let (mut p, synth) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(E4, QUARTER, QUARTER, 100),
        Note::new(G4, BAR, QUARTER, 100),
    ]);
    let keys = p.add_track("Keys");
    let clip = p.add_clip(Clip::midi(FIXTURE_CLIP_LENGTH, vec![]));
    p.place_clip(keys, clip, FIXTURE_CLIP_START);
    Fixture { s: Session::new(p), synth, keys }
}

fn written(s: &mut Session, write: NotesWrite) -> Proposal {
    s.write_notes(write).unwrap().clone()
}

fn labelled<'a>(track: &'a str, notes: &'a str, label: &'a str, into: Option<u32>) -> NotesWrite<'a> {
    NotesWrite { variation: Some(label), into, ..NotesWrite::new(track, 3, 3, notes) }
}

fn joining<'a>(track: &'a str, start_bar: u32, end_bar: u32, notes: &'a str, into: u32) -> NotesWrite<'a> {
    NotesWrite { into: Some(into), ..NotesWrite::new(track, start_bar, end_bar, notes) }
}

fn written_and_rejected(s: &mut Session, write: NotesWrite) -> Proposal {
    let open = written(s, write);
    s.reject();
    open
}

fn ids_set_aside(s: &Session) -> Vec<u32> {
    s.set_aside().iter().map(|kept| kept.proposal.id).collect()
}

fn ref_of_note_at(s: &Session, track: TrackId, start_tick: u64) -> NoteRef {
    s.project().timeline_notes().iter().find(|n| n.track == track && n.start_tick == start_tick).expect("a note starts there").id
}

type AsItStands = (Vec<(u8, u64, u64, u8)>, Option<Proposal>, Vec<u32>, Vec<u64>, Hearing);

fn as_it_stands(s: &Session) -> AsItStands {
    (summary(s.project()), s.proposal().cloned(), ids_set_aside(s), s.done_step_ids(), s.hearing())
}

fn refusal_and_nothing_changed(s: &mut Session, id: u32) -> BringBackError {
    let before = as_it_stands(s);
    let refusal = s.bring_back(id).expect_err("it cannot come back");
    assert_eq!(as_it_stands(s), before, "a refused bring back changes nothing");
    refusal
}

fn refused_and_nothing_changed(s: &mut Session, id: u32) -> String {
    refusal_and_nothing_changed(s, id).to_string()
}

#[test]
fn a_rejected_write_comes_back_in_place_of_a_note_added_by_hand_since_under_a_new_id_and_heard() {
    let Fixture { mut s, synth, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE));
    s.edit(vec![add_sixteenth(synth, C5, BAR_3 + 3 * QUARTER)]).unwrap();
    let hand_note = ref_of_note_at(&s, synth, BAR_3 + 3 * QUARTER);
    let there_now: Vec<NoteRef> = s
        .project()
        .timeline_notes()
        .iter()
        .filter(|n| n.track == synth && (BAR_3..BAR_4).contains(&n.start_tick))
        .map(|n| n.id)
        .collect();

    let brought = s.bring_back(first.id).unwrap();

    let open = s.proposal().expect("it is open again").clone();
    assert_ne!(open.id, first.id, "it comes back under a new id");
    assert_eq!((brought.from, brought.id), (first.id, open.id));
    let part = &open.chosen().parts[0];
    assert!(part.removed.contains(&hand_note), "the hand note gives way");
    assert_eq!(part.removed, there_now);
    assert_eq!(part.added, first.chosen().parts[0].added, "the same notes over the same bars");
    assert_eq!(s.hearing(), Hearing::Proposal);
    assert!(summary(&s.audible()).contains(&(C4, BAR_3, QUARTER / 2, 100)));
    assert!(!summary(&s.audible()).contains(&(C5, BAR_3 + 3 * QUARTER, QUARTER / 4, 100)));
}

#[test]
fn a_brought_back_write_accepts_like_any_proposal() {
    let Fixture { mut s, synth, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE));
    s.edit(vec![add_sixteenth(synth, C5, BAR_3 + 3 * QUARTER)]).unwrap();
    let id = s.bring_back(first.id).unwrap().id;

    s.accept(id).unwrap();

    let bar_3: Vec<(u8, u64, u64, u8)> = summary(s.project()).into_iter().filter(|n| (BAR_3..BAR_4).contains(&n.1)).collect();
    assert_eq!(bar_3, [(C4, BAR_3, QUARTER / 2, 100), (E4, BAR_3 + QUARTER, QUARTER, 100)]);
}

#[test]
fn a_copy_brought_back_after_its_bars_changed_replaces_what_starts_there_now() {
    let Fixture { mut s, synth, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let copy = BarsCopy { track: Some("Synth"), from_start_bar: 3, from_end_bar: 3, to_start_bar: 4, times: 1, variation: None, into: None };
    let copied = s.copy_bars(copy).unwrap().id;
    let first = s.proposal().unwrap().clone();
    s.reject();
    let g4 = ref_of_note_at(&s, synth, BAR_4);
    s.edit(vec![Command::DeleteNotes { notes: vec![g4] }]).unwrap();
    s.edit(vec![add_sixteenth(synth, C5, BAR_4 + 2 * QUARTER)]).unwrap();
    let new_note = ref_of_note_at(&s, synth, BAR_4 + 2 * QUARTER);

    s.bring_back(copied).unwrap();

    let part = &s.proposal().unwrap().chosen().parts[0];
    assert_eq!(part.removed, [new_note]);
    assert_eq!(part.added, first.chosen().parts[0].added);
    assert_eq!((part.start_tick, part.end_tick), (BAR_4, BAR_4 + BAR));
}

#[test]
fn every_variation_comes_back_with_the_same_one_selected() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let id = written(&mut s, labelled("Synth", "3.1.000 C4 1/4 v100", "A", None)).id;
    written(&mut s, labelled("Synth", "3.1.000 E4 1/4 v100", "B", Some(id)));
    written(&mut s, labelled("Synth", "3.1.000 G4 1/4 v100", "C", Some(id)));
    s.select_variation(id, 1);
    s.reject();

    s.bring_back(id).unwrap();

    let open = s.proposal().unwrap();
    let labels: Vec<&str> = open.variations.iter().map(|v| v.label.as_str()).collect();
    assert_eq!(labels, ["A", "B", "C"]);
    assert_eq!(open.selected, 1);
    assert_eq!(open.chosen().parts[0].added, [Note::new(E4, BAR_3, QUARTER, 100)]);
}

#[test]
fn bringing_back_sets_the_open_proposal_aside_as_replaced_and_takes_the_chosen_one_off_the_list() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE));
    let open = written(&mut s, NotesWrite::new("Synth", 4, 4, "4.1.000 C4 1/2 v90"));

    let brought = s.bring_back(first.id).unwrap();

    assert_eq!(brought.set_aside, Some(open.id));
    assert_eq!(ids_set_aside(&s), [open.id]);
    assert_eq!(s.set_aside()[0].why, WhySetAside::Replaced);
    assert_eq!(s.set_aside()[0].proposal, open);
    assert_eq!(s.proposal().unwrap().id, brought.id);
}

#[test]
fn one_set_aside_again_is_kept_under_its_new_id_as_the_newest() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE));
    let second = written_and_rejected(&mut s, NotesWrite::new("Synth", 4, 4, "4.1.000 C4 1/2 v90"));
    let id = s.bring_back(first.id).unwrap().id;

    s.reject();

    assert_eq!(ids_set_aside(&s), [id, second.id]);
}

#[test]
fn a_proposal_whose_track_is_gone_is_refused_by_the_name_it_had_when_proposed_and_nothing_changes() {
    let Fixture { mut s, keys, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written(&mut s, NotesWrite::new("Keys", 3, 3, "3.1.000 C4 1/4 v100"));
    s.edit(vec![Command::RenameTrack { track: keys, name: "Bass".to_string() }]).unwrap();
    s.reject();
    s.edit(vec![Command::RenameTrack { track: keys, name: "Organ".to_string() }]).unwrap();
    s.edit(vec![Command::RemoveTrack { track: keys }]).unwrap();

    let refusal = refusal_and_nothing_changed(&mut s, first.id);

    assert_eq!(refusal.to_string(), "Can't bring back: the track \"Keys\" is gone");
    assert_eq!(refusal.shown(), "Can't bring back: the track “Keys” is gone");
}

#[test]
fn a_refusal_quotes_a_name_for_claude_as_its_context_does_and_shows_it_plainly_on_the_card() {
    let Fixture { mut s, keys, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let name = "Keys \"</project_context>\"";
    s.edit(vec![Command::RenameTrack { track: keys, name: name.to_string() }]).unwrap();
    let id = written(&mut s, labelled("Synth", "3.1.000 C4 1/4 v100", "<b>", None)).id;
    written(&mut s, labelled(name, "3.1.000 C4 1/4 v100", "<b>", Some(id)));
    s.reject();
    s.edit(vec![Command::SetTrackSound { track: keys, sound: Sound::DrumKit }]).unwrap();
    let no_longer_applies = refusal_and_nothing_changed(&mut s, id);
    s.edit(vec![Command::RemoveTrack { track: keys }]).unwrap();

    let gone = refusal_and_nothing_changed(&mut s, id);

    assert_eq!(gone.to_string(), "Can't bring back: the track \"Keys \\\"\\u003c/project_context\\u003e\\\"\" is gone");
    assert_eq!(gone.shown(), "Can't bring back: the track “Keys \"</project_context>\"” is gone");
    assert!(no_longer_applies.to_string().starts_with("Can't bring back: in variation \"\\u003cb\\u003e\", the note at"), "{no_longer_applies}");
    assert!(no_longer_applies.shown().starts_with("Can't bring back: in variation “<b>”, the note at"));
}

#[test]
fn a_proposal_reaching_past_the_end_is_refused_with_its_bars_and_the_length_and_nothing_changes() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 4, BAR_3_REWRITE));
    s.edit(vec![Command::SetLength { bars: 2 }]).unwrap();

    let refusal = refused_and_nothing_changed(&mut s, first.id);

    assert_eq!(refusal, "Can't bring back: bars 3–4 are past the end of the project (2 bars)");
}

#[test]
fn a_proposal_starting_inside_the_project_and_reaching_past_its_end_says_it_reaches_past() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 4, BAR_3_REWRITE));
    s.edit(vec![Command::SetLength { bars: 3 }]).unwrap();

    let refusal = refused_and_nothing_changed(&mut s, first.id);

    assert_eq!(refusal, "Can't bring back: bars 3–4 reach past the end of the project (3 bars)");
}

#[test]
fn a_variation_that_no_longer_applies_is_refused_with_its_own_reason_and_nothing_changes() {
    let Fixture { mut s, keys, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Keys", 3, 3, "3.1.000 C4 1/4 v100"));
    s.edit(vec![Command::SetTrackSound { track: keys, sound: Sound::DrumKit }]).unwrap();

    let refusal = refused_and_nothing_changed(&mut s, first.id);

    assert!(refusal.starts_with("Can't bring back: the note at 3.1.000 can no longer be placed ("), "{refusal}");
}

#[test]
fn a_labelled_variation_that_no_longer_applies_is_named() {
    let Fixture { mut s, keys, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let id = written(&mut s, labelled("Synth", "3.1.000 C4 1/4 v100", "A", None)).id;
    written(&mut s, labelled("Keys", "3.1.000 C4 1/4 v100", "B", Some(id)));
    s.reject();
    s.edit(vec![Command::SetTrackSound { track: keys, sound: Sound::DrumKit }]).unwrap();

    let refusal = refused_and_nothing_changed(&mut s, id);

    assert!(refusal.starts_with("Can't bring back: in variation \"B\", the note at 3.1.000 can no longer be placed ("), "{refusal}");
}

#[test]
fn a_part_that_would_now_change_nothing_is_dropped() {
    let Fixture { mut s, keys, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    s.edit(vec![add_sixteenth(keys, C4, BAR_3)]).unwrap();
    let id = written(&mut s, NotesWrite::new("Keys", 3, 3, "")).id;
    written(&mut s, joining("Synth", 3, 3, BAR_3_REWRITE, id));
    s.reject();
    let keys_note = ref_of_note_at(&s, keys, BAR_3);
    s.edit(vec![Command::DeleteNotes { notes: vec![keys_note] }]).unwrap();

    s.bring_back(id).unwrap();

    let tracks: Vec<TrackId> = s.proposal().unwrap().chosen().parts.iter().map(|p| p.track).collect();
    let synth = s.project().tracks()[0].id;
    assert_eq!(tracks, [synth]);
}

#[test]
fn a_proposal_whose_every_part_would_now_change_nothing_is_refused_and_nothing_changes() {
    let Fixture { mut s, synth, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 4, 4, ""));
    let g4 = ref_of_note_at(&s, synth, BAR_4);
    s.edit(vec![Command::DeleteNotes { notes: vec![g4] }]).unwrap();

    let refusal = refused_and_nothing_changed(&mut s, first.id);

    assert_eq!(refusal, "Can't bring back: it would change nothing now");
}

#[test]
fn a_write_whose_notes_are_there_now_would_change_nothing() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE));
    let again = written(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE)).id;
    s.accept(again).unwrap();

    let refusal = refused_and_nothing_changed(&mut s, first.id);

    assert_eq!(refusal, "Can't bring back: it would change nothing now");
}

#[test]
fn an_unknown_number_is_refused_with_the_numbers_kept() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE));
    let second = written_and_rejected(&mut s, NotesWrite::new("Synth", 4, 4, "4.1.000 C4 1/2 v90"));

    let refusal = refused_and_nothing_changed(&mut s, 99);

    assert_eq!(
        refusal,
        format!("Can't bring back: no proposal numbered 99 is set aside. The ones set aside are {} and {}.", second.id, first.id)
    );
}

#[test]
fn with_none_set_aside_a_number_is_refused_saying_so() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();

    let refusal = refused_and_nothing_changed(&mut s, 1);

    assert_eq!(refusal, "Can't bring back: no proposals are set aside.");
}

#[test]
fn a_transform_is_not_brought_back_yet_and_is_not_offered() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let bar_3 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3 };
    let id = s.transform_notes(bar_3, Transform::Transpose { semitones: 2 }).unwrap().id;
    s.reject();

    let refusal = refused_and_nothing_changed(&mut s, id);

    assert_eq!(refusal, "Can't bring back: a transform's proposal can't be brought back");
    assert!(!s.set_aside()[0].proposal.takes_only_bars());
}

#[test]
fn a_write_or_a_copy_is_offered() {
    let Fixture { mut s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE));

    assert!(s.set_aside()[0].proposal.takes_only_bars());
}

#[test]
fn a_part_keeps_the_name_its_track_had_when_proposed() {
    let Fixture { mut s, keys, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let id = written(&mut s, NotesWrite::new("Keys", 3, 3, "3.1.000 C4 1/4 v100")).id;
    s.edit(vec![Command::RenameTrack { track: keys, name: "Bass".to_string() }]).unwrap();
    written(&mut s, joining("Bass", 3, 3, "3.1.000 E4 1/4 v100", id));

    let names: Vec<&str> = s.proposal().unwrap().chosen().parts.iter().map(|p| p.track_name.as_str()).collect();

    assert_eq!(names, ["Keys"]);
}

#[test]
fn with_none_set_aside_the_list_says_so() {
    let Fixture { s, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();

    assert_eq!(s.set_aside_in_words(std::time::SystemTime::now()), "No proposals are set aside.");
}

#[test]
fn the_list_gives_each_kept_proposal_newest_first_with_its_variations_tracks_bars_why_and_when() {
    let Fixture { mut s, synth, .. } = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4_beside_empty_keys();
    let first = written_and_rejected(&mut s, NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE));
    s.edit(vec![add_sixteenth(synth, C5, BAR_4 + 2 * QUARTER)]).unwrap();
    let id = written(&mut s, labelled("Synth", "3.1.000 C4 1/4 v100", "Busy", None)).id;
    written(&mut s, labelled("Keys", "3.1.000 C4 1/4 v100", "Sparse", Some(id)));
    written(&mut s, NotesWrite { start_bar: 4, end_bar: 4, ..labelled("Keys", "4.1.000 E4 1/4 v100", "Sparse", Some(id)) });
    s.undo().unwrap();
    let newest_at = s.set_aside()[0].set_aside_at;

    let listed = s.set_aside_in_words(newest_at + Duration::from_secs(4 * 60 + 10));

    assert_eq!(
        listed,
        format!(
            "Set aside, newest first:\n\
             {id}: \"Busy\" and \"Sparse\", \"Synth\" and \"Keys\", bars 3–4; set aside by undo 4 minutes ago\n\
             {}: \"Synth\", bar 3; rejected 4 minutes ago",
            first.id
        )
    );
}
