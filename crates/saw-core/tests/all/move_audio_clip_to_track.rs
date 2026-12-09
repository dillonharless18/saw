use crate::common;

use common::audio_takes::{Takes, claude, open_proposal_id, proposal_open, source, source_of, takes_and};
use common::{BAR, BAR_9, FOUR_BARS, assert_as_before_but_the_id_counter, placed, refused_changing_nothing};
use saw_core::{ClipChange, ClipId, Command, HandStep, TrackId, TrackKind};

const BAR_5: u64 = 4 * BAR;

struct TwoAudioTracks {
    takes: Takes,
    backing: TrackId,
}

fn two_audio_tracks() -> TwoAudioTracks {
    let mut backing = None;
    let takes = takes_and(|project, _| backing = Some(project.add_track_of_kind("Backing", TrackKind::Audio)));
    TwoAudioTracks { takes, backing: backing.expect("the second audio track is added") }
}

fn synth(with: &TwoAudioTracks) -> TrackId {
    with.takes.session.project().tracks()[0].id
}

fn moved_to(clip: ClipId, start_tick: u64, track: TrackId) -> Vec<Command> {
    vec![Command::MoveClip { clip, start_tick, to_track: Some(track) }]
}

fn copied_to(clip: ClipId, start_tick: u64, track: TrackId) -> Vec<Command> {
    vec![Command::DuplicateClip { clip, start_tick, to_track: Some(track) }]
}

const AUDIO_ON_THE_SYNTH: &str = "the clip \"Chorus take\" is audio, and \"Synth\" is an instrument track, which holds notes alone; put it on an audio track";
const NOTES_ON_THE_BACKING: &str = "the clip \"Riff\" holds notes, and \"Backing\" is an audio track, which holds audio alone; put it on a track that plays notes";

#[test]
fn an_audio_clip_moved_to_another_audio_track_leaves_its_own_and_undo_puts_it_back_exactly() {
    let mut with = two_audio_tracks();
    let t = &with.takes;
    let (vocals, verse, chorus, backing) = (t.vocals, t.verse, t.chorus, with.backing);
    let before = with.takes.session.project().clone();

    with.takes.session.edit(moved_to(chorus, BAR_5, backing)).unwrap();
    let after = with.takes.session.project().clone();

    assert_eq!(placed(&after, vocals), vec![(verse, 0, FOUR_BARS)]);
    assert_eq!(placed(&after, backing), vec![(chorus, BAR_5, FOUR_BARS)]);
    assert_eq!(source_of(&after, chorus), source("audio/chorus.wav"));
    with.takes.session.undo().unwrap();
    assert_eq!(with.takes.session.project(), &before);
    with.takes.session.redo().unwrap();
    assert_eq!(with.takes.session.project(), &after);
}

#[test]
fn an_audio_clip_copied_to_another_audio_track_plays_the_same_file_there_and_undo_removes_the_copy_exactly() {
    let mut with = two_audio_tracks();
    let (vocals, chorus, backing) = (with.takes.vocals, with.takes.chorus, with.backing);
    let before = with.takes.session.project().clone();

    with.takes.session.edit(copied_to(chorus, BAR_9, backing)).unwrap();
    let p = with.takes.session.project();
    let copy = placed(p, backing)[0].0;

    assert_ne!(copy, chorus);
    assert_eq!(placed(p, backing), vec![(copy, BAR_9, FOUR_BARS)]);
    assert_eq!(placed(p, vocals), placed(&before, vocals));
    assert_eq!(source_of(p, copy), source("audio/chorus.wav"));
    with.takes.session.undo().unwrap();
    assert_as_before_but_the_id_counter(with.takes.session.project(), &before);
}

#[test]
fn an_audio_clip_moved_or_copied_onto_an_instrument_track_is_refused_as_audio_and_nothing_changes() {
    let mut with = two_audio_tracks();
    let (chorus, synth) = (with.takes.chorus, synth(&with));

    assert_eq!(refused_changing_nothing(&mut with.takes.session, moved_to(chorus, BAR_9, synth)), AUDIO_ON_THE_SYNTH);
    assert_eq!(refused_changing_nothing(&mut with.takes.session, copied_to(chorus, BAR_9, synth)), AUDIO_ON_THE_SYNTH);
}

#[test]
fn a_clip_of_notes_moved_or_copied_onto_an_audio_track_is_refused_as_holding_notes_and_nothing_changes() {
    let mut with = two_audio_tracks();
    let (riff, backing) = (with.takes.riff, with.backing);

    assert_eq!(refused_changing_nothing(&mut with.takes.session, moved_to(riff, 0, backing)), NOTES_ON_THE_BACKING);
    assert_eq!(refused_changing_nothing(&mut with.takes.session, copied_to(riff, 0, backing)), NOTES_ON_THE_BACKING);
}

#[test]
fn claudes_move_of_an_audio_clip_to_another_audio_track_says_audio_clip_and_names_both_tracks() {
    let mut with = two_audio_tracks();

    let lines = claude(&mut with.takes, ClipChange::Move { track: "Vocals", bar: 10, to_bar: 9, to_track: Some("Backing") });

    assert_eq!(lines, Ok(vec!["Moved the audio clip \"Chorus take\" from \"Vocals\" to \"Backing\", bars 9 to 12".to_string()]));
    assert_eq!(placed(with.takes.session.project(), with.backing), vec![(with.takes.chorus, BAR_9, FOUR_BARS)]);
}

#[test]
fn claudes_copy_of_an_audio_clip_to_another_audio_track_says_audio_clip() {
    let mut with = two_audio_tracks();

    let lines = claude(&mut with.takes, ClipChange::Duplicate { track: "Vocals", bar: 10, to_bar: None, to_track: Some("Backing") });

    assert_eq!(lines, Ok(vec!["Copied the audio clip \"Chorus take\" to \"Backing\", bars 9 to 12".to_string()]));
    assert_eq!(placed(with.takes.session.project(), with.backing).len(), 1);
}

#[test]
fn claudes_move_or_copy_across_kinds_is_refused_with_the_reason_both_ways() {
    let mut with = two_audio_tracks();
    let refused = |reason: &str| Err(format!("nothing was changed: {reason}"));

    let audio_moved = claude(&mut with.takes, ClipChange::Move { track: "Vocals", bar: 9, to_bar: 9, to_track: Some("Synth") });
    let audio_copied = claude(&mut with.takes, ClipChange::Duplicate { track: "Vocals", bar: 9, to_bar: None, to_track: Some("Synth") });
    let notes_moved = claude(&mut with.takes, ClipChange::Move { track: "Synth", bar: 1, to_bar: 1, to_track: Some("Backing") });
    let notes_copied = claude(&mut with.takes, ClipChange::Duplicate { track: "Synth", bar: 1, to_bar: None, to_track: Some("Backing") });

    assert_eq!(audio_moved, refused(AUDIO_ON_THE_SYNTH));
    assert_eq!(audio_copied, refused(AUDIO_ON_THE_SYNTH));
    assert_eq!(notes_moved, refused(NOTES_ON_THE_BACKING));
    assert_eq!(notes_copied, refused(NOTES_ON_THE_BACKING));
    assert_eq!(with.takes.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn an_open_proposal_stays_open_through_an_audio_clips_move_and_copy_to_another_track_by_hand_and_their_undo() {
    let mut with = two_audio_tracks();
    let (chorus, verse, backing) = (with.takes.chorus, with.takes.verse, with.backing);
    let open = Some(open_proposal_id(&mut with.takes));
    let (move_it, copy_it) = (moved_to(chorus, BAR_5, backing), copied_to(verse, 0, backing));
    let session = &mut with.takes.session;

    assert!(!session.would_set_aside(&HandStep::Edit(move_it.clone())));
    assert!(!session.would_set_aside(&HandStep::Edit(copy_it.clone())));
    session.edit(move_it).unwrap();
    session.edit(copy_it).unwrap();
    assert!(!session.would_set_aside(&HandStep::Undo));
    session.undo().unwrap();
    session.undo().unwrap();
    assert!(!session.would_set_aside(&HandStep::Redo));
    session.redo().unwrap();
    assert_eq!(proposal_open(&with.takes), open);
}

#[test]
fn claudes_move_and_copy_of_an_audio_clip_to_another_track_leave_an_open_proposal_open() {
    let mut with = two_audio_tracks();
    let open = Some(open_proposal_id(&mut with.takes));

    let moved = with.takes.session.change_clip(ClipChange::Move { track: "Vocals", bar: 9, to_bar: 5, to_track: Some("Backing") }).unwrap();
    let copied = with.takes.session.change_clip(ClipChange::Duplicate { track: "Vocals", bar: 1, to_bar: None, to_track: Some("Backing") }).unwrap();

    assert_eq!((moved.proposal_set_aside, copied.proposal_set_aside), (None, None));
    assert_eq!(proposal_open(&with.takes), open);
}
