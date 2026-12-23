use crate::common;

use common::{BAR, C4, C5, E4, G4, QUARTER, open_proposal_on, placed, refs, summary};
use saw_core::{Clip, ClipId, ClipPlacement, Command, CommandError, LeftOut, Note, NoteRef, PADS, Pad, Project, Session, Sound, TimeSignature, TrackId, TrackKind, WhySetAside};

const BARS: u32 = 16;
const BAR_5: u64 = 4 * BAR;
const BAR_6: u64 = 5 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_9: u64 = 8 * BAR;
const BAR_10: u64 = 9 * BAR;
const BAR_11: u64 = 10 * BAR;
const BAR_12: u64 = 11 * BAR;
const PROJECT_END: u64 = BARS as u64 * BAR;
const LAST_QUARTER: u64 = 3 * QUARTER;

struct Keys {
    session: Session,
    track: TrackId,
    verse: ClipId,
    hook: ClipId,
}

fn sixteen_bars() -> Project {
    let mut project = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    project
}

fn keys_with_a_verse_and_a_hook_on_bar_11() -> Keys {
    let mut project = sixteen_bars();
    let track = project.add_track("Keys");
    let verse = project.add_clip(Clip::midi(BAR_5, vec![played(C4, 0)]).named("Verse"));
    let hook = project.add_clip(Clip::midi(BAR, vec![]).named("Hook"));
    project.place_clip(track, verse, 0);
    project.place_clip(track, hook, BAR_11);
    Keys { session: Session::new(project), track, verse, hook }
}

fn played(pitch: u8, start_tick: u64) -> Note {
    Note::new(pitch, start_tick, QUARTER, 90)
}

fn added_notes(s: &Session, added: &[NoteRef]) -> Vec<(u8, u64, u64, u8)> {
    let notes = s.project().timeline_notes();
    added
        .iter()
        .map(|r| notes.iter().find(|n| n.id == *r).map(|n| (n.pitch, n.start_tick, n.duration_ticks, n.velocity)).expect("an added note is on the timeline"))
        .collect()
}

#[test]
fn a_pass_adds_its_notes_beside_the_existing_ones_and_one_undo_removes_exactly_them() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();
    let before = summary(keys.session.project());
    let steps_before = keys.session.done_step_ids().len();

    let joined = keys.session.record_pass(keys.track, &[played(C4, 0), played(E4, QUARTER), played(G4, BAR)], None).unwrap();

    assert_eq!(joined.left_out, LeftOut::default());
    assert_eq!(added_notes(&keys.session, &joined.added), [(C4, 0, QUARTER, 90), (E4, QUARTER, QUARTER, 90), (G4, BAR, QUARTER, 90)]);
    assert_eq!(keys.session.project().timeline_notes().len(), 4, "the note already at C4 on the first beat is kept beside the one played");
    assert!(joined.added.iter().all(|r| r.clip == keys.verse));
    assert_eq!(keys.session.done_step_ids().len(), steps_before + 1, "the pass is one undo step");

    keys.session.undo().unwrap();
    assert_eq!(summary(keys.session.project()), before);

    keys.session.redo().unwrap();
    let after_redo: Vec<NoteRef> = refs(keys.session.project()).into_iter().filter(|r| joined.added.contains(r)).collect();
    assert_eq!(after_redo, joined.added, "redo brings back the same ids");
}

#[test]
fn a_pass_into_empty_bars_makes_bar_aligned_clips_over_its_span_as_paste_does_and_never_cuts_a_neighbour() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();
    let before = placed(keys.session.project(), keys.track);
    let held_into_bar_12 = Note::new(C4, BAR_10 + LAST_QUARTER, 2 * BAR, 90);
    let into_bars_6_7_9_and_10 = [played(C4, BAR_6 + QUARTER), played(E4, BAR_7), played(G4, BAR_9), held_into_bar_12];

    let joined = keys.session.record_pass(keys.track, &into_bars_6_7_9_and_10, None).unwrap();

    let after = placed(keys.session.project(), keys.track);
    let starts_and_lengths: Vec<(u64, u64)> = after.iter().map(|&(_, start, length)| (start, length)).collect();
    assert_eq!(starts_and_lengths, [(0, BAR_5), (BAR_6, 5 * BAR), (BAR_11, BAR), (BAR_12, BAR)], "bars 6 to 10 and 12, from the first start to the last end, not bar 5");
    assert!(after.contains(&(keys.verse, 0, BAR_5)) && after.contains(&(keys.hook, BAR_11, BAR)), "the neighbours are neither grown nor cut");
    assert_eq!(
        added_notes(&keys.session, &joined.added),
        [(C4, BAR_6 + QUARTER, QUARTER, 90), (E4, BAR_7, QUARTER, 90), (G4, BAR_9, QUARTER, 90), (C4, BAR_10 + LAST_QUARTER, 2 * BAR, 90)]
    );
    assert!(joined.added.iter().all(|r| r.clip != keys.verse && r.clip != keys.hook));
    assert_eq!(joined.left_out, LeftOut::default());

    keys.session.undo().unwrap();
    assert_eq!(placed(keys.session.project(), keys.track), before, "one undo takes the new clips away with the notes");
}

#[test]
fn a_pass_held_past_the_end_fills_only_up_to_the_end() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();
    let last_bar = PROJECT_END - BAR;

    keys.session.record_pass(keys.track, &[Note::new(E4, last_bar, 4 * BAR, 90)], None).unwrap();

    let starts_and_lengths: Vec<(u64, u64)> = placed(keys.session.project(), keys.track).iter().map(|&(_, start, length)| (start, length)).collect();
    assert_eq!(starts_and_lengths, [(0, BAR_5), (BAR_11, BAR), (last_bar, BAR)]);
}

#[test]
fn two_notes_at_the_same_pitch_and_start_in_one_pass_are_both_kept() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();

    let joined = keys.session.record_pass(keys.track, &[played(E4, QUARTER), played(E4, QUARTER)], None).unwrap();

    assert_eq!(added_notes(&keys.session, &joined.added), [(E4, QUARTER, QUARTER, 90), (E4, QUARTER, QUARTER, 90)]);
}

#[test]
fn notes_on_a_looped_clips_repeats_or_past_the_end_are_left_out_and_counted() {
    let mut project = sixteen_bars();
    let track = project.add_track("Keys");
    let riff = project.add_clip(Clip::midi(BAR, vec![]).named("Riff"));
    project.place(track, ClipPlacement::at(riff, 0).looping_over(4 * BAR));
    let mut s = Session::new(project);

    let joined = s.record_pass(track, &[played(C4, QUARTER), played(E4, BAR + QUARTER), played(G4, 3 * BAR), played(C4, PROJECT_END), played(E4, PROJECT_END + BAR)], None).unwrap();

    assert_eq!(added_notes(&s, &joined.added), [(C4, QUARTER, QUARTER, 90)]);
    assert_eq!(joined.left_out, LeftOut { past_the_end: 2, on_repeats: 2, ..LeftOut::default() });
    assert_eq!(joined.left_out.in_words(), "4 notes were left out: 2 past the project's end and 2 on a looped clip's repeats.");
    assert_eq!(placed(s.project(), track), [(riff, 0, BAR)], "no clip is made over the repeats");
}

#[test]
fn on_a_drum_track_only_notes_on_a_pad_are_kept() {
    let mut project = sixteen_bars();
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let beat = project.add_clip(Clip::midi(PROJECT_END, vec![]));
    project.place_clip(drums, beat, 0);
    let mut s = Session::new(project);
    let (kick, snare) = (Pad::Kick.pitch(), Pad::Snare.pitch());

    let joined = s.record_pass(drums, &[played(kick, 0), played(G4, QUARTER), played(snare, QUARTER), played(C5, 2 * QUARTER)], None).unwrap();

    assert_eq!(added_notes(&s, &joined.added), [(kick, 0, QUARTER, 90), (snare, QUARTER, QUARTER, 90)]);
    assert_eq!(joined.left_out, LeftOut { not_on_a_pad: 2, ..LeftOut::default() });
    assert_eq!(joined.left_out.in_words(), "2 notes were left out: 2 not on a drum pad.");
}

#[test]
fn on_a_drum_track_a_note_played_on_the_key_of_any_pad_is_kept_the_hand_percussion_too() {
    let mut project = sixteen_bars();
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let beat = project.add_clip(Clip::midi(PROJECT_END, vec![]));
    project.place_clip(drums, beat, 0);
    let mut s = Session::new(project);
    let a_key_for_each_pad: Vec<Note> = PADS.iter().zip(0..).map(|(pad, step)| played(pad.pitch(), step * QUARTER)).collect();

    let joined = s.record_pass(drums, &a_key_for_each_pad, None).unwrap();

    let kept: Vec<u8> = added_notes(&s, &joined.added).iter().map(|(pitch, ..)| *pitch).collect();
    assert_eq!(kept, PADS.map(|pad| pad.pitch()));
    assert_eq!(kept[13..], [54, 56, 60, 61, 63, 64, 65, 66, 70, 75]);
    assert_eq!(joined.left_out, LeftOut::default());
}

#[test]
fn a_pass_on_an_audio_track_is_refused_and_changes_nothing() {
    let mut project = sixteen_bars();
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let mut s = Session::new(project);
    let before = s.project().to_file_text();

    let refusal = s.record_pass(vocals, &[played(C4, 0)], None).expect_err("an audio track holds no notes");

    assert!(matches!(refusal, CommandError::AudioTrack(_)));
    assert_eq!(s.project().to_file_text(), before);
    assert!(s.done_step_ids().is_empty(), "no undo step");
}

#[test]
fn a_pass_on_a_track_that_is_not_there_is_refused() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();

    assert_eq!(keys.session.record_pass(TrackId(999), &[played(C4, 0)], None).unwrap_err(), CommandError::UnknownTrack(TrackId(999)));
}

#[test]
fn a_pass_closes_an_open_proposal_as_a_hand_edit_does() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();
    let open = open_proposal_on(&mut keys.session, "Keys", 14);

    keys.session.record_pass(keys.track, &[played(E4, QUARTER)], None).unwrap();

    assert!(keys.session.proposal().is_none());
    let newest = &keys.session.set_aside()[0];
    assert_eq!((newest.proposal.id, newest.why), (open.id, WhySetAside::HandEdit));
}

#[test]
fn a_pass_with_nothing_kept_takes_no_step_and_leaves_an_open_proposal_open() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();
    let open = open_proposal_on(&mut keys.session, "Keys", 14);
    let steps_before = keys.session.done_step_ids();

    let joined = keys.session.record_pass(keys.track, &[played(C4, PROJECT_END)], None).unwrap();

    assert!(joined.added.is_empty());
    assert_eq!(joined.left_out.total(), 1);
    assert_eq!(keys.session.done_step_ids(), steps_before);
    assert_eq!(keys.session.proposal().map(|p| p.id), Some(open.id));
}

#[test]
fn a_note_is_at_least_one_tick_long_and_at_most_velocity_127() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();

    let joined = keys.session.record_pass(keys.track, &[Note::new(E4, QUARTER, 0, 200)], None).unwrap();

    assert_eq!(added_notes(&keys.session, &joined.added), [(E4, QUARTER, 1, 127)]);
}

#[test]
fn a_note_in_part_of_a_bar_no_clip_covers_is_left_out_and_counted() {
    let mut project = sixteen_bars();
    let track = project.add_track("Keys");
    let bar_and_a_half = project.add_clip(Clip::midi(BAR + 2 * QUARTER, vec![]));
    project.place_clip(track, bar_and_a_half, 0);
    let mut s = Session::new(project);

    let joined = s.record_pass(track, &[played(C4, BAR + QUARTER), played(E4, BAR + LAST_QUARTER)], None).unwrap();

    assert_eq!(added_notes(&s, &joined.added), [(C4, BAR + QUARTER, QUARTER, 90)]);
    assert_eq!(joined.left_out, LeftOut { outside_any_clip: 1, ..LeftOut::default() });
    assert_eq!(placed(s.project(), track), [(bar_and_a_half, 0, BAR + 2 * QUARTER)]);
}

#[test]
fn a_pass_says_where_each_played_note_landed_and_which_were_left_out() {
    let mut keys = keys_with_a_verse_and_a_hook_on_bar_11();
    let into_a_new_clip_past_the_end_and_the_verse = [played(G4, BAR_6), played(C4, PROJECT_END), played(E4, QUARTER)];

    let joined = keys.session.record_pass(keys.track, &into_a_new_clip_past_the_end_and_the_verse, None).unwrap();

    assert_eq!(joined.placed.len(), 3);
    assert_eq!(joined.placed[1], None, "past the end, so left out");
    let landed: Vec<(u8, u64, u64, u8)> = added_notes(&keys.session, &[joined.placed[0].unwrap(), joined.placed[2].unwrap()]);
    assert_eq!(landed, [(G4, BAR_6, QUARTER, 90), (E4, QUARTER, QUARTER, 90)]);
}
