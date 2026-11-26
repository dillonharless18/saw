//! Proposals: an AI edit is held beside the project until it is accepted
//! or rejected. Observed through `Session`.

mod common;

use common::{BAR, C4, E4, project_with, refs, summary};
use saw_core::{BarsCopy, Command, CopyError, Hearing, Note, NotesWrite, Proposal, RegionError, Session, Sound, TrackId, WriteError};

const G4: u8 = 67;
const QUARTER: u64 = 960;
/// The fixture's clip sits at bar 3.
const BAR_3: u64 = 2 * BAR;

/// A session over the fixture: C4 and E4 in bar 3, G4 in bar 4, on track "Synth".
fn session() -> Session {
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(E4, QUARTER, QUARTER, 100),
        Note::new(G4, BAR, QUARTER, 100),
    ]);
    Session::new(p)
}

/// Write `notes` over bars `start_bar..=end_bar` of `track`.
fn write<'a>(
    s: &'a mut Session,
    track: &str,
    start_bar: u32,
    end_bar: u32,
    notes: &str,
) -> Result<&'a Proposal, WriteError> {
    s.write_notes(NotesWrite::new(track, start_bar, end_bar, notes))
}

const BAR_3_REWRITE: &str = "3.1.000 C4 1/8 v100\n3.1.480 D4 1/8 v90\n3.2.000 E4 1/4 v100";

#[test]
fn writing_notes_opens_a_proposal_and_leaves_the_project_alone() {
    let mut s = session();
    let before = summary(s.project());

    let proposal = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();

    assert_eq!(summary(s.project()), before);
    // It would replace the two notes that start in bar 3, and nothing in bar 4.
    assert_eq!(proposal.chosen().parts[0].removed, refs(s.project())[..2]);
    assert_eq!(
        proposal.chosen().parts[0].added,
        [
            Note::new(C4, BAR_3, 480, 100),
            Note::new(62, BAR_3 + 480, 480, 90),
            Note::new(E4, BAR_3 + QUARTER, QUARTER, 100),
        ]
    );
    assert_eq!((proposal.chosen().parts[0].start_tick, proposal.chosen().parts[0].end_tick), (BAR_3, BAR_3 + BAR));
    assert_eq!(s.proposal(), Some(&proposal));
}

#[test]
fn accepting_applies_the_proposal_as_one_undo_step() {
    let mut s = session();
    let before = summary(s.project());
    let id = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;

    let added = s.accept(id).unwrap().expect("a proposal was open");

    let after = vec![
        (C4, BAR_3, 480, 100),
        (62, BAR_3 + 480, 480, 90),
        (E4, BAR_3 + QUARTER, QUARTER, 100),
        (G4, BAR_3 + BAR, QUARTER, 100),
    ];
    assert_eq!(summary(s.project()), after);
    assert_eq!(added.len(), 3);
    assert_eq!(s.proposal(), None);

    // One step back is the music exactly as it was; one step forward, the proposal again.
    s.undo().unwrap();
    assert_eq!(summary(s.project()), before);
    assert_eq!(s.undo().unwrap(), None);
    s.redo().unwrap();
    assert_eq!(summary(s.project()), after);
}

#[test]
fn rejecting_leaves_the_project_and_the_undo_history_as_they_were() {
    let mut s = session();
    let first = refs(s.project())[0];
    s.edit(vec![Command::MoveNotes { notes: vec![first], delta_ticks: 0, delta_pitch: 1 }])
        .unwrap();
    let before = summary(s.project());
    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();

    assert!(s.reject());

    assert_eq!(s.proposal(), None);
    assert_eq!(summary(s.project()), before);
    // The hand edit is still the latest step, and it is still the only one.
    s.undo().unwrap();
    assert_eq!(summary(s.project())[0].0, C4);
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn with_no_proposal_open_accept_and_reject_do_nothing() {
    let mut s = session();
    let before = summary(s.project());
    assert_eq!(s.accept(1).unwrap(), None);
    assert!(!s.reject());
    assert_eq!(summary(s.project()), before);
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn a_hand_edit_undo_or_redo_rejects_an_open_proposal_first() {
    let mut s = session();
    let first = refs(s.project())[0];
    let nudge = || Command::MoveNotes { notes: vec![first], delta_ticks: 0, delta_pitch: 1 };

    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.edit(vec![nudge()]).unwrap();
    assert_eq!(s.proposal(), None);
    assert_eq!(summary(s.project())[0].0, C4 + 1); // the edit itself went through

    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.undo().unwrap();
    assert_eq!(s.proposal(), None);

    let overtaken = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;
    s.redo().unwrap();
    assert_eq!(s.proposal(), None);
    assert_eq!(s.accept(overtaken).unwrap(), None);
}

#[test]
fn an_undo_or_redo_with_nothing_to_take_back_still_rejects_an_open_proposal() {
    let mut s = session();

    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    assert_eq!(s.undo().unwrap(), None);
    assert_eq!(s.proposal(), None);

    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    assert_eq!(s.redo().unwrap(), None);
    assert_eq!(s.proposal(), None);
}

#[test]
fn a_new_proposal_replaces_the_open_one_under_a_new_id() {
    let mut s = session();
    let first = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;
    let second = write(&mut s, "Synth", 4, 4, "4.1.000 A4 1/2 v100").unwrap().clone();

    assert_ne!(first, second.id);
    assert_eq!(s.proposal(), Some(&second));
    // The first can no longer be accepted, and trying leaves the second open.
    assert_eq!(s.accept(first).unwrap(), None);
    assert_eq!(s.proposal(), Some(&second));
    assert!(s.accept(second.id).unwrap().is_some());
    // Only the second took effect: bar 3 is untouched.
    assert_eq!(
        summary(s.project()),
        [
            (C4, BAR_3, QUARTER, 100),
            (E4, BAR_3 + QUARTER, QUARTER, 100),
            (69, BAR_3 + BAR, 2 * QUARTER, 100),
        ]
    );
}

#[test]
fn writing_no_notes_proposes_clearing_the_bars() {
    let mut s = session();
    let proposal = write(&mut s, "Synth", 3, 4, "").unwrap().clone();
    assert_eq!(proposal.chosen().parts[0].removed.len(), 3);
    assert_eq!(proposal.chosen().parts[0].added, []);
    s.accept(proposal.id).unwrap();
    assert_eq!(summary(s.project()), []);

    // With the bars now empty, clearing them again would change nothing.
    let nothing = write(&mut s, "Synth", 3, 4, "\n").unwrap_err();
    assert!(matches!(nothing, WriteError::NothingToChange { .. }));
    assert_eq!(s.proposal(), None);
}

#[test]
fn a_write_that_cannot_be_used_explains_itself_and_changes_nothing() {
    let mut s = session();
    let open = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();
    let before = summary(s.project());

    let unknown_track = write(&mut s, "Bass", 3, 3, BAR_3_REWRITE).unwrap_err();
    assert!(matches!(unknown_track, WriteError::UnknownTrack { .. }));
    let message = unknown_track.to_string();
    assert!(message.contains("Bass") && message.contains("Synth"), "{message}");

    assert!(matches!(write(&mut s, "Synth", 3, 2, ""), Err(WriteError::Region(_))));

    let unreadable = write(&mut s, "Synth", 3, 3, "3.1.000 C4 1/4").unwrap_err();
    assert!(matches!(unreadable, WriteError::Notes(_)));
    assert!(unreadable.to_string().contains("line 1"));

    // A note that starts outside the bars being replaced.
    let outside = write(&mut s, "Synth", 3, 3, "3.1.000 C4 1/4 v100\n4.1.000 C4 1/4 v100").unwrap_err();
    assert!(matches!(outside, WriteError::OutsideBars { .. }));
    let message = outside.to_string();
    assert!(message.contains("4.1.000") && message.contains("bar 3"), "{message}");

    // Bars where the track has no clip to hold notes.
    let no_clip = write(&mut s, "Synth", 1, 1, "1.1.000 C4 1/4 v100").unwrap_err();
    assert!(matches!(no_clip, WriteError::Refused { .. }));
    assert!(no_clip.to_string().contains("1.1.000"), "{no_clip}");

    assert_eq!(summary(s.project()), before);
    assert_eq!(s.proposal(), Some(&open));
}

#[test]
fn a_proposal_only_replaces_notes_on_the_track_it_names() {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let bass_clip = p.add_clip(saw_core::Clip::midi(BAR, vec![Note::new(36, 0, QUARTER, 110)]));
    let bass = p.add_track("Bass");
    p.place_clip(bass, bass_clip, BAR_3);
    let mut s = Session::new(p);

    let id = write(&mut s, "Bass", 3, 3, "3.1.000 E1 1/2 v100").unwrap().id;
    s.accept(id).unwrap();

    // The synth's C4 in the same bar is untouched; the new note went to the bass clip.
    assert_eq!(summary(s.project()), [(28, BAR_3, 2 * QUARTER, 100), (C4, BAR_3, QUARTER, 100)]);
    assert_eq!(s.project().timeline_notes()[0].track, bass);
}

// --- Auditioning: hearing the original (A) or the proposal (B) before deciding. ---

/// The fixture after `BAR_3_REWRITE` is applied.
fn rewritten() -> Vec<(u8, u64, u64, u8)> {
    vec![
        (C4, BAR_3, 480, 100),
        (62, BAR_3 + 480, 480, 90),
        (E4, BAR_3 + QUARTER, QUARTER, 100),
        (G4, BAR_3 + BAR, QUARTER, 100),
    ]
}

#[test]
fn with_no_proposal_the_original_is_what_is_heard() {
    let mut s = session();
    let original = summary(s.project());
    assert_eq!(s.hearing(), Hearing::Original);
    assert_eq!(summary(&s.audible()), original);

    // There is nothing to flip to, or to choose.
    assert_eq!(s.toggle_hearing(), Hearing::Original);
    assert_eq!(s.hear(Hearing::Proposal), Hearing::Original);
    assert_eq!(summary(&s.audible()), original);
}

#[test]
fn a_new_proposal_is_heard_straight_away_while_the_project_stays_as_it_was() {
    let mut s = session();
    let original = summary(s.project());

    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();

    assert_eq!(s.hearing(), Hearing::Proposal);
    assert_eq!(summary(&s.audible()), rewritten());
    assert_eq!(summary(s.project()), original);
}

#[test]
fn flipping_goes_between_the_original_and_the_proposal() {
    let mut s = session();
    let original = summary(s.project());
    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();

    assert_eq!(s.toggle_hearing(), Hearing::Original);
    assert_eq!(summary(&s.audible()), original);

    assert_eq!(s.toggle_hearing(), Hearing::Proposal);
    assert_eq!(summary(&s.audible()), rewritten());

    // Choosing a side by name: asking twice for the same side stays there.
    assert_eq!(s.hear(Hearing::Original), Hearing::Original);
    assert_eq!(s.hear(Hearing::Original), Hearing::Original);
    assert_eq!(summary(&s.audible()), original);
    assert_eq!(s.hear(Hearing::Proposal), Hearing::Proposal);
    assert_eq!(summary(&s.audible()), rewritten());
}

#[test]
fn flipping_never_changes_the_project_the_proposal_or_the_undo_history() {
    let mut s = session();
    let original = summary(s.project());
    let proposal = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();

    for _ in 0..5 {
        s.toggle_hearing();
    }

    assert_eq!(summary(s.project()), original);
    assert_eq!(s.proposal(), Some(&proposal));
    assert_eq!(s.undo().unwrap(), None); // nothing was ever recorded
}

#[test]
fn the_audition_ends_when_the_proposal_does() {
    // Rejected: back to the original.
    let mut s = session();
    let original = summary(s.project());
    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.reject();
    assert_eq!(s.hearing(), Hearing::Original);
    assert_eq!(summary(&s.audible()), original);

    // Accepted while listening to the original: the project is now the proposal, and that is heard.
    let id = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;
    s.toggle_hearing();
    s.accept(id).unwrap();
    assert_eq!(s.hearing(), Hearing::Original);
    assert_eq!(summary(&s.audible()), rewritten());

    // Overtaken by a hand edit.
    let mut s = session();
    let first = refs(s.project())[0];
    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.edit(vec![Command::MoveNotes { notes: vec![first], delta_ticks: 0, delta_pitch: 1 }])
        .unwrap();
    assert_eq!(s.hearing(), Hearing::Original);
    assert_eq!(summary(&s.audible()), summary(s.project()));
}

#[test]
fn each_new_proposal_starts_on_the_proposal_side() {
    let mut s = session();
    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.toggle_hearing();
    assert_eq!(s.hearing(), Hearing::Original);

    write(&mut s, "Synth", 4, 4, "4.1.000 A4 1/2 v100").unwrap();
    assert_eq!(s.hearing(), Hearing::Proposal);

    // A write that fails leaves the side being heard alone.
    s.toggle_hearing();
    write(&mut s, "Nope", 4, 4, "").unwrap_err();
    assert_eq!(s.hearing(), Hearing::Original);
}

// --- Variations: one proposal can hold several alternatives; one is selected. ---

const BUSY: &str = "3.1.000 C4 1/8 v100\n3.1.480 D4 1/8 v90";
const SPARSE: &str = "3.1.000 C4 1/2 v100";
const HIGH: &str = "3.1.000 C5 1/4 v100";

/// Write `notes` over bar 3 of "Synth" as the variation `label`, into proposal `into` if it is open.
fn write_variation<'a>(
    s: &'a mut Session,
    label: &str,
    into: Option<u32>,
    notes: &str,
) -> Result<&'a Proposal, WriteError> {
    s.write_notes(NotesWrite {
        variation: Some(label),
        into,
        ..NotesWrite::new("Synth", 3, 3, notes)
    })
}

/// A session with three variations of bar 3 in one open proposal; returns its id.
fn with_three_variations() -> (Session, u32) {
    // (Each test below picks variations of this proposal by its id.)
    let mut s = session();
    let id = write_variation(&mut s, "busy", None, BUSY).unwrap().id;
    write_variation(&mut s, "sparse", Some(id), SPARSE).unwrap();
    write_variation(&mut s, "high", Some(id), HIGH).unwrap();
    (s, id)
}

fn labels(s: &Session) -> Vec<&str> {
    s.proposal().unwrap().variations.iter().map(|v| v.label.as_str()).collect()
}

/// The fixture with bar 3 replaced by `bar_3` (G4 in bar 4 stays).
fn with_bar_3(bar_3: Vec<(u8, u64, u64, u8)>) -> Vec<(u8, u64, u64, u8)> {
    let mut notes = bar_3;
    notes.push((G4, BAR_3 + BAR, QUARTER, 100));
    notes
}

#[test]
fn an_unlabelled_write_is_a_proposal_with_one_variation() {
    let mut s = session();
    let proposal = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    assert_eq!(proposal.variations.len(), 1);
    assert_eq!(proposal.selected, 0);
}

#[test]
fn labelled_writes_into_the_open_proposal_collect_as_its_variations() {
    let (s, id) = with_three_variations();
    let proposal = s.proposal().unwrap();

    assert_eq!(proposal.id, id);
    assert_eq!(labels(&s), ["busy", "sparse", "high"]);
    // The first stays selected, and it is what is heard, while the others arrive.
    assert_eq!(proposal.selected, 0);
    assert_eq!(s.hearing(), Hearing::Proposal);
    assert_eq!(
        summary(&s.audible()),
        with_bar_3(vec![(C4, BAR_3, 480, 100), (62, BAR_3 + 480, 480, 90)])
    );
    // Each variation removes the same two notes of bar 3 and brings its own.
    assert!(proposal.variations.iter().all(|v| v.parts[0].removed.len() == 2));
    assert_eq!(proposal.variations[2].parts[0].added, [Note::new(72, BAR_3, QUARTER, 100)]);
}

#[test]
fn selecting_a_variation_changes_what_is_shown_and_heard_but_not_the_project() {
    let (mut s, id) = with_three_variations();
    let original = summary(s.project());

    assert!(s.select_variation(id, 1));
    assert_eq!(s.proposal().unwrap().selected, 1);
    assert_eq!(summary(&s.audible()), with_bar_3(vec![(C4, BAR_3, 2 * QUARTER, 100)]));

    // Picking one while listening to the original switches to the proposal.
    s.hear(Hearing::Original);
    assert!(s.select_variation(id, 2));
    assert_eq!(s.hearing(), Hearing::Proposal);
    assert_eq!(summary(&s.audible()), with_bar_3(vec![(72, BAR_3, QUARTER, 100)]));

    assert_eq!(summary(s.project()), original);
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn selecting_a_variation_that_is_not_there_changes_nothing() {
    let (mut s, id) = with_three_variations();
    s.hear(Hearing::Original);

    assert!(!s.select_variation(id, 3));
    // A pick meant for a proposal that is no longer the open one.
    assert!(!s.select_variation(id + 1, 1));
    assert_eq!(s.proposal().unwrap().selected, 0);
    assert_eq!(s.hearing(), Hearing::Original);

    let mut none = session();
    assert!(!none.select_variation(1, 0));
}

#[test]
fn accepting_applies_only_the_selected_variation_as_one_undo_step() {
    let (mut s, id) = with_three_variations();
    let original = summary(s.project());
    s.select_variation(id, 1);

    s.accept(id).unwrap().expect("the proposal was open");

    assert_eq!(summary(s.project()), with_bar_3(vec![(C4, BAR_3, 2 * QUARTER, 100)]));
    assert_eq!(s.proposal(), None);
    s.undo().unwrap();
    assert_eq!(summary(s.project()), original);
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn writing_a_label_again_replaces_that_variation_in_place() {
    let (mut s, id) = with_three_variations();
    s.select_variation(id, 1);

    write_variation(&mut s, "sparse", Some(id), "3.1.000 E4 1/1 v100").unwrap();

    assert_eq!(labels(&s), ["busy", "sparse", "high"]);
    assert_eq!(s.proposal().unwrap().selected, 1);
    assert_eq!(s.proposal().unwrap().variations[1].parts[0].added, [Note::new(E4, BAR_3, 4 * QUARTER, 100)]);
}

#[test]
fn a_variation_for_a_proposal_that_is_not_open_starts_a_new_one() {
    // No target at all, or a target that has since gone: a fresh proposal either way.
    let (mut s, old) = with_three_variations();
    s.select_variation(old, 2);
    s.hear(Hearing::Original);

    let fresh = write_variation(&mut s, "again", None, SPARSE).unwrap().clone();
    assert_ne!(fresh.id, old);
    assert_eq!(labels(&s), ["again"]);
    assert_eq!(fresh.selected, 0);
    assert_eq!(s.hearing(), Hearing::Proposal);

    let newer = write_variation(&mut s, "b", Some(old), BUSY).unwrap().id;
    assert_ne!(newer, fresh.id);
    assert_eq!(labels(&s), ["b"]);
}

#[test]
fn a_write_with_no_label_is_not_put_among_variations_and_the_model_is_told_their_labels() {
    let (mut s, id) = with_three_variations();
    let before = s.proposal().unwrap().clone();

    let refused = s
        .write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Synth", 3, 3, SPARSE) })
        .unwrap_err();

    assert!(matches!(refused, WriteError::PlainAmongVariations { .. }), "{refused}");
    assert!(refused.to_string().contains(r#"offers variations ("busy", "sparse", "high")"#), "{refused}");
    assert_eq!(s.proposal(), Some(&before), "the variations are all still there");
    // Naming no proposal, the same write starts a new one in their place.
    let fresh = write(&mut s, "Synth", 3, 3, SPARSE).unwrap();
    assert_ne!(fresh.id, id);
    assert_eq!(fresh.variations.len(), 1);
}

#[test]
fn a_variation_that_cannot_be_used_leaves_the_others_as_they_were() {
    let (mut s, id) = with_three_variations();
    s.select_variation(id, 1);
    let before = s.proposal().unwrap().clone();

    write_variation(&mut s, "broken", Some(id), "3.1.000 H4 1/4 v100").unwrap_err();

    assert_eq!(s.proposal(), Some(&before));
}

#[test]
fn a_proposal_holds_at_most_nine_variations() {
    let mut s = session();
    let id = write_variation(&mut s, "1", None, BUSY).unwrap().id;
    for n in 2..=9 {
        write_variation(&mut s, &n.to_string(), Some(id), BUSY).unwrap();
    }

    let tenth = write_variation(&mut s, "10", Some(id), BUSY).unwrap_err();

    assert!(matches!(tenth, WriteError::TooManyVariations { .. }));
    assert!(tenth.to_string().contains('9'), "{tenth}");
    assert_eq!(s.proposal().unwrap().variations.len(), 9);
    // Correcting an existing one is still allowed.
    write_variation(&mut s, "9", Some(id), SPARSE).unwrap();
}

#[test]
fn variations_can_cover_different_bars() {
    let mut s = session();
    let id = write_variation(&mut s, "bar 3", None, SPARSE).unwrap().id;
    s.write_notes(NotesWrite {
        variation: Some("bar 4"),
        into: Some(id),
        ..NotesWrite::new("Synth", 4, 4, "4.1.000 A4 1/2 v100")
    })
    .unwrap();

    s.select_variation(id, 1);
    s.accept(id).unwrap();

    // Only bar 4 changed.
    assert_eq!(
        summary(s.project()),
        [
            (C4, BAR_3, QUARTER, 100),
            (E4, BAR_3 + QUARTER, QUARTER, 100),
            (69, BAR_3 + BAR, 2 * QUARTER, 100),
        ]
    );
}

#[test]
fn a_labelled_write_is_not_put_beside_a_plain_proposal_and_the_model_is_told_what_to_do() {
    // A plain write is one change, not the first of a set.
    let mut s = session();
    let plain = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;
    let before = s.proposal().unwrap().clone();

    let refused = write_variation(&mut s, "1", Some(plain), BUSY).unwrap_err();

    assert_eq!(refused, WriteError::VariationBesidePlain);
    assert!(refused.to_string().contains("To add to it, write with variation null"), "{refused}");
    assert_eq!(s.proposal(), Some(&before), "the open proposal is as it was");
    // Naming no proposal, the same write starts the set afresh.
    let set = write_variation(&mut s, "1", None, BUSY).unwrap().id;
    assert_ne!(set, plain);
    write_variation(&mut s, "2", Some(set), SPARSE).unwrap();
    assert_eq!(labels(&s), ["1", "2"]);
}

#[test]
fn a_blank_label_is_no_label() {
    let (mut s, id) = with_three_variations();

    // Not a fourth tab with an empty name: it is a plain write, which is not put among variations...
    let among = write_variation(&mut s, "  ", Some(id), SPARSE).unwrap_err();
    assert!(matches!(among, WriteError::PlainAmongVariations { .. }), "{among}");

    // ...and naming no proposal, a plain proposal of its own.
    let proposal = write_variation(&mut s, "  ", None, SPARSE).unwrap();
    assert_ne!(proposal.id, id);
    assert_eq!(proposal.variations.len(), 1);
}

#[test]
fn labels_are_trimmed_so_the_same_name_is_the_same_variation() {
    let (mut s, id) = with_three_variations();
    write_variation(&mut s, " sparse ", Some(id), HIGH).unwrap();
    assert_eq!(labels(&s), ["busy", "sparse", "high"]);
}

// --- What the model is told about an open proposal, with each question. ---

#[test]
fn the_chat_context_says_nothing_about_proposals_when_none_is_open() {
    let s = session();
    let context = s.chat_context(&[], None);
    assert!(context.contains("Nothing is selected."), "{context}");
    assert!(!context.to_lowercase().contains("proposal"), "{context}");
}

#[test]
fn the_chat_context_names_the_open_variations_and_the_one_selected() {
    let (mut s, id) = with_three_variations();
    s.select_variation(id, 1);
    let selection = [refs(s.project())[0]];

    let context = s.chat_context(&selection, None);

    assert!(context.contains("Selected: 1 note"), "{context}");
    assert!(
        context.contains(r#"variations "busy", "sparse", "high""#) && context.contains(r#"selected "sparse""#),
        "{context}"
    );
    assert!(context.contains("not been accepted"), "{context}");
}

#[test]
fn the_chat_context_mentions_an_open_plain_proposal_without_inventing_variations() {
    let mut s = session();
    write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    let context = s.chat_context(&[], None);
    assert!(context.contains("not been accepted"), "{context}");
    assert!(!context.contains("variations"), "{context}");
}

// --- One proposal over several tracks. ---

const BASS_LINE: &str = "3.1.000 C2 1/4 v100\n3.2.000 G2 1/4 v100";
const BEAT: &str = "3.1.000 kick 1/16 v110\n3.2.000 snare 1/16 v100\n3.3.000 kick 1/16 v110";
const C2: u8 = 36;

/// The fixture's session with a bass track ("Bass") and a drum track ("Drums") added, both empty.
fn with_bass_and_drums() -> (Session, TrackId, TrackId) {
    let mut s = session();
    for (name, sound) in [("Bass", Sound::Bass), ("Drums", Sound::DrumKit)] {
        s.edit(vec![Command::AddTrack {
            name: name.to_string(),
            sound,
        }])
        .unwrap();
    }
    let (bass, drums) = (s.project().tracks()[1].id, s.project().tracks()[2].id);
    (s, bass, drums)
}

/// Write `notes` over bar 3 of `track`, into proposal `into` if it is open: with a label, as that variation.
fn write_on<'a>(s: &'a mut Session, track: &str, label: Option<&str>, into: Option<u32>, notes: &str) -> Result<&'a Proposal, WriteError> {
    s.write_notes(NotesWrite {
        variation: label,
        into,
        ..NotesWrite::new(track, 3, 3, notes)
    })
}

/// How many notes each of the bass and the drums has.
fn notes_on(s: &Session, bass: TrackId, drums: TrackId) -> (usize, usize) {
    let notes = s.project().timeline_notes();
    let on = |track| notes.iter().filter(|n| n.track == track).count();
    (on(bass), on(drums))
}

/// The tracks the selected variation of the open proposal changes, in order.
fn tracks_changed(s: &Session) -> Vec<TrackId> {
    s.proposal().unwrap().chosen().parts.iter().map(|part| part.track).collect()
}

#[test]
fn a_write_for_another_track_joins_the_proposal_it_names_as_one_proposal_over_both() {
    let (mut s, bass, drums) = with_bass_and_drums();

    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    let joined = write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    assert_eq!(joined.id, id, "the same proposal");
    assert_eq!(joined.variations.len(), 1);
    assert_eq!(tracks_changed(&s), [drums, bass]);
    assert_eq!(notes_on(&s, bass, drums), (0, 0), "and the music is unchanged");
}

#[test]
fn a_plain_write_that_names_no_proposal_still_starts_a_new_one() {
    let (mut s, bass, _) = with_bass_and_drums();
    let first = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;

    let second = write_on(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    assert_ne!(second, first);
    assert_eq!(tracks_changed(&s), [bass]);
}

#[test]
fn a_proposal_over_two_tracks_is_heard_as_a_whole_on_either_side() {
    let (mut s, bass, drums) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();
    let heard = |s: &Session| {
        let notes = s.audible().timeline_notes();
        let on = |track| notes.iter().filter(|n| n.track == track).count();
        (on(bass), on(drums))
    };

    assert_eq!(heard(&s), (2, 3), "the proposal: both tracks' notes");
    s.hear(Hearing::Original);
    assert_eq!(heard(&s), (0, 0), "the original: neither's");
}

#[test]
fn accepting_a_proposal_over_two_tracks_is_one_undo_step_and_undo_takes_all_of_it_back() {
    let (mut s, bass, drums) = with_bass_and_drums();
    let steps_before = s.done_step_ids().len();
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    let added = s.accept(id).unwrap().unwrap();

    assert_eq!(added.len(), 5, "every note it added, on both tracks");
    assert_eq!(notes_on(&s, bass, drums), (2, 3));
    assert_eq!(s.done_step_ids().len(), steps_before + 1, "one step");
    s.undo().unwrap();
    assert_eq!(notes_on(&s, bass, drums), (0, 0));
    s.redo().unwrap();
    assert_eq!(notes_on(&s, bass, drums), (2, 3));
}

#[test]
fn rejecting_a_proposal_over_two_tracks_leaves_both_as_they_were() {
    let (mut s, bass, drums) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    assert!(s.reject());

    assert!(s.proposal().is_none());
    assert_eq!(notes_on(&s, bass, drums), (0, 0));
}

#[test]
fn a_hand_edit_on_a_track_the_proposal_does_not_change_still_discards_all_of_it() {
    let (mut s, _, _) = with_bass_and_drums();
    let synth = s.project().tracks()[0].id;
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    s.edit(vec![Command::AddNote {
        track: synth,
        pitch: C4,
        // Where the fixture's synth has room: its clip sits at bar 3.
        start_tick: BAR_3 + 2 * QUARTER,
        duration_ticks: QUARTER,
        velocity: 100,
    }])
    .unwrap();

    assert!(s.proposal().is_none());
}

#[test]
fn a_second_write_for_the_same_bars_of_a_track_takes_the_place_of_the_first() {
    let (mut s, bass, drums) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    let again = write_on(&mut s, "Bass", None, Some(id), "3.1.000 C2 1/1 v100").unwrap();

    assert_eq!(again.id, id);
    assert_eq!(tracks_changed(&s), [drums, bass], "each track once, in the order they came");
    let bass_part = &s.proposal().unwrap().chosen().parts[1];
    assert_eq!(bass_part.added, [Note::new(C2, BAR_3, 4 * QUARTER, 100)]);
}

#[test]
fn a_part_written_a_stretch_at_a_time_keeps_every_stretch() {
    let (mut s, bass, _) = with_bass_and_drums();
    let id = write_on(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    // Bar 4, after bar 3: the first stretch stays.
    s.write_notes(NotesWrite {
        into: Some(id),
        ..NotesWrite::new("Bass", 4, 4, "4.1.000 C2 1/2 v100")
    })
    .unwrap();

    let part = &s.proposal().unwrap().chosen().parts[0];
    assert_eq!((part.start_tick, part.end_tick), (BAR_3, BAR_3 + 2 * BAR), "it covers both bars");
    assert_eq!(part.added.len(), 3, "the two notes of bar 3 and the one of bar 4");
    s.accept(id).unwrap();
    assert_eq!(s.project().timeline_notes().iter().filter(|n| n.track == bass).count(), 3);
}

#[test]
fn rewriting_some_bars_of_a_part_keeps_what_it_would_take_away_elsewhere() {
    // The synth has C4 and E4 in bar 3 and G4 in bar 4. First both bars are cleared, then bar 4 is written again.
    let mut s = session();
    let id = write(&mut s, "Synth", 3, 4, "").unwrap().id;

    s.write_notes(NotesWrite {
        into: Some(id),
        ..NotesWrite::new("Synth", 4, 4, "4.1.000 A4 1/2 v100")
    })
    .unwrap();

    s.accept(id).unwrap();
    // Bar 3 is still cleared, as the first write asked; bar 4 holds only the new note.
    assert_eq!(summary(s.project()), [(69, BAR_3 + BAR, 2 * QUARTER, 100)]);
}

#[test]
fn a_write_for_another_track_joins_a_transforms_proposal() {
    let (mut s, bass, _) = with_bass_and_drums();
    let target = saw_core::TransformTarget::Bars {
        track: "Synth",
        start_bar: 3,
        end_bar: 3,
    };
    let id = s.transform_notes(target, saw_core::Transform::Transpose { semitones: 12 }).unwrap().id;

    let joined = write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    assert_eq!(joined.id, id);
    assert_eq!(tracks_changed(&s).len(), 2);
    assert_eq!(tracks_changed(&s)[1], bass);
}

#[test]
fn adding_a_track_to_a_variation_is_not_one_variation_too_many() {
    let (mut s, _, _) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", Some("1"), None, BEAT).unwrap().id;
    for n in 2..=9 {
        write_on(&mut s, "Drums", Some(&n.to_string()), Some(id), BEAT).unwrap();
    }

    write_on(&mut s, "Bass", Some("9"), Some(id), BASS_LINE).unwrap();

    assert_eq!(s.proposal().unwrap().variations[8].parts.len(), 2);
}

#[test]
fn a_write_that_joins_leaves_the_side_being_heard_as_it_was() {
    let (mut s, _, _) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    s.hear(Hearing::Original);

    write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    assert_eq!(s.hearing(), Hearing::Original);
}

#[test]
fn each_variation_can_span_tracks_and_the_one_selected_is_the_one_applied() {
    let (mut s, bass, drums) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", Some("busy"), None, BEAT).unwrap().id;
    write_on(&mut s, "Bass", Some("busy"), Some(id), BASS_LINE).unwrap();
    write_on(&mut s, "Drums", Some("sparse"), Some(id), "3.1.000 kick 1/16 v110").unwrap();
    write_on(&mut s, "Bass", Some("sparse"), Some(id), "3.1.000 C2 1/1 v100").unwrap();

    assert_eq!(labels(&s), ["busy", "sparse"]);
    let parts: Vec<usize> = s.proposal().unwrap().variations.iter().map(|v| v.parts.len()).collect();
    assert_eq!(parts, [2, 2]);

    assert!(s.select_variation(id, 1));
    assert_eq!(tracks_changed(&s), [drums, bass]);
    s.accept(id).unwrap();
    assert_eq!(notes_on(&s, bass, drums), (1, 1), "the sparse one, on both tracks");
}

#[test]
fn rewriting_one_track_of_a_variation_keeps_its_other_tracks() {
    let (mut s, bass, drums) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", Some("busy"), None, BEAT).unwrap().id;
    write_on(&mut s, "Bass", Some("busy"), Some(id), BASS_LINE).unwrap();

    write_on(&mut s, "Drums", Some("busy"), Some(id), "3.1.000 kick 1/16 v110").unwrap();

    assert_eq!(labels(&s), ["busy"]);
    assert_eq!(tracks_changed(&s), [drums, bass]);
    let added: Vec<usize> = s.proposal().unwrap().chosen().parts.iter().map(|part| part.added.len()).collect();
    assert_eq!(added, [1, 2]);
}

#[test]
fn a_write_that_cannot_be_used_leaves_a_proposal_over_several_tracks_as_it_was() {
    let (mut s, _, _) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    let before = s.proposal().unwrap().clone();

    write_on(&mut s, "Bass", None, Some(id), "3.1.000 kick 1/4 v100").unwrap_err();

    assert_eq!(s.proposal(), Some(&before));
}

#[test]
fn the_chat_context_names_every_track_an_open_proposal_changes() {
    let (mut s, _, _) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_on(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    let context = s.chat_context(&[], None);

    assert!(context.contains("It changes the tracks \"Drums\" and \"Bass\"."), "{context}");
}

#[test]
fn shortening_the_project_under_any_part_of_a_proposal_discards_all_of_it() {
    let (mut s, _, _) = with_bass_and_drums();
    let id = write_on(&mut s, "Drums", None, None, BEAT).unwrap().id;
    // The bass's part is further on, in bar 4.
    s.write_notes(NotesWrite {
        into: Some(id),
        ..NotesWrite::new("Bass", 4, 4, "4.1.000 C2 1/4 v100")
    })
    .unwrap();

    s.edit(vec![Command::SetLength { bars: 3 }]).unwrap();

    assert!(s.proposal().is_none());
}

// --- Copying bars: what Duplicate and copy and paste are to the user. ---

/// The fixture made 8 bars long, with the bass and drum tracks: the synth has C4 and E4 in bar 3 and G4 in bar 4.
fn eight_bars() -> (Session, TrackId, TrackId) {
    let (mut s, bass, drums) = with_bass_and_drums();
    s.edit(vec![Command::SetLength { bars: 8 }]).unwrap();
    (s, bass, drums)
}

/// Copy bars `from` (first and last) of `track` (every track, for `None`) to start at bar `to`, `times` times in a row.
fn copy(track: Option<&'static str>, from: (u32, u32), to: u32, times: u32) -> BarsCopy<'static> {
    BarsCopy {
        track,
        from_start_bar: from.0,
        from_end_bar: from.1,
        to_start_bar: to,
        times,
        variation: None,
        into: None,
    }
}

/// The bar (from 1) each note of `track` starts in, as the project stands.
fn bars_with_notes(s: &Session, track: TrackId) -> Vec<u64> {
    s.project().timeline_notes().iter().filter(|n| n.track == track).map(|n| n.start_tick / BAR + 1).collect()
}

#[test]
fn bars_are_copied_to_another_place_as_a_proposal() {
    let (mut s, _, _) = eight_bars();
    let synth = s.project().tracks()[0].id;
    let before = summary(s.project());

    let copied = s.copy_bars(copy(Some("Synth"), (3, 4), 5, 1)).unwrap();
    let proposal = s.proposal().unwrap().clone();

    assert_eq!(copied.id, proposal.id);
    assert_eq!((copied.to.as_str(), copied.filled.as_slice(), copied.replaced), ("bars 5 to 6", [("Synth".to_string(), 3)].as_slice(), 0));

    assert_eq!(summary(s.project()), before, "nothing changes until it is accepted");
    let part = &proposal.chosen().parts[0];
    assert_eq!((part.track, part.start_tick, part.end_tick), (synth, 4 * BAR, 6 * BAR));
    assert_eq!(
        part.added,
        [
            Note::new(C4, 4 * BAR, QUARTER, 100),
            Note::new(E4, 4 * BAR + QUARTER, QUARTER, 100),
            Note::new(G4, 5 * BAR, QUARTER, 100),
        ],
        "the same notes, two bars on"
    );
    s.accept(proposal.id).unwrap();
    assert_eq!(bars_with_notes(&s, synth), [3, 3, 4, 5, 5, 6]);
}

#[test]
fn bars_are_copied_several_times_in_a_row() {
    let (mut s, _, _) = eight_bars();
    let synth = s.project().tracks()[0].id;

    let id = s.copy_bars(copy(Some("Synth"), (3, 3), 5, 4)).unwrap().id;

    s.accept(id).unwrap();
    // Bar 3's two notes again in each of bars 5 to 8.
    assert_eq!(bars_with_notes(&s, synth), [3, 3, 4, 5, 5, 6, 6, 7, 7, 8, 8]);
}

#[test]
fn what_was_in_the_bars_copied_to_gives_way() {
    let (mut s, _, _) = eight_bars();
    let synth = s.project().tracks()[0].id;

    // Bar 4 (one note) over bar 3 (two notes).
    let id = s.copy_bars(copy(Some("Synth"), (4, 4), 3, 1)).unwrap().id;

    assert_eq!(s.proposal().unwrap().chosen().parts[0].removed.len(), 2);
    s.accept(id).unwrap();
    assert_eq!(summary(s.project()), [(G4, BAR_3, QUARTER, 100), (G4, BAR_3 + BAR, QUARTER, 100)]);
    assert_eq!(bars_with_notes(&s, synth), [3, 4]);
}

#[test]
fn with_no_track_named_every_tracks_bars_are_copied_and_a_silent_track_stays_silent_there() {
    let (mut s, bass, drums) = eight_bars();
    let synth = s.project().tracks()[0].id;
    // A bass line in bar 3 and, where the copy will land, a stray bass note in bar 6 and a drum hit in bar 5.
    for (track, pitch, start_tick) in [(bass, C2, BAR_3), (bass, C2, 5 * BAR), (drums, C2, 4 * BAR)] {
        s.edit(vec![Command::AddNote { track, pitch, start_tick, duration_ticks: QUARTER, velocity: 100 }]).unwrap();
    }

    let id = s.copy_bars(copy(None, (3, 4), 5, 1)).unwrap().id;

    assert_eq!(tracks_changed(&s), [synth, bass, drums], "every track with notes in either place");
    s.accept(id).unwrap();
    assert_eq!(bars_with_notes(&s, synth), [3, 3, 4, 5, 5, 6]);
    assert_eq!(bars_with_notes(&s, bass), [3, 5], "bars 5 and 6 are as bars 3 and 4: the stray note is gone");
    assert_eq!(bars_with_notes(&s, drums), Vec::<u64>::new(), "silent in bars 3 and 4, so silent in 5 and 6");
}

#[test]
fn a_section_just_proposed_can_be_laid_out_in_the_same_proposal() {
    let (mut s, bass, _) = eight_bars();
    let id = write_on(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    // The bass line of bar 3 is only proposed, not yet in the music: it is copied all the same.
    let laid_out = s.copy_bars(BarsCopy { into: Some(id), ..copy(Some("Bass"), (3, 3), 4, 5) }).unwrap();

    assert_eq!(laid_out.id, id, "one proposal");
    assert_eq!(s.proposal().unwrap().chosen().parts.len(), 1);
    s.accept(id).unwrap();
    assert_eq!(bars_with_notes(&s, bass), [3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8]);
    s.undo().unwrap();
    assert_eq!(bars_with_notes(&s, bass), Vec::<u64>::new(), "and one undo step");
}

#[test]
fn a_copy_within_a_variation_copies_that_variations_notes() {
    let (mut s, bass, _) = eight_bars();
    let id = write_on(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;
    write_on(&mut s, "Bass", Some("sparse"), Some(id), "3.1.000 C2 1/1 v100").unwrap();

    s.copy_bars(BarsCopy { variation: Some("sparse"), into: Some(id), ..copy(Some("Bass"), (3, 3), 4, 1) }).unwrap();

    assert_eq!(labels(&s), ["busy", "sparse"]);
    assert!(s.select_variation(id, 1));
    s.accept(id).unwrap();
    assert_eq!(bars_with_notes(&s, bass), [3, 4], "the sparse variation's one note, in both bars");
}

#[test]
fn a_copy_that_cannot_be_made_says_what_to_do_and_leaves_an_open_proposal_alone() {
    let (mut s, _, _) = eight_bars();
    let open = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();
    let refused = |s: &mut Session, asked: BarsCopy| s.copy_bars(asked).unwrap_err().to_string();

    let onto_itself = refused(&mut s, copy(Some("Synth"), (3, 4), 4, 1));
    assert!(onto_itself.contains("would land on the bars being copied"), "{onto_itself}");

    let past_the_end = refused(&mut s, copy(Some("Synth"), (3, 4), 5, 3));
    assert!(past_the_end.contains("the project is 8 bars long"), "{past_the_end}");
    assert!(past_the_end.contains("set_project"), "it says how to make room: {past_the_end}");

    let nothing = refused(&mut s, copy(Some("Synth"), (1, 2), 7, 1));
    assert!(nothing.contains("no notes start in bars 1 to 2 on the track \"Synth\", and none in bars 7 to 8"), "{nothing}");

    let from_past_the_end = refused(&mut s, copy(None, (8, 9), 1, 1));
    assert!(from_past_the_end.contains("bars 8 to 9 cannot be copied, because the project is 8 bars long"), "{from_past_the_end}");

    let no_such_track = refused(&mut s, copy(Some("Keys"), (3, 4), 5, 1));
    assert!(no_such_track.contains("there is no track named \"Keys\""), "{no_such_track}");

    let no_times = refused(&mut s, copy(Some("Synth"), (3, 4), 5, 0));
    assert!(no_times.contains("at least once"), "{no_times}");

    let backwards = refused(&mut s, copy(Some("Synth"), (4, 3), 5, 1));
    assert!(backwards.contains("bad bar range"), "{backwards}");

    assert_eq!(s.proposal(), Some(&open));
}

#[test]
fn a_copy_that_names_no_proposal_starts_a_new_one_from_the_music_as_it_is() {
    let (mut s, bass, _) = eight_bars();
    let first = write_on(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    // The bass line is only proposed; a copy that does not join that proposal finds nothing on the bass to copy.
    let refused = s.copy_bars(copy(Some("Bass"), (3, 3), 4, 1)).unwrap_err();
    assert!(matches!(refused, CopyError::NothingToCopy { .. }), "{refused}");

    let second = s.copy_bars(copy(Some("Synth"), (3, 3), 5, 1)).unwrap().id;
    assert_ne!(second, first);
    assert!(!tracks_changed(&s).contains(&bass));
}

#[test]
fn a_copy_of_silent_bars_clears_what_was_only_proposed_where_it_goes() {
    let (mut s, bass, _) = eight_bars();
    // A bass line proposed in bar 3, where the music has none; bars 5 and up are silent on every track.
    let id = write_on(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    let copied = s.copy_bars(BarsCopy { into: Some(id), ..copy(Some("Bass"), (5, 5), 3, 1) }).unwrap();

    assert_eq!((copied.cleared.as_slice(), copied.replaced), (["Bass".to_string()].as_slice(), 2));
    s.accept(id).unwrap();
    assert_eq!(bars_with_notes(&s, bass), Vec::<u64>::new(), "bar 3 is as bar 5: silent");
}

#[test]
fn a_copy_says_what_it_filled_what_it_cleared_and_what_gave_way() {
    let (mut s, bass, _) = eight_bars();
    s.edit(vec![Command::AddNote { track: bass, pitch: C2, start_tick: 4 * BAR, duration_ticks: QUARTER, velocity: 100 }]).unwrap();

    // Bars 3 and 4 of every track to bars 5 and 6, twice: the synth has three notes there, the bass a note in bar 5 only.
    let copied = s.copy_bars(copy(None, (3, 4), 5, 2)).unwrap();

    assert_eq!(copied.to, "bars 5 to 8");
    assert_eq!(copied.filled, [("Synth".to_string(), 6)]);
    assert_eq!(copied.cleared, ["Bass".to_string()]);
    assert_eq!(copied.replaced, 1);
}

#[test]
fn a_copy_that_is_not_of_the_open_proposals_kind_is_told_so_before_anything_about_notes() {
    let (mut s, _, _) = eight_bars();
    let set = write_on(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;

    let unlabelled = s.copy_bars(BarsCopy { into: Some(set), ..copy(Some("Bass"), (3, 3), 4, 1) }).unwrap_err();
    assert_eq!(unlabelled, CopyError::AmongVariations { labels: vec!["busy".to_string()] });
    assert!(unlabelled.to_string().contains("this copy has no variation label"), "{unlabelled}");

    let plain = write_on(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;
    let labelled = s
        .copy_bars(BarsCopy { variation: Some("busy"), into: Some(plain), ..copy(Some("Bass"), (3, 3), 4, 1) })
        .unwrap_err();
    assert_eq!(labelled, CopyError::BesidePlain);
    assert!(labelled.to_string().contains("Copy with variation null"), "{labelled}");
}

#[test]
fn bars_written_after_a_copy_are_rewritten_and_the_other_copies_stay() {
    let (mut s, bass, _) = eight_bars();
    let id = write_on(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;
    s.copy_bars(BarsCopy { into: Some(id), ..copy(Some("Bass"), (3, 3), 4, 5) }).unwrap();

    // Bar 6 is varied: one long note where the copy put two.
    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Bass", 6, 6, "6.1.000 C2 1/1 v100") }).unwrap();

    s.accept(id).unwrap();
    assert_eq!(bars_with_notes(&s, bass), [3, 3, 4, 4, 5, 5, 6, 7, 7, 8, 8]);
}

#[test]
fn a_note_that_rings_past_the_bars_copied_is_copied_whole() {
    let (mut s, bass, _) = eight_bars();
    s.edit(vec![Command::AddNote { track: bass, pitch: C2, start_tick: BAR_3, duration_ticks: 2 * BAR, velocity: 100 }]).unwrap();

    let id = s.copy_bars(copy(Some("Bass"), (3, 3), 6, 1)).unwrap().id;

    assert_eq!(s.proposal().unwrap().chosen().parts[0].added, [Note::new(C2, 5 * BAR, 2 * BAR, 100)]);
    assert_eq!(id, s.proposal().unwrap().id);
}

#[test]
fn a_track_that_is_not_there_is_said_before_times_of_zero() {
    let (mut s, _, _) = eight_bars();
    let refused = s.copy_bars(copy(Some("Keys"), (3, 4), 5, 0)).unwrap_err();
    assert!(matches!(refused, CopyError::UnknownTrack { .. }), "{refused}");
}

#[test]
fn times_of_zero_is_said_before_a_backwards_range() {
    let (mut s, _, _) = eight_bars();
    assert_eq!(s.copy_bars(copy(Some("Synth"), (4, 3), 5, 0)).unwrap_err(), CopyError::NoTimes);
}

#[test]
fn a_backwards_range_to_copy_is_said_before_bars_past_the_end() {
    let (mut s, _, _) = eight_bars();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (10, 9), 1, 1)).unwrap_err(),
        CopyError::Region(RegionError::BadBarRange { start_bar: 10, end_bar: 9 })
    );
}

#[test]
fn bars_to_copy_past_the_end_are_said_before_a_bad_place_to_copy_them_to() {
    let (mut s, _, _) = eight_bars();
    assert_eq!(
        s.copy_bars(copy(None, (8, 9), 0, 1)).unwrap_err(),
        CopyError::FromBeyondProject { from: "bars 8 to 9".to_string(), length_bars: 8 }
    );
}

#[test]
fn a_bad_place_to_copy_to_is_said_before_copies_onto_themselves() {
    let (mut s, _, _) = eight_bars();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (1, 2), 0, 1)).unwrap_err(),
        CopyError::Region(RegionError::BadBarRange { start_bar: 0, end_bar: 1 })
    );
}

#[test]
fn copies_onto_themselves_are_said_before_copies_past_the_end() {
    let (mut s, _, _) = eight_bars();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (3, 4), 4, 5)).unwrap_err(),
        CopyError::OntoItself { from: "bars 3 to 4".to_string(), to: "bars 4 to 13".to_string() }
    );
}

#[test]
fn copying_a_huge_number_of_times_is_refused_as_past_the_end() {
    let (mut s, _, _) = eight_bars();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (3, 4), 5, u32::MAX)).unwrap_err(),
        CopyError::BeyondProject { to: format!("bars 5 to {}", u32::MAX - 1), length_bars: 8 }
    );
}

#[test]
fn copies_past_the_end_are_said_before_a_copy_of_the_wrong_kind() {
    let (mut s, _, _) = eight_bars();
    let set = write_on(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;
    let refused = s.copy_bars(BarsCopy { into: Some(set), ..copy(Some("Bass"), (3, 4), 8, 1) }).unwrap_err();
    assert_eq!(refused, CopyError::BeyondProject { to: "bars 8 to 9".to_string(), length_bars: 8 });
}

#[test]
fn a_copy_of_the_wrong_kind_is_said_before_there_being_nothing_to_copy() {
    let (mut s, _, _) = eight_bars();
    let set = write_on(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;
    let refused = s.copy_bars(BarsCopy { into: Some(set), ..copy(Some("Bass"), (1, 1), 2, 1) }).unwrap_err();
    assert_eq!(refused, CopyError::AmongVariations { labels: vec!["busy".to_string()] });
}

#[test]
fn a_write_to_a_track_that_is_not_there_is_said_before_a_backwards_range() {
    let mut s = session();
    assert!(matches!(write(&mut s, "Bass", 3, 2, ""), Err(WriteError::UnknownTrack { .. })));
}

#[test]
fn a_backwards_range_is_said_before_a_range_past_the_end() {
    let mut s = session();
    assert_eq!(write(&mut s, "Synth", 9, 8, "").unwrap_err(), WriteError::Region(RegionError::BadBarRange { start_bar: 9, end_bar: 8 }));
}

#[test]
fn a_range_past_the_end_is_said_before_notes_that_cannot_be_read() {
    let mut s = session();
    assert_eq!(
        write(&mut s, "Synth", 4, 5, "not a note").unwrap_err(),
        WriteError::BeyondProject { bars: "bars 4 to 5".to_string(), length_bars: 4 }
    );
}
