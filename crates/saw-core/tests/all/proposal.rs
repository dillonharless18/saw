use crate::common;

use common::{BAR, C4, E4, FIXTURE_CLIP_START, add_a_quarter_by_hand, four_four, project_with, refs, summary};
use saw_core::{BarsCopy, Clip, Command, CopyError, Hearing, Lyric, Note, NotesWrite, Proposal, RegionError, Session, Sound, TrackId, TrackKind, WriteError};

const G4: u8 = 67;
const A4: u8 = 69;
const QUARTER: u64 = 960;
const BAR_3: u64 = FIXTURE_CLIP_START;

fn synth_with_c4_e4_in_bar_3_and_g4_in_bar_4() -> Session {
    let (p, _) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(E4, QUARTER, QUARTER, 100),
        Note::new(G4, BAR, QUARTER, 100),
    ]);
    Session::new(p)
}

fn write_over_bars<'a>(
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
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let before = summary(s.project());

    let proposal = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();

    assert_eq!(summary(s.project()), before);
    assert_eq!(
        proposal.picked_ignoring_locks()[0].removed,
        refs(s.project())[..2],
        "it would replace the two notes that start in bar 3, and nothing in bar 4"
    );
    assert_eq!(
        proposal.picked_ignoring_locks()[0].added,
        [
            Note::new(C4, BAR_3, 480, 100),
            Note::new(62, BAR_3 + 480, 480, 90),
            Note::new(E4, BAR_3 + QUARTER, QUARTER, 100),
        ]
    );
    assert_eq!((proposal.picked_ignoring_locks()[0].start_tick, proposal.picked_ignoring_locks()[0].end_tick), (BAR_3, BAR_3 + BAR));
    assert_eq!(s.proposal(), Some(&proposal));
}

#[test]
fn accepting_applies_the_proposal_as_one_undo_step() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let before = summary(s.project());
    let id = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;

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

    s.undo().unwrap();
    assert_eq!(summary(s.project()), before, "one step back is the music exactly as it was");
    assert_eq!(s.undo().unwrap(), None);
    s.redo().unwrap();
    assert_eq!(summary(s.project()), after, "one step forward is the proposal again");
}

#[test]
fn rejecting_leaves_the_project_and_the_undo_history_as_they_were() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let first = refs(s.project())[0];
    s.edit(vec![Command::MoveNotes { notes: vec![first], delta_ticks: 0, delta_pitch: 1 }])
        .unwrap();
    let before = summary(s.project());
    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();

    assert!(s.reject());

    assert_eq!(s.proposal(), None);
    assert_eq!(summary(s.project()), before);
    s.undo().unwrap();
    assert_eq!(summary(s.project())[0].0, C4, "the hand edit is still the latest step");
    assert_eq!(s.undo().unwrap(), None, "and it is still the only one");
}

#[test]
fn with_no_proposal_open_accept_and_reject_do_nothing() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let before = summary(s.project());
    assert_eq!(s.accept(1).unwrap(), None);
    assert!(!s.reject());
    assert_eq!(summary(s.project()), before);
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn a_hand_edit_undo_or_redo_rejects_an_open_proposal_first() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let first = refs(s.project())[0];
    let nudge = || Command::MoveNotes { notes: vec![first], delta_ticks: 0, delta_pitch: 1 };

    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.edit(vec![nudge()]).unwrap();
    assert_eq!(s.proposal(), None);
    assert_eq!(summary(s.project())[0].0, C4 + 1, "the edit itself went through");

    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.undo().unwrap();
    assert_eq!(s.proposal(), None);

    let overtaken = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;
    s.redo().unwrap();
    assert_eq!(s.proposal(), None);
    assert_eq!(s.accept(overtaken).unwrap(), None);
}

#[test]
fn an_undo_or_redo_with_nothing_to_take_back_still_rejects_an_open_proposal() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    assert_eq!(s.undo().unwrap(), None);
    assert_eq!(s.proposal(), None);

    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    assert_eq!(s.redo().unwrap(), None);
    assert_eq!(s.proposal(), None);
}

#[test]
fn a_new_proposal_replaces_the_open_one_under_a_new_id() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let first = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;
    let second = write_over_bars(&mut s, "Synth", 4, 4, "4.1.000 A4 1/2 v100").unwrap().clone();

    assert_ne!(first, second.id);
    assert_eq!(s.proposal(), Some(&second));
    assert_eq!(s.accept(first).unwrap(), None, "the first can no longer be accepted");
    assert_eq!(s.proposal(), Some(&second), "and trying leaves the second open");
    assert!(s.accept(second.id).unwrap().is_some());
    assert_eq!(
        summary(s.project()),
        [
            (C4, BAR_3, QUARTER, 100),
            (E4, BAR_3 + QUARTER, QUARTER, 100),
            (69, BAR_3 + BAR, 2 * QUARTER, 100),
        ],
        "only the second took effect: bar 3 is untouched"
    );
}

#[test]
fn writing_no_notes_proposes_clearing_the_bars() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let proposal = write_over_bars(&mut s, "Synth", 3, 4, "").unwrap().clone();
    assert_eq!(proposal.picked_ignoring_locks()[0].removed.len(), 3);
    assert_eq!(proposal.picked_ignoring_locks()[0].added, []);
    s.accept(proposal.id).unwrap();
    assert_eq!(summary(s.project()), []);

    let nothing = write_over_bars(&mut s, "Synth", 3, 4, "\n").unwrap_err();
    assert!(
        matches!(nothing, WriteError::NothingToChange { .. }),
        "with the bars now empty, clearing them again would change nothing"
    );
    assert_eq!(s.proposal(), None);
}

#[test]
fn a_write_that_cannot_be_used_explains_itself_and_changes_nothing() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();
    let before = summary(s.project());

    let unknown_track = write_over_bars(&mut s, "Bass", 3, 3, BAR_3_REWRITE).unwrap_err();
    assert!(matches!(unknown_track, WriteError::UnknownTrack { .. }));
    let message = unknown_track.to_string();
    assert!(message.contains("Bass") && message.contains("Synth"), "{message}");

    assert!(matches!(write_over_bars(&mut s, "Synth", 3, 2, ""), Err(WriteError::Region(_))));

    let unreadable = write_over_bars(&mut s, "Synth", 3, 3, "3.1.000 C4 1/4").unwrap_err();
    assert!(matches!(unreadable, WriteError::Notes(_)));
    assert!(unreadable.to_string().contains("line 1"));

    let outside = write_over_bars(&mut s, "Synth", 3, 3, "3.1.000 C4 1/4 v100\n4.1.000 C4 1/4 v100").unwrap_err();
    assert!(matches!(outside, WriteError::OutsideBars { .. }), "a note that starts outside the bars being replaced");
    let message = outside.to_string();
    assert!(message.contains("4.1.000") && message.contains("bar 3"), "{message}");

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

    let id = write_over_bars(&mut s, "Bass", 3, 3, "3.1.000 E1 1/2 v100").unwrap().id;
    s.accept(id).unwrap();

    assert_eq!(
        summary(s.project()),
        [(28, BAR_3, 2 * QUARTER, 100), (C4, BAR_3, QUARTER, 100)],
        "the synth's C4 in the same bar is untouched"
    );
    assert_eq!(s.project().timeline_notes()[0].track, bass, "the new note went to the bass clip");
}

fn fixture_with_bar_3_rewritten() -> Vec<(u8, u64, u64, u8)> {
    vec![
        (C4, BAR_3, 480, 100),
        (62, BAR_3 + 480, 480, 90),
        (E4, BAR_3 + QUARTER, QUARTER, 100),
        (G4, BAR_3 + BAR, QUARTER, 100),
    ]
}

#[test]
fn with_no_proposal_the_original_is_what_is_heard() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let original = summary(s.project());
    assert_eq!(s.hearing(), Hearing::Original);
    assert_eq!(summary(&s.audible()), original);

    assert_eq!(s.toggle_hearing(), Hearing::Original, "there is nothing to flip to");
    assert_eq!(s.hear(Hearing::Proposal), Hearing::Original, "or to choose");
    assert_eq!(summary(&s.audible()), original);
}

#[test]
fn a_new_proposal_is_heard_straight_away_while_the_project_stays_as_it_was() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let original = summary(s.project());

    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();

    assert_eq!(s.hearing(), Hearing::Proposal);
    assert_eq!(summary(&s.audible()), fixture_with_bar_3_rewritten());
    assert_eq!(summary(s.project()), original);
}

#[test]
fn flipping_goes_between_the_original_and_the_proposal() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let original = summary(s.project());
    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();

    assert_eq!(s.toggle_hearing(), Hearing::Original);
    assert_eq!(summary(&s.audible()), original);

    assert_eq!(s.toggle_hearing(), Hearing::Proposal);
    assert_eq!(summary(&s.audible()), fixture_with_bar_3_rewritten());

    assert_eq!(s.hear(Hearing::Original), Hearing::Original);
    assert_eq!(s.hear(Hearing::Original), Hearing::Original, "asking twice for the same side by name stays there");
    assert_eq!(summary(&s.audible()), original);
    assert_eq!(s.hear(Hearing::Proposal), Hearing::Proposal);
    assert_eq!(summary(&s.audible()), fixture_with_bar_3_rewritten());
}

#[test]
fn flipping_never_changes_the_project_the_proposal_or_the_undo_history() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let original = summary(s.project());
    let proposal = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();

    for _ in 0..5 {
        s.toggle_hearing();
    }

    assert_eq!(summary(s.project()), original);
    assert_eq!(s.proposal(), Some(&proposal));
    assert_eq!(s.undo().unwrap(), None, "nothing was ever recorded");
}

#[test]
fn the_audition_ends_when_the_proposal_does() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let original = summary(s.project());
    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.reject();
    assert_eq!(s.hearing(), Hearing::Original, "rejected: back to the original");
    assert_eq!(summary(&s.audible()), original);

    let id = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;
    s.toggle_hearing();
    s.accept(id).unwrap();
    assert_eq!(s.hearing(), Hearing::Original);
    assert_eq!(
        summary(&s.audible()),
        fixture_with_bar_3_rewritten(),
        "accepted while listening to the original: the project is now the proposal, and that is heard"
    );

    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let first = refs(s.project())[0];
    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.edit(vec![Command::MoveNotes { notes: vec![first], delta_ticks: 0, delta_pitch: 1 }])
        .unwrap();
    assert_eq!(s.hearing(), Hearing::Original, "overtaken by a hand edit");
    assert_eq!(summary(&s.audible()), summary(s.project()));
}

#[test]
fn each_new_proposal_starts_on_the_proposal_side() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    s.toggle_hearing();
    assert_eq!(s.hearing(), Hearing::Original);

    write_over_bars(&mut s, "Synth", 4, 4, "4.1.000 A4 1/2 v100").unwrap();
    assert_eq!(s.hearing(), Hearing::Proposal);

    s.toggle_hearing();
    write_over_bars(&mut s, "Nope", 4, 4, "").unwrap_err();
    assert_eq!(s.hearing(), Hearing::Original, "a write that fails leaves the side being heard alone");
}

const BUSY: &str = "3.1.000 C4 1/8 v100\n3.1.480 D4 1/8 v90";
const SPARSE: &str = "3.1.000 C4 1/2 v100";
const HIGH: &str = "3.1.000 C5 1/4 v100";

fn write_variation_of_synth_bar_3<'a>(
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

fn three_variations_of_bar_3_and_their_proposal_id() -> (Session, u32) {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let id = write_variation_of_synth_bar_3(&mut s, "busy", None, BUSY).unwrap().id;
    write_variation_of_synth_bar_3(&mut s, "sparse", Some(id), SPARSE).unwrap();
    write_variation_of_synth_bar_3(&mut s, "high", Some(id), HIGH).unwrap();
    (s, id)
}

fn labels(s: &Session) -> Vec<&str> {
    s.proposal().unwrap().variations.iter().map(|v| v.label.as_str()).collect()
}

fn fixture_with_bar_3_replaced_by(bar_3: Vec<(u8, u64, u64, u8)>) -> Vec<(u8, u64, u64, u8)> {
    let g4_in_bar_4_stays = (G4, BAR_3 + BAR, QUARTER, 100);
    let mut notes = bar_3;
    notes.push(g4_in_bar_4_stays);
    notes
}

#[test]
fn an_unlabelled_write_is_a_proposal_with_one_variation() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let proposal = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    assert_eq!(proposal.variations.len(), 1);
    assert_eq!(proposal.picked_for_every_track(), Some(0));
}

#[test]
fn labelled_writes_into_the_open_proposal_collect_as_its_variations() {
    let (s, id) = three_variations_of_bar_3_and_their_proposal_id();
    let proposal = s.proposal().unwrap();

    assert_eq!(proposal.id, id);
    assert_eq!(labels(&s), ["busy", "sparse", "high"]);
    assert_eq!(proposal.picked_for_every_track(), Some(0), "the first stays selected while the others arrive");
    assert_eq!(s.hearing(), Hearing::Proposal);
    assert_eq!(
        summary(&s.audible()),
        fixture_with_bar_3_replaced_by(vec![(C4, BAR_3, 480, 100), (62, BAR_3 + 480, 480, 90)]),
        "and the first is what is heard"
    );
    assert!(
        proposal.variations.iter().all(|v| v.parts[0].removed.len() == 2),
        "each variation removes the same two notes of bar 3 and brings its own"
    );
    assert_eq!(proposal.variations[2].parts[0].added, [Note::new(72, BAR_3, QUARTER, 100)]);
}

#[test]
fn selecting_a_variation_changes_what_is_shown_and_heard_but_not_the_project() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    let original = summary(s.project());

    assert!(s.pick_variation(id, None, 1));
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), Some(1));
    assert_eq!(summary(&s.audible()), fixture_with_bar_3_replaced_by(vec![(C4, BAR_3, 2 * QUARTER, 100)]));

    s.hear(Hearing::Original);
    assert!(s.pick_variation(id, None, 2));
    assert_eq!(s.hearing(), Hearing::Proposal, "picking one while listening to the original switches to the proposal");
    assert_eq!(summary(&s.audible()), fixture_with_bar_3_replaced_by(vec![(72, BAR_3, QUARTER, 100)]));

    assert_eq!(summary(s.project()), original);
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn selecting_a_variation_that_is_not_there_changes_nothing() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    s.hear(Hearing::Original);

    assert!(!s.pick_variation(id, None, 3));
    assert!(!s.pick_variation(id + 1, None, 1), "a pick meant for a proposal that is no longer the open one");
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), Some(0));
    assert_eq!(s.hearing(), Hearing::Original);

    let mut none = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    assert!(!none.pick_variation(1, None, 0));
}

#[test]
fn accepting_applies_only_the_selected_variation_as_one_undo_step() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    let original = summary(s.project());
    s.pick_variation(id, None, 1);

    s.accept(id).unwrap().expect("the proposal was open");

    assert_eq!(summary(s.project()), fixture_with_bar_3_replaced_by(vec![(C4, BAR_3, 2 * QUARTER, 100)]));
    assert_eq!(s.proposal(), None);
    s.undo().unwrap();
    assert_eq!(summary(s.project()), original);
    assert_eq!(s.undo().unwrap(), None);
}

#[test]
fn writing_a_label_again_replaces_that_variation_in_place() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    s.pick_variation(id, None, 1);

    write_variation_of_synth_bar_3(&mut s, "sparse", Some(id), "3.1.000 E4 1/1 v100").unwrap();

    assert_eq!(labels(&s), ["busy", "sparse", "high"]);
    assert_eq!(s.proposal().unwrap().picked_for_every_track(), Some(1));
    assert_eq!(s.proposal().unwrap().variations[1].parts[0].added, [Note::new(E4, BAR_3, 4 * QUARTER, 100)]);
}

#[test]
fn a_variation_for_a_proposal_that_is_not_open_starts_a_new_one() {
    let (mut s, old) = three_variations_of_bar_3_and_their_proposal_id();
    s.pick_variation(old, None, 2);
    s.hear(Hearing::Original);

    let fresh = write_variation_of_synth_bar_3(&mut s, "again", None, SPARSE).unwrap().clone();
    assert_ne!(fresh.id, old, "no target at all: a fresh proposal");
    assert_eq!(labels(&s), ["again"]);
    assert_eq!(fresh.picked_for_every_track(), Some(0));
    assert_eq!(s.hearing(), Hearing::Proposal);

    let newer = write_variation_of_synth_bar_3(&mut s, "b", Some(old), BUSY).unwrap().id;
    assert_ne!(newer, fresh.id, "a target that has since gone: a fresh proposal too");
    assert_eq!(labels(&s), ["b"]);
}

#[test]
fn a_write_with_no_label_is_not_put_among_variations_and_the_model_is_told_their_labels() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    let before = s.proposal().unwrap().clone();

    let refused = s
        .write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Synth", 3, 3, SPARSE) })
        .unwrap_err();

    assert!(matches!(refused, WriteError::PlainAmongVariations { .. }), "{refused}");
    assert!(refused.to_string().contains(r#"offers variations ("busy", "sparse", "high")"#), "{refused}");
    assert_eq!(s.proposal(), Some(&before), "the variations are all still there");
    let fresh = write_over_bars(&mut s, "Synth", 3, 3, SPARSE).unwrap();
    assert_ne!(fresh.id, id, "naming no proposal, the same write starts a new one in their place");
    assert_eq!(fresh.variations.len(), 1);
}

#[test]
fn a_variation_that_cannot_be_used_leaves_the_others_as_they_were() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    s.pick_variation(id, None, 1);
    let before = s.proposal().unwrap().clone();

    write_variation_of_synth_bar_3(&mut s, "broken", Some(id), "3.1.000 H4 1/4 v100").unwrap_err();

    assert_eq!(s.proposal(), Some(&before));
}

#[test]
fn a_proposal_holds_at_most_nine_variations() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let id = write_variation_of_synth_bar_3(&mut s, "1", None, BUSY).unwrap().id;
    for n in 2..=9 {
        write_variation_of_synth_bar_3(&mut s, &n.to_string(), Some(id), BUSY).unwrap();
    }

    let tenth = write_variation_of_synth_bar_3(&mut s, "10", Some(id), BUSY).unwrap_err();

    assert!(matches!(tenth, WriteError::TooManyVariations { .. }));
    assert!(tenth.to_string().contains('9'), "{tenth}");
    assert_eq!(s.proposal().unwrap().variations.len(), 9);
    write_variation_of_synth_bar_3(&mut s, "9", Some(id), SPARSE).expect("correcting an existing one is still allowed");
}

#[test]
fn variations_can_cover_different_bars() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let id = write_variation_of_synth_bar_3(&mut s, "bar 3", None, SPARSE).unwrap().id;
    s.write_notes(NotesWrite {
        variation: Some("bar 4"),
        into: Some(id),
        ..NotesWrite::new("Synth", 4, 4, "4.1.000 A4 1/2 v100")
    })
    .unwrap();

    s.pick_variation(id, None, 1);
    s.accept(id).unwrap();

    assert_eq!(
        summary(s.project()),
        [
            (C4, BAR_3, QUARTER, 100),
            (E4, BAR_3 + QUARTER, QUARTER, 100),
            (69, BAR_3 + BAR, 2 * QUARTER, 100),
        ],
        "only bar 4 changed"
    );
}

#[test]
fn a_labelled_write_is_not_put_beside_a_plain_proposal_and_the_model_is_told_what_to_do() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let plain = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().id;
    let before = s.proposal().unwrap().clone();

    let refused = write_variation_of_synth_bar_3(&mut s, "1", Some(plain), BUSY).unwrap_err();

    assert_eq!(refused, WriteError::VariationBesidePlain, "a plain write is one change, not the first of a set");
    assert!(refused.to_string().contains("To add to it, write with variation null"), "{refused}");
    assert_eq!(s.proposal(), Some(&before), "the open proposal is as it was");
    let set = write_variation_of_synth_bar_3(&mut s, "1", None, BUSY).unwrap().id;
    assert_ne!(set, plain, "naming no proposal, the same write starts the set afresh");
    write_variation_of_synth_bar_3(&mut s, "2", Some(set), SPARSE).unwrap();
    assert_eq!(labels(&s), ["1", "2"]);
}

#[test]
fn a_blank_label_is_no_label() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();

    let among = write_variation_of_synth_bar_3(&mut s, "  ", Some(id), SPARSE).unwrap_err();
    assert!(
        matches!(among, WriteError::PlainAmongVariations { .. }),
        "not a fourth tab with an empty name: a plain write, which is not put among variations: {among}"
    );

    let proposal = write_variation_of_synth_bar_3(&mut s, "  ", None, SPARSE).unwrap();
    assert_ne!(proposal.id, id);
    assert_eq!(proposal.variations.len(), 1, "naming no proposal, a plain proposal of its own");
}

#[test]
fn labels_are_trimmed_so_the_same_name_is_the_same_variation() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    write_variation_of_synth_bar_3(&mut s, " sparse ", Some(id), HIGH).unwrap();
    assert_eq!(labels(&s), ["busy", "sparse", "high"]);
}

#[test]
fn the_chat_context_says_nothing_about_proposals_when_none_is_open() {
    let s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let context = s.chat_context(&[], None);
    assert!(context.contains("Nothing is selected."), "{context}");
    assert!(!context.to_lowercase().contains("proposal"), "{context}");
}

#[test]
fn the_chat_context_names_the_open_variations_and_the_one_selected() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    s.pick_variation(id, None, 1);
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
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap();
    let context = s.chat_context(&[], None);
    assert!(context.contains("not been accepted"), "{context}");
    assert!(!context.contains("variations"), "{context}");
}

const BASS_LINE: &str = "3.1.000 C2 1/4 v100\n3.2.000 G2 1/4 v100";
const BEAT: &str = "3.1.000 kick 1/16 v110\n3.2.000 snare 1/16 v100\n3.3.000 kick 1/16 v110";
const C2: u8 = 36;

fn fixture_with_empty_bass_and_drums() -> (Session, TrackId, TrackId) {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    for (name, sound) in [("Bass", Sound::Bass), ("Drums", Sound::DrumKit)] {
        s.edit(vec![Command::AddTrack {
            name: name.to_string(),
            kind: TrackKind::Instrument(sound),
        }])
        .unwrap();
    }
    let (bass, drums) = (s.project().tracks()[1].id, s.project().tracks()[2].id);
    (s, bass, drums)
}

fn write_bar_3_of<'a>(s: &'a mut Session, track: &str, label: Option<&str>, into: Option<u32>, notes: &str) -> Result<&'a Proposal, WriteError> {
    s.write_notes(NotesWrite {
        variation: label,
        into,
        ..NotesWrite::new(track, 3, 3, notes)
    })
}

fn note_counts_of_bass_and_drums(s: &Session, bass: TrackId, drums: TrackId) -> (usize, usize) {
    let notes = s.project().timeline_notes();
    let on = |track| notes.iter().filter(|n| n.track == track).count();
    (on(bass), on(drums))
}

fn tracks_the_selected_variation_changes(s: &Session) -> Vec<TrackId> {
    s.proposal().unwrap().picked_ignoring_locks().iter().map(|part| part.track).collect()
}

#[test]
fn a_write_for_another_track_joins_the_proposal_it_names_as_one_proposal_over_both() {
    let (mut s, bass, drums) = fixture_with_empty_bass_and_drums();

    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    let joined = write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    assert_eq!(joined.id, id, "the same proposal");
    assert_eq!(joined.variations.len(), 1);
    assert_eq!(tracks_the_selected_variation_changes(&s), [drums, bass]);
    assert_eq!(note_counts_of_bass_and_drums(&s, bass, drums), (0, 0), "and the music is unchanged");
}

#[test]
fn a_plain_write_that_names_no_proposal_still_starts_a_new_one() {
    let (mut s, bass, _) = fixture_with_empty_bass_and_drums();
    let first = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;

    let second = write_bar_3_of(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    assert_ne!(second, first);
    assert_eq!(tracks_the_selected_variation_changes(&s), [bass]);
}

#[test]
fn a_proposal_over_two_tracks_is_heard_as_a_whole_on_either_side() {
    let (mut s, bass, drums) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();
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
    let (mut s, bass, drums) = fixture_with_empty_bass_and_drums();
    let steps_before = s.done_step_ids().len();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    let added = s.accept(id).unwrap().unwrap();

    assert_eq!(added.len(), 5, "every note it added, on both tracks");
    assert_eq!(note_counts_of_bass_and_drums(&s, bass, drums), (2, 3));
    assert_eq!(s.done_step_ids().len(), steps_before + 1, "one step");
    s.undo().unwrap();
    assert_eq!(note_counts_of_bass_and_drums(&s, bass, drums), (0, 0));
    s.redo().unwrap();
    assert_eq!(note_counts_of_bass_and_drums(&s, bass, drums), (2, 3));
}

#[test]
fn rejecting_a_proposal_over_two_tracks_leaves_both_as_they_were() {
    let (mut s, bass, drums) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    assert!(s.reject());

    assert!(s.proposal().is_none());
    assert_eq!(note_counts_of_bass_and_drums(&s, bass, drums), (0, 0));
}

#[test]
fn a_hand_edit_on_a_track_the_proposal_does_not_change_still_discards_all_of_it() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    let synth = s.project().tracks()[0].id;
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    s.edit(vec![Command::AddNote {
        track: synth,
        pitch: C4,
        start_tick: FIXTURE_CLIP_START + 2 * QUARTER,
        duration_ticks: QUARTER,
        velocity: 100,
        lyric: Lyric::NONE,
    }])
    .unwrap();

    assert!(s.proposal().is_none());
}

#[test]
fn a_second_write_for_the_same_bars_of_a_track_takes_the_place_of_the_first() {
    let (mut s, bass, drums) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    let again = write_bar_3_of(&mut s, "Bass", None, Some(id), "3.1.000 C2 1/1 v100").unwrap();

    assert_eq!(again.id, id);
    assert_eq!(tracks_the_selected_variation_changes(&s), [drums, bass], "each track once, in the order they came");
    let bass_part = s.proposal().unwrap().picked_ignoring_locks()[1];
    assert_eq!(bass_part.added, [Note::new(C2, BAR_3, 4 * QUARTER, 100)]);
}

#[test]
fn a_part_written_a_stretch_at_a_time_keeps_every_stretch() {
    let (mut s, bass, _) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    s.write_notes(NotesWrite {
        into: Some(id),
        ..NotesWrite::new("Bass", 4, 4, "4.1.000 C2 1/2 v100")
    })
    .unwrap();

    let part = s.proposal().unwrap().picked_ignoring_locks()[0];
    assert_eq!((part.start_tick, part.end_tick), (BAR_3, BAR_3 + 2 * BAR), "bar 4 written after bar 3 keeps the first stretch: it covers both bars");
    assert_eq!(part.added.len(), 3, "the two notes of bar 3 and the one of bar 4");
    s.accept(id).unwrap();
    assert_eq!(s.project().timeline_notes().iter().filter(|n| n.track == bass).count(), 3);
}

#[test]
fn rewriting_some_bars_of_a_part_keeps_what_it_would_take_away_elsewhere() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let bars_3_and_4_cleared = write_over_bars(&mut s, "Synth", 3, 4, "").unwrap().id;

    s.write_notes(NotesWrite {
        into: Some(bars_3_and_4_cleared),
        ..NotesWrite::new("Synth", 4, 4, "4.1.000 A4 1/2 v100")
    })
    .unwrap();

    s.accept(bars_3_and_4_cleared).unwrap();
    assert_eq!(
        summary(s.project()),
        [(69, BAR_3 + BAR, 2 * QUARTER, 100)],
        "bar 3 is still cleared, as the first write asked; bar 4 holds only the new note"
    );
}

#[test]
fn a_write_for_another_track_joins_a_transforms_proposal() {
    let (mut s, bass, _) = fixture_with_empty_bass_and_drums();
    let target = saw_core::TransformTarget::Bars {
        track: "Synth",
        start_bar: 3,
        end_bar: 3,
        pitches: "",
    };
    let id = s.transform_notes(target, saw_core::Transform::Transpose { semitones: 12 }).unwrap().id;

    let joined = write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    assert_eq!(joined.id, id);
    assert_eq!(tracks_the_selected_variation_changes(&s).len(), 2);
    assert_eq!(tracks_the_selected_variation_changes(&s)[1], bass);
}

#[test]
fn adding_a_track_to_a_variation_is_not_one_variation_too_many() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", Some("1"), None, BEAT).unwrap().id;
    for n in 2..=9 {
        write_bar_3_of(&mut s, "Drums", Some(&n.to_string()), Some(id), BEAT).unwrap();
    }

    write_bar_3_of(&mut s, "Bass", Some("9"), Some(id), BASS_LINE).unwrap();

    assert_eq!(s.proposal().unwrap().variations[8].parts.len(), 2);
}

#[test]
fn a_write_that_joins_leaves_the_side_being_heard_as_it_was() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    s.hear(Hearing::Original);

    write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    assert_eq!(s.hearing(), Hearing::Original);
}

#[test]
fn each_variation_can_span_tracks_and_the_one_selected_is_the_one_applied() {
    let (mut s, bass, drums) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", Some("busy"), None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", Some("busy"), Some(id), BASS_LINE).unwrap();
    write_bar_3_of(&mut s, "Drums", Some("sparse"), Some(id), "3.1.000 kick 1/16 v110").unwrap();
    write_bar_3_of(&mut s, "Bass", Some("sparse"), Some(id), "3.1.000 C2 1/1 v100").unwrap();

    assert_eq!(labels(&s), ["busy", "sparse"]);
    let parts: Vec<usize> = s.proposal().unwrap().variations.iter().map(|v| v.parts.len()).collect();
    assert_eq!(parts, [2, 2]);

    assert!(s.pick_variation(id, None, 1));
    assert_eq!(tracks_the_selected_variation_changes(&s), [drums, bass]);
    s.accept(id).unwrap();
    assert_eq!(note_counts_of_bass_and_drums(&s, bass, drums), (1, 1), "the sparse one, on both tracks");
}

#[test]
fn rewriting_one_track_of_a_variation_keeps_its_other_tracks() {
    let (mut s, bass, drums) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", Some("busy"), None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", Some("busy"), Some(id), BASS_LINE).unwrap();

    write_bar_3_of(&mut s, "Drums", Some("busy"), Some(id), "3.1.000 kick 1/16 v110").unwrap();

    assert_eq!(labels(&s), ["busy"]);
    assert_eq!(tracks_the_selected_variation_changes(&s), [drums, bass]);
    let added: Vec<usize> = s.proposal().unwrap().picked_ignoring_locks().iter().map(|part| part.added.len()).collect();
    assert_eq!(added, [1, 2]);
}

#[test]
fn a_write_that_cannot_be_used_leaves_a_proposal_over_several_tracks_as_it_was() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    let before = s.proposal().unwrap().clone();

    write_bar_3_of(&mut s, "Bass", None, Some(id), "3.1.000 kick 1/4 v100").unwrap_err();

    assert_eq!(s.proposal(), Some(&before));
}

#[test]
fn the_chat_context_names_every_track_an_open_proposal_changes() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();

    let context = s.chat_context(&[], None);

    assert!(context.contains("It changes the tracks \"Drums\" and \"Bass\"."), "{context}");
}

const STILL_OPEN: &str = "A change you proposed is still open: it has not been accepted or rejected, and the music is unchanged.";

#[test]
fn the_chat_context_ends_with_one_line_naming_three_changed_tracks_as_a_list_ending_in_and() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    write_bar_3_of(&mut s, "Bass", None, Some(id), BASS_LINE).unwrap();
    write_bar_3_of(&mut s, "Synth", None, Some(id), BAR_3_REWRITE).unwrap();

    let context = s.chat_context(&[], None);

    let leave_out_how = " To leave a track out of it, or take one back in, call pick_variation with the track and the variation \"left out\" or \"taken in\".";
    let line = format!("{STILL_OPEN} It changes the tracks \"Drums\", \"Bass\" and \"Synth\".{leave_out_how}\n");
    assert!(context.ends_with(&line), "{context}");
}

#[test]
fn the_chat_context_ends_with_one_line_naming_the_track_the_variations_and_the_one_selected() {
    let (mut s, id) = three_variations_of_bar_3_and_their_proposal_id();
    s.pick_variation(id, None, 1);

    let context = s.chat_context(&[], None);

    let line = format!(
        "{STILL_OPEN} It changes the track \"Synth\". It offers variations \"busy\", \"sparse\", \"high\"; the user has selected \"sparse\".\n"
    );
    assert!(context.ends_with(&line), "{context}");
}

#[test]
fn shortening_the_project_under_any_part_of_a_proposal_discards_all_of_it() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Drums", None, None, BEAT).unwrap().id;
    s.write_notes(NotesWrite {
        into: Some(id),
        ..NotesWrite::new("Bass", 4, 4, "4.1.000 C2 1/4 v100")
    })
    .unwrap();

    s.edit(vec![Command::SetLength { bars: 3 }]).unwrap();

    assert!(s.proposal().is_none(), "the bass's part in bar 4 is past the new end, so all of the proposal goes");
}

fn fixture_8_bars_long_with_empty_bass_and_drums() -> (Session, TrackId, TrackId) {
    let (mut s, bass, drums) = fixture_with_empty_bass_and_drums();
    s.edit(vec![Command::SetLength { bars: 8 }]).unwrap();
    (s, bass, drums)
}

fn copy(
    track_or_every_track: Option<&'static str>,
    from_first_and_last_bar: (u32, u32),
    to_start_bar: u32,
    times_in_a_row: u32,
) -> BarsCopy<'static> {
    BarsCopy {
        track: track_or_every_track,
        to_track: None,
        from_start_bar: from_first_and_last_bar.0,
        from_end_bar: from_first_and_last_bar.1,
        to_start_bar,
        to_beat: 0,
        times: times_in_a_row,
        variation: None,
        into: None,
        summary: "",
        on_top: false,
    }
}

fn bar_from_1_each_note_starts_in(s: &Session, track: TrackId) -> Vec<u64> {
    s.project().timeline_notes().iter().filter(|n| n.track == track).map(|n| n.start_tick / BAR + 1).collect()
}

#[test]
fn bars_are_copied_to_another_place_as_a_proposal() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let synth = s.project().tracks()[0].id;
    let before = summary(s.project());

    let copied = s.copy_bars(copy(Some("Synth"), (3, 4), 5, 1)).unwrap();
    let proposal = s.proposal().unwrap().clone();

    assert_eq!(copied.id, proposal.id);
    assert_eq!((copied.to.as_str(), copied.filled.as_slice(), copied.replaced), ("bars 5 to 6", [("Synth".to_string(), 3)].as_slice(), 0));

    assert_eq!(summary(s.project()), before, "nothing changes until it is accepted");
    let part = proposal.picked_ignoring_locks()[0];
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
    assert_eq!(bar_from_1_each_note_starts_in(&s, synth), [3, 3, 4, 5, 5, 6]);
}

#[test]
fn bars_are_copied_several_times_in_a_row() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let synth = s.project().tracks()[0].id;

    let id = s.copy_bars(copy(Some("Synth"), (3, 3), 5, 4)).unwrap().id;

    s.accept(id).unwrap();
    assert_eq!(
        bar_from_1_each_note_starts_in(&s, synth),
        [3, 3, 4, 5, 5, 6, 6, 7, 7, 8, 8],
        "bar 3's two notes again in each of bars 5 to 8"
    );
}

#[test]
fn what_was_in_the_bars_copied_to_gives_way() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let synth = s.project().tracks()[0].id;

    let id = s.copy_bars(copy(Some("Synth"), (4, 4), 3, 1)).unwrap().id;

    assert_eq!(
        s.proposal().unwrap().picked_ignoring_locks()[0].removed.len(),
        2,
        "bar 4's one note over bar 3's two: the two give way"
    );
    s.accept(id).unwrap();
    assert_eq!(summary(s.project()), [(G4, BAR_3, QUARTER, 100), (G4, BAR_3 + BAR, QUARTER, 100)]);
    assert_eq!(bar_from_1_each_note_starts_in(&s, synth), [3, 4]);
}

#[test]
fn with_no_track_named_every_tracks_bars_are_copied_and_a_silent_track_stays_silent_there() {
    let (mut s, bass, drums) = fixture_8_bars_long_with_empty_bass_and_drums();
    let synth = s.project().tracks()[0].id;
    let bass_line_in_bar_3 = (bass, C2, BAR_3);
    let stray_bass_note_in_bar_6_where_the_copy_lands = (bass, C2, 5 * BAR);
    let drum_hit_in_bar_5_where_the_copy_lands = (drums, C2, 4 * BAR);
    for (track, pitch, start_tick) in [bass_line_in_bar_3, stray_bass_note_in_bar_6_where_the_copy_lands, drum_hit_in_bar_5_where_the_copy_lands] {
        add_a_quarter_by_hand(&mut s, track, pitch, start_tick);
    }

    let id = s.copy_bars(copy(None, (3, 4), 5, 1)).unwrap().id;

    assert_eq!(tracks_the_selected_variation_changes(&s), [synth, bass, drums], "every track with notes in either place");
    s.accept(id).unwrap();
    assert_eq!(bar_from_1_each_note_starts_in(&s, synth), [3, 3, 4, 5, 5, 6]);
    assert_eq!(bar_from_1_each_note_starts_in(&s, bass), [3, 5], "bars 5 and 6 are as bars 3 and 4: the stray note is gone");
    assert_eq!(bar_from_1_each_note_starts_in(&s, drums), Vec::<u64>::new(), "silent in bars 3 and 4, so silent in 5 and 6");
}

fn on_top(copy: BarsCopy<'static>) -> BarsCopy<'static> {
    BarsCopy { on_top: true, ..copy }
}

#[test]
fn a_copy_on_top_keeps_the_notes_in_the_bars_copied_to_and_adds_the_copy() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let synth = s.project().tracks()[0].id;

    let copied = s.copy_bars(on_top(copy(Some("Synth"), (3, 3), 4, 1))).unwrap();

    assert_eq!((copied.filled.as_slice(), copied.replaced, copied.on_top), ([("Synth".to_string(), 2)].as_slice(), 0, true));
    assert_eq!(s.proposal().unwrap().picked_ignoring_locks()[0].removed, [], "nothing gives way");
    s.accept(copied.id).unwrap();
    assert_eq!(
        summary(s.project()),
        [(C4, BAR_3, QUARTER, 100), (E4, BAR_3 + QUARTER, QUARTER, 100), (C4, BAR_3 + BAR, QUARTER, 100), (G4, BAR_3 + BAR, QUARTER, 100), (E4, BAR_3 + BAR + QUARTER, QUARTER, 100)],
        "bar 4's G4 stays, under bar 3's C4 and E4"
    );
    assert_eq!(bar_from_1_each_note_starts_in(&s, synth), [3, 3, 4, 4, 4]);
}

#[test]
fn with_every_track_on_top_a_track_silent_in_the_bars_copied_is_left_as_it_is() {
    let (mut s, bass, drums) = fixture_8_bars_long_with_empty_bass_and_drums();
    let synth = s.project().tracks()[0].id;
    for (track, pitch, start_tick) in [(bass, C2, BAR_3), (bass, C2, 5 * BAR), (drums, C2, 4 * BAR)] {
        add_a_quarter_by_hand(&mut s, track, pitch, start_tick);
    }

    let copied = s.copy_bars(on_top(copy(None, (3, 4), 5, 1))).unwrap();

    assert_eq!(tracks_the_selected_variation_changes(&s), [synth, bass], "the drums are silent in bars 3 and 4");
    assert_eq!((copied.cleared.len(), copied.replaced), (0, 0));
    s.accept(copied.id).unwrap();
    assert_eq!(bar_from_1_each_note_starts_in(&s, synth), [3, 3, 4, 5, 5, 6]);
    assert_eq!(bar_from_1_each_note_starts_in(&s, bass), [3, 5, 6], "bar 3's note copied to bar 5, and bar 6's own note stays");
    assert_eq!(bar_from_1_each_note_starts_in(&s, drums), [5], "the drum hit in bar 5 stays");
}

#[test]
fn copies_on_top_that_would_land_on_the_bars_being_copied_are_still_refused() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    assert_eq!(
        s.copy_bars(on_top(copy(Some("Synth"), (3, 4), 4, 1))).unwrap_err(),
        CopyError::OntoItself { from: "bars 3 to 4".to_string(), to: "bars 4 to 5".to_string() }
    );
}

#[test]
fn a_copy_on_top_joining_a_proposal_keeps_what_it_proposes_in_those_bars_and_takes_nothing_away() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let synth = s.project().tracks()[0].id;
    let id = s.write_notes(NotesWrite::new("Synth", 4, 4, "4.3.000 A4 1/4 v90")).unwrap().id;

    let copied = s.copy_bars(BarsCopy { into: Some(id), ..on_top(copy(Some("Synth"), (3, 3), 4, 1)) }).unwrap();

    assert_eq!((copied.id, copied.replaced), (id, 0));
    s.accept(id).unwrap();
    assert_eq!(
        summary(s.project()),
        [
            (C4, BAR_3, QUARTER, 100),
            (E4, BAR_3 + QUARTER, QUARTER, 100),
            (C4, BAR_3 + BAR, QUARTER, 100),
            (E4, BAR_3 + BAR + QUARTER, QUARTER, 100),
            (A4, BAR_3 + BAR + 2 * QUARTER, QUARTER, 90),
        ],
        "the written A4 stays, the G4 it replaced stays gone, and the copy is on top"
    );
    assert_eq!(bar_from_1_each_note_starts_in(&s, synth), [3, 3, 4, 4, 4]);
}

#[test]
fn a_section_just_proposed_can_be_laid_out_in_the_same_proposal() {
    let (mut s, bass, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    let laid_out = s.copy_bars(BarsCopy { into: Some(id), ..copy(Some("Bass"), (3, 3), 4, 5) }).unwrap();

    assert_eq!(laid_out.id, id, "one proposal");
    assert_eq!(s.proposal().unwrap().picked_ignoring_locks().len(), 1);
    s.accept(id).unwrap();
    assert_eq!(
        bar_from_1_each_note_starts_in(&s, bass),
        [3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8],
        "the bass line of bar 3, only proposed and not yet in the music, is copied all the same"
    );
    s.undo().unwrap();
    assert_eq!(bar_from_1_each_note_starts_in(&s, bass), Vec::<u64>::new(), "and one undo step");
}

#[test]
fn a_copy_within_a_variation_copies_that_variations_notes() {
    let (mut s, bass, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;
    write_bar_3_of(&mut s, "Bass", Some("sparse"), Some(id), "3.1.000 C2 1/1 v100").unwrap();

    s.copy_bars(BarsCopy { variation: Some("sparse"), into: Some(id), ..copy(Some("Bass"), (3, 3), 4, 1) }).unwrap();

    assert_eq!(labels(&s), ["busy", "sparse"]);
    assert!(s.pick_variation(id, None, 1));
    s.accept(id).unwrap();
    assert_eq!(bar_from_1_each_note_starts_in(&s, bass), [3, 4], "the sparse variation's one note, in both bars");
}

#[test]
fn a_copy_on_top_within_a_variation_laid_several_times_keeps_what_that_variation_writes_where_it_lands() {
    let (mut s, bass, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;
    write_bar_3_of(&mut s, "Bass", Some("sparse"), Some(id), "3.1.000 C2 1/1 v100").unwrap();
    s.write_notes(NotesWrite { variation: Some("sparse"), into: Some(id), ..NotesWrite::new("Bass", 5, 5, "5.3.000 G2 1/4 v100") }).unwrap();

    let copied = s.copy_bars(BarsCopy { variation: Some("sparse"), into: Some(id), ..on_top(copy(Some("Bass"), (3, 3), 4, 2)) }).unwrap();

    assert_eq!((copied.filled.as_slice(), copied.replaced), ([("Bass".to_string(), 2)].as_slice(), 0));
    assert!(s.pick_variation(id, None, 1));
    s.accept(id).unwrap();
    assert_eq!(bar_from_1_each_note_starts_in(&s, bass), [3, 4, 5, 5], "the sparse note in bars 4 and 5, and the G2 written in bar 5 stays");
}

#[test]
fn a_copy_that_cannot_be_made_says_what_to_do_and_leaves_an_open_proposal_alone() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let open = write_over_bars(&mut s, "Synth", 3, 3, BAR_3_REWRITE).unwrap().clone();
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
    let (mut s, bass, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let first = write_bar_3_of(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    let refused = s.copy_bars(copy(Some("Bass"), (3, 3), 4, 1)).unwrap_err();
    assert!(
        matches!(refused, CopyError::NothingToCopy { .. }),
        "the bass line is only proposed, so a copy that does not join that proposal finds nothing on the bass: {refused}"
    );

    let second = s.copy_bars(copy(Some("Synth"), (3, 3), 5, 1)).unwrap().id;
    assert_ne!(second, first);
    assert!(!tracks_the_selected_variation_changes(&s).contains(&bass));
}

#[test]
fn a_copy_of_silent_bars_clears_what_was_only_proposed_where_it_goes() {
    let (mut s, bass, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;

    let copied = s.copy_bars(BarsCopy { into: Some(id), ..copy(Some("Bass"), (5, 5), 3, 1) }).unwrap();

    assert_eq!(
        (copied.cleared.as_slice(), copied.replaced),
        (["Bass".to_string()].as_slice(), 2),
        "bar 5 is silent on every track, so the bass line only proposed in bar 3 is cleared"
    );
    s.accept(id).unwrap();
    assert_eq!(bar_from_1_each_note_starts_in(&s, bass), Vec::<u64>::new(), "bar 3 is as bar 5: silent");
}

#[test]
fn a_copy_says_what_it_filled_what_it_cleared_and_what_gave_way() {
    let (mut s, bass, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    add_a_quarter_by_hand(&mut s, bass, C2, 4 * BAR);

    let copied = s.copy_bars(copy(None, (3, 4), 5, 2)).unwrap();

    assert_eq!(copied.to, "bars 5 to 8", "bars 3 and 4 of every track, twice in a row from bar 5");
    assert_eq!(copied.filled, [("Synth".to_string(), 6)], "the synth's three notes of bars 3 and 4, twice");
    assert_eq!(copied.cleared, ["Bass".to_string()], "the bass has nothing in bars 3 and 4");
    assert_eq!(copied.replaced, 1, "the bass's one note in bar 5 gives way");
}

#[test]
fn a_copy_that_is_not_of_the_open_proposals_kind_is_told_so_before_anything_about_notes() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let set = write_bar_3_of(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;

    let unlabelled = s.copy_bars(BarsCopy { into: Some(set), ..copy(Some("Bass"), (3, 3), 4, 1) }).unwrap_err();
    assert_eq!(unlabelled, CopyError::AmongVariations { labels: vec!["busy".to_string()] });
    assert!(unlabelled.to_string().contains("this copy has no variation label"), "{unlabelled}");

    let plain = write_bar_3_of(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;
    let labelled = s
        .copy_bars(BarsCopy { variation: Some("busy"), into: Some(plain), ..copy(Some("Bass"), (3, 3), 4, 1) })
        .unwrap_err();
    assert_eq!(labelled, CopyError::BesidePlain);
    assert!(labelled.to_string().contains("Copy with variation null"), "{labelled}");
}

#[test]
fn bars_written_after_a_copy_are_rewritten_and_the_other_copies_stay() {
    let (mut s, bass, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let id = write_bar_3_of(&mut s, "Bass", None, None, BASS_LINE).unwrap().id;
    s.copy_bars(BarsCopy { into: Some(id), ..copy(Some("Bass"), (3, 3), 4, 5) }).unwrap();

    let bar_6_varied_with_one_long_note_where_the_copy_put_two =
        NotesWrite { into: Some(id), ..NotesWrite::new("Bass", 6, 6, "6.1.000 C2 1/1 v100") };
    s.write_notes(bar_6_varied_with_one_long_note_where_the_copy_put_two).unwrap();

    s.accept(id).unwrap();
    assert_eq!(bar_from_1_each_note_starts_in(&s, bass), [3, 3, 4, 4, 5, 5, 6, 7, 7, 8, 8]);
}

#[test]
fn a_note_that_rings_past_the_bars_copied_is_copied_whole() {
    let (mut s, bass, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    s.edit(vec![Command::AddNote { track: bass, pitch: C2, start_tick: BAR_3, duration_ticks: 2 * BAR, velocity: 100, lyric: Lyric::NONE }]).unwrap();

    let id = s.copy_bars(copy(Some("Bass"), (3, 3), 6, 1)).unwrap().id;

    assert_eq!(s.proposal().unwrap().picked_ignoring_locks()[0].added, [Note::new(C2, 5 * BAR, 2 * BAR, 100)]);
    assert_eq!(id, s.proposal().unwrap().id);
}

#[test]
fn a_track_that_is_not_there_is_said_before_times_of_zero() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let refused = s.copy_bars(copy(Some("Keys"), (3, 4), 5, 0)).unwrap_err();
    assert!(matches!(refused, CopyError::UnknownTrack { .. }), "{refused}");
}

#[test]
fn times_of_zero_is_said_before_a_backwards_range() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    assert_eq!(s.copy_bars(copy(Some("Synth"), (4, 3), 5, 0)).unwrap_err(), CopyError::NoTimes);
}

#[test]
fn a_backwards_range_to_copy_is_said_before_bars_past_the_end() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (10, 9), 1, 1)).unwrap_err(),
        CopyError::Region(RegionError::BadBarRange { start_bar: 10, end_bar: 9 })
    );
}

#[test]
fn bars_to_copy_past_the_end_are_said_before_a_bad_place_to_copy_them_to() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    assert_eq!(
        s.copy_bars(copy(None, (8, 9), 0, 1)).unwrap_err(),
        CopyError::FromBeyondProject { from: "bars 8 to 9".to_string(), length_bars: 8 }
    );
}

#[test]
fn a_bad_place_to_copy_to_is_said_before_copies_onto_themselves() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (1, 2), 0, 1)).unwrap_err(),
        CopyError::Region(RegionError::BadBarRange { start_bar: 0, end_bar: 1 })
    );
}

#[test]
fn copying_to_the_last_bar_there_could_be_is_refused_as_a_bad_place_to_copy_to() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (1, 1), u32::MAX, 1)).unwrap_err(),
        CopyError::Region(RegionError::BadBarRange { start_bar: u32::MAX, end_bar: u32::MAX - 1 })
    );
}

#[test]
fn copies_onto_themselves_are_said_before_copies_past_the_end() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (3, 4), 4, 5)).unwrap_err(),
        CopyError::OntoItself { from: "bars 3 to 4".to_string(), to: "bars 4 to 13".to_string() }
    );
}

#[test]
fn copying_a_huge_number_of_times_is_refused_as_past_the_end() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    assert_eq!(
        s.copy_bars(copy(Some("Synth"), (3, 4), 5, u32::MAX)).unwrap_err(),
        CopyError::BeyondProject { to: format!("bars 5 to {}", u32::MAX - 1), length_bars: 8 }
    );
}

#[test]
fn copies_past_the_end_are_said_before_a_copy_of_the_wrong_kind() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let set = write_bar_3_of(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;
    let refused = s.copy_bars(BarsCopy { into: Some(set), ..copy(Some("Bass"), (3, 4), 8, 1) }).unwrap_err();
    assert_eq!(refused, CopyError::BeyondProject { to: "bars 8 to 9".to_string(), length_bars: 8 });
}

#[test]
fn a_copy_of_the_wrong_kind_is_said_before_there_being_nothing_to_copy() {
    let (mut s, _, _) = fixture_8_bars_long_with_empty_bass_and_drums();
    let set = write_bar_3_of(&mut s, "Bass", Some("busy"), None, BASS_LINE).unwrap().id;
    let refused = s.copy_bars(BarsCopy { into: Some(set), ..copy(Some("Bass"), (1, 1), 2, 1) }).unwrap_err();
    assert_eq!(refused, CopyError::AmongVariations { labels: vec!["busy".to_string()] });
}

#[test]
fn a_write_to_a_track_that_is_not_there_is_said_before_a_backwards_range() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    assert!(matches!(write_over_bars(&mut s, "Bass", 3, 2, ""), Err(WriteError::UnknownTrack { .. })));
}

#[test]
fn a_backwards_range_is_said_before_a_range_past_the_end() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    assert_eq!(write_over_bars(&mut s, "Synth", 9, 8, "").unwrap_err(), WriteError::Region(RegionError::BadBarRange { start_bar: 9, end_bar: 8 }));
}

#[test]
fn a_range_past_the_end_is_said_before_notes_that_cannot_be_read() {
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    assert_eq!(
        write_over_bars(&mut s, "Synth", 4, 5, "not a note").unwrap_err(),
        WriteError::BeyondProject { bars: "bars 4 to 5".to_string(), length_bars: 4 }
    );
}

#[test]
fn a_note_written_longer_than_a_project_holds_is_refused_and_nothing_is_proposed() {
    for length in [u64::MAX, (1 << 40) + 1] {
        let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
        let refused = write_over_bars(&mut s, "Synth", 3, 3, &format!("3.1.000 C4 {length}tk v96")).map(|_| ());
        assert!(matches!(refused, Err(WriteError::Notes(_))), "{length}tk: {refused:?}");
        assert!(s.proposal().is_none());
        assert_eq!(s.hearing(), Hearing::Original);
    }
    let mut s = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    assert!(write_over_bars(&mut s, "Synth", 3, 3, "3.1.000 C4 1099511627776tk v96").is_ok());
}

#[test]
fn a_note_of_any_length_built_by_hand_can_still_be_described() {
    let (p, _) = project_with(vec![Note::new(C4, 0, u64::MAX, 100)]);
    let context = Session::new(p).chat_context(&[], None);
    assert!(context.contains("\"Synth\""));
}

fn lines_in_bar_3(count: usize) -> String {
    (0..count).map(|_| "3.1.000 C2 1/16 v100\n").collect()
}

#[test]
fn a_copy_that_would_add_more_notes_than_a_proposal_may_is_refused_and_the_open_proposal_stays() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    s.edit(vec![Command::SetLength { bars: 999 }]).unwrap();
    let id = write_bar_3_of(&mut s, "Bass", None, None, &lines_in_bar_3(25)).unwrap().id;
    let before = s.proposal().cloned();

    let refused = s.copy_bars(BarsCopy { into: Some(id), ..copy(Some("Bass"), (3, 3), 4, 996) });

    assert_eq!(
        refused.map(|_| ()).unwrap_err().to_string(),
        "nothing was copied: a proposal adds at most 20000 notes more than it takes away, and this one would add 24900. \
         Propose fewer bars, or fewer copies, at a time."
    );
    assert_eq!(s.proposal().cloned(), before);
}

#[test]
fn a_write_may_add_as_many_notes_as_a_proposal_may_and_no_more() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    let refused = write_bar_3_of(&mut s, "Bass", None, None, &lines_in_bar_3(20_001)).map(|_| ());
    assert!(refused.unwrap_err().to_string().starts_with("nothing was written: a proposal adds at most 20000 notes"));
    assert!(s.proposal().is_none());

    assert!(write_bar_3_of(&mut s, "Bass", None, None, &lines_in_bar_3(20_000)).is_ok());
}

fn a_session_over_a_saved_bar_of(notes: u64) -> Session {
    let crowded = (0..notes).map(|i| Note::new(C4, i % BAR, 1, 100)).collect();
    let (many, _) = project_with(crowded);
    Session::new(saw_core::Project::from_file_text(&many.to_file_text()).unwrap())
}

#[test]
fn a_write_over_a_bar_of_many_notes_is_proposed_heard_accepted_and_undone_without_stalling() {
    let mut s = a_session_over_a_saved_bar_of(50_000);
    let before = summary(s.project());

    let started = std::time::Instant::now();
    let id = write_over_bars(&mut s, "Synth", 3, 3, "3.1.000 C4 1/4 v100").unwrap().id;
    s.hear(Hearing::Proposal);
    assert_eq!(s.audible().timeline_notes().len(), 1);
    s.accept(id).unwrap();
    s.undo().unwrap();
    let took = started.elapsed();

    assert_eq!(summary(s.project()), before);
    assert!(took < std::time::Duration::from_secs(5), "took {took:?}");
}

#[test]
fn a_copy_may_add_as_many_notes_as_a_proposal_may_and_no_more() {
    let (mut s, _, _) = fixture_with_empty_bass_and_drums();
    s.edit(vec![Command::SetLength { bars: 999 }]).unwrap();
    let id = write_bar_3_of(&mut s, "Bass", None, None, &lines_in_bar_3(25)).unwrap().id;
    s.accept(id).unwrap();

    let refused = s.copy_bars(copy(Some("Bass"), (3, 3), 4, 801)).map(|_| ());
    assert!(refused.unwrap_err().to_string().contains("would add 20025"));
    assert!(s.proposal().is_none());

    assert!(s.copy_bars(copy(Some("Bass"), (3, 3), 4, 800)).is_ok());
}

#[test]
fn a_proposed_note_where_clips_overlap_lands_in_the_clip_listed_first_as_a_note_added_by_hand_does() {
    let mut p = four_four();
    let track = p.add_track("Synth");
    let listed_first = p.add_clip(Clip::midi(2 * BAR, Vec::new()));
    let listed_second = p.add_clip(Clip::midi(2 * BAR, Vec::new()));
    p.place_clip(track, listed_first, 0);
    p.place_clip(track, listed_second, BAR);
    let mut by_hand = p.clone();
    by_hand
        .apply(Command::AddNote { track, pitch: C4, start_tick: BAR, duration_ticks: QUARTER, velocity: 100, lyric: Lyric::NONE })
        .unwrap();
    let mut s = Session::new(p);

    s.write_notes(NotesWrite::new("Synth", 2, 2, "2.1.000 C4 1/4 v100")).unwrap();
    s.hear(Hearing::Proposal);
    let heard = s.audible();

    let notes_in = |p: &saw_core::Project| [listed_first, listed_second].map(|clip| p.clip(clip).unwrap().notes().len());
    assert_eq!(notes_in(&by_hand), [1, 0]);
    assert_eq!(notes_in(&heard), notes_in(&by_hand));
}
