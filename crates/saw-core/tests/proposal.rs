//! Proposals: an AI edit is held beside the project until it is accepted
//! or rejected. Observed through `Session`.

mod common;

use common::{BAR, C4, E4, project_with, refs, summary};
use saw_core::{Command, Hearing, Note, NotesWrite, Proposal, Session, WriteError};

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
    s.write_notes(NotesWrite { track, start_bar, end_bar, notes })
}

const BAR_3_REWRITE: &str = "3.1.000 C4 1/8 v100\n3.1.480 D4 1/8 v90\n3.2.000 E4 1/4 v100";

#[test]
fn writing_notes_opens_a_proposal_and_leaves_the_project_alone() {
    let mut s = session();
    let before = summary(s.project());

    let proposal = write(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();

    assert_eq!(summary(s.project()), before);
    // It would replace the two notes that start in bar 3, and nothing in bar 4.
    assert_eq!(proposal.removed, refs(s.project())[..2]);
    assert_eq!(
        proposal.added,
        [
            Note::new(C4, BAR_3, 480, 100),
            Note::new(62, BAR_3 + 480, 480, 90),
            Note::new(E4, BAR_3 + QUARTER, QUARTER, 100),
        ]
    );
    assert_eq!((proposal.start_tick, proposal.end_tick), (BAR_3, BAR_3 + BAR));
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
    assert_eq!(proposal.removed.len(), 3);
    assert_eq!(proposal.added, []);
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
