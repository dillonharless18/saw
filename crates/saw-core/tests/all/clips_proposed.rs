use std::ops::Range;

use crate::common;

use common::{BAR, C4, E4, QUARTER, clips_on_track, four_four_bars_long};
use saw_core::{Clip, Command, Note, NotesWrite, Project, Session, TrackId, Transform, TransformTarget};

const UP_A_TONE: Transform = Transform::Transpose { semitones: 2 };

struct Keys {
    session: Session,
    track: TrackId,
}

fn bars(first: u64, last: u64) -> Range<u64> {
    (first - 1) * BAR..last * BAR
}

fn note_in_bar(pitch: u8, bar: u64) -> Note {
    Note::new(pitch, (bar - 1) * BAR, QUARTER, 100)
}

fn keys_with(clips: &[(Range<u64>, Vec<Note>)]) -> Keys {
    let mut project = four_four_bars_long(16);
    let track = project.add_track("Keys");
    for (span, notes) in clips {
        let clip = project.add_clip(Clip::midi(span.end - span.start, notes.clone()).named("Verse"));
        project.place_clip(track, clip, span.start);
    }
    Keys { session: Session::new(project), track }
}

fn spans_on(p: &Project, track: TrackId) -> Vec<Range<u64>> {
    clips_on_track(p, track).iter().map(|on| on.placement.start_tick..on.placement.start_tick + on.clip.length_ticks).collect()
}

fn clips_proposed(s: &Session) -> Vec<Range<u64>> {
    let proposal = s.proposal().expect("a proposal is open");
    proposal.picked_ignoring_locks().into_iter().flat_map(|part| s.project().clips_made_by(part)).collect()
}

fn clips_accept_makes(s: &mut Session, track: TrackId) -> Vec<Range<u64>> {
    let before = spans_on(s.project(), track);
    let id = s.proposal().expect("a proposal is open").id;
    s.accept(id).expect("the proposal applies");
    spans_on(s.project(), track).into_iter().filter(|span| !before.contains(span)).collect()
}

fn proposed_and_made(keys: &mut Keys) -> (Vec<Range<u64>>, Vec<Range<u64>>) {
    let proposed = clips_proposed(&keys.session);
    (proposed, clips_accept_makes(&mut keys.session, keys.track))
}

#[test]
fn a_write_over_a_clip_with_bars_left_silent_proposes_a_clip_over_each_gap_it_takes_as_accept_makes() {
    let mut keys = keys_with(&[(bars(3, 3), vec![])]);
    keys.session.write_notes(NotesWrite::new("Keys", 1, 5, "1.1.000 C4 1/4 v100\n2.1.000 E4 1/4 v100")).unwrap();

    let (proposed, made) = proposed_and_made(&mut keys);

    assert_eq!(proposed, [bars(1, 2), bars(4, 5)]);
    assert_eq!(proposed, made);
}

#[test]
fn two_writes_joined_over_one_empty_stretch_propose_a_clip_for_each_as_accept_makes() {
    let mut keys = keys_with(&[]);
    let id = keys.session.write_notes(NotesWrite::new("Keys", 1, 1, "1.1.000 C4 1/4 v100")).unwrap().id;
    keys.session.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Keys", 4, 4, "4.1.000 C4 1/4 v100") }).unwrap();

    let (proposed, made) = proposed_and_made(&mut keys);

    assert_eq!(proposed, [bars(1, 1), bars(4, 4)]);
    assert_eq!(proposed, made);
}

#[test]
fn notes_brought_back_with_an_empty_bar_between_them_propose_one_clip_over_them_all_as_accept_makes() {
    let mut keys = keys_with(&[(bars(1, 5), vec![note_in_bar(C4, 1), note_in_bar(E4, 5)])]);
    let target = TransformTarget::Bars { track: "Keys", start_bar: 1, end_bar: 5, pitches: "" };
    let id = keys.session.transform_notes(target, UP_A_TONE).unwrap().id;
    keys.session.reject();
    let clip = clips_on_track(keys.session.project(), keys.track)[0].placement.clip;
    keys.session.edit(vec![Command::DeleteClip { clip }]).unwrap();
    keys.session.bring_back(id).expect("the transform comes back");

    let (proposed, made) = proposed_and_made(&mut keys);

    assert_eq!(proposed, [bars(1, 5)]);
    assert_eq!(proposed, made);
}

#[test]
fn a_write_over_a_clip_ending_inside_a_bar_proposes_clips_from_the_next_bar_line_as_accept_makes() {
    let mut keys = keys_with(&[(0..BAR + QUARTER, vec![])]);
    keys.session.write_notes(NotesWrite::new("Keys", 1, 4, "3.1.000 C4 1/4 v100")).unwrap();

    let (proposed, made) = proposed_and_made(&mut keys);

    assert_eq!(proposed, [bars(3, 4)]);
    assert_eq!(proposed, made);
}

#[test]
fn a_transform_across_a_gap_proposes_no_clip_as_accept_makes_none() {
    let mut keys = keys_with(&[(bars(1, 1), vec![note_in_bar(C4, 1)]), (bars(4, 4), vec![note_in_bar(C4, 1)])]);
    let target = TransformTarget::Bars { track: "Keys", start_bar: 1, end_bar: 4, pitches: "" };
    keys.session.transform_notes(target, UP_A_TONE).unwrap();

    let (proposed, made) = proposed_and_made(&mut keys);

    assert_eq!(proposed, Vec::<Range<u64>>::new());
    assert_eq!(proposed, made);
}
