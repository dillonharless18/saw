use crate::common;

use common::audio_takes::{Takes, a_synth_and_two_takes, claude, moved, open_proposal_id, proposal_open, source, source_of};
use common::{BAR, BAR_9, FOUR_BARS, clips_on_track, placed, refused_changing_nothing};
use saw_core::{ClipChange, ClipId, Command, HandStep};

const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_7: u64 = 6 * BAR;

#[test]
fn an_audio_clip_moved_by_hand_starts_at_its_new_bar_as_one_step_and_undo_and_redo_take_it_back_and_forth() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    takes.session.edit(moved(takes.chorus, BAR_5)).unwrap();
    let after = takes.session.project().clone();

    assert_eq!(placed(&after, takes.vocals), vec![(takes.verse, 0, FOUR_BARS), (takes.chorus, BAR_5, FOUR_BARS)]);
    assert_eq!(source_of(&after, takes.chorus), source("audio/chorus.wav"));
    assert_eq!(takes.session.done_step_ids().len(), 1);
    takes.session.undo().unwrap();
    assert_eq!(takes.session.project(), &before);
    takes.session.redo().unwrap();
    assert_eq!(takes.session.project(), &after);
}

#[test]
fn an_audio_clip_deleted_by_hand_is_gone_and_undo_brings_it_back_exactly() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    takes.session.edit(vec![Command::DeleteClip { clip: takes.chorus }]).unwrap();

    assert_eq!(placed(takes.session.project(), takes.vocals), vec![(takes.verse, 0, FOUR_BARS)]);
    assert!(takes.session.project().clip(takes.chorus).is_none());
    takes.session.undo().unwrap();
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn claudes_move_of_an_audio_clip_by_track_and_bar_says_audio_clip() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 10, to_bar: 5, to_track: None });

    assert_eq!(lines, Ok(vec!["Moved the audio clip \"Chorus take\" on \"Vocals\" from bars 9 to 12 to bars 5 to 8".to_string()]));
    assert_eq!(placed(takes.session.project(), takes.vocals)[1], (takes.chorus, BAR_5, FOUR_BARS));
}

#[test]
fn claudes_delete_of_an_audio_clip_says_audio_clip_and_that_its_file_stays() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Delete { track: "Vocals", bar: 12 });

    assert_eq!(lines, Ok(vec!["Deleted the audio clip \"Chorus take\" (bars 9 to 12) on \"Vocals\"; its file stays in the project folder".to_string()]));
    assert_eq!(placed(takes.session.project(), takes.vocals), vec![(takes.verse, 0, FOUR_BARS)]);
}

#[test]
fn a_clip_moved_over_an_audio_clips_end_shortens_it_so_less_of_its_file_plays_and_undo_restores_it() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    let lines = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 9, to_bar: 3, to_track: None });

    assert_eq!(
        lines,
        Ok(vec![
            "Moved the audio clip \"Chorus take\" on \"Vocals\" from bars 9 to 12 to bars 3 to 6".to_string(),
            "It cut the audio clip \"Verse take\" (bars 1 to 4) to bars 1 to 2; its audio in 3 to 4 is hidden, not deleted".to_string(),
        ])
    );
    let p = takes.session.project();
    assert_eq!(placed(p, takes.vocals), vec![(takes.verse, 0, 2 * BAR), (takes.chorus, BAR_3, FOUR_BARS)]);
    assert_eq!(source_of(p, takes.verse), source("audio/verse.wav"));
    takes.session.undo().unwrap();
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn a_clip_moved_over_all_of_an_audio_clip_takes_it_out() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Move { track: "Vocals", bar: 9, to_bar: 1, to_track: None });

    assert_eq!(
        lines,
        Ok(vec![
            "Moved the audio clip \"Chorus take\" on \"Vocals\" from bars 9 to 12 to bars 1 to 4".to_string(),
            "It took out the audio clip \"Verse take\" (bars 1 to 4); its file stays in the project folder".to_string(),
        ])
    );
    assert_eq!(placed(takes.session.project(), takes.vocals), vec![(takes.chorus, 0, FOUR_BARS)]);
}

#[test]
fn an_open_proposal_stays_open_through_an_audio_clips_move_and_delete_by_hand_and_their_undo() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));
    let delete = vec![Command::DeleteClip { clip: takes.verse }];

    assert!(!takes.session.would_set_aside(&HandStep::Edit(moved(takes.chorus, BAR_5))));
    assert!(!takes.session.would_set_aside(&HandStep::Edit(delete.clone())));
    takes.session.edit(moved(takes.chorus, BAR_5)).unwrap();
    takes.session.edit(delete).unwrap();
    assert_eq!(proposal_open(&takes), open);
    assert!(!takes.session.would_set_aside(&HandStep::Undo));
    takes.session.undo().unwrap();
    takes.session.undo().unwrap();
    assert!(!takes.session.would_set_aside(&HandStep::Redo));
    takes.session.redo().unwrap();
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn claudes_move_and_delete_of_an_audio_clip_leave_an_open_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));

    let moved = takes.session.change_clip(ClipChange::Move { track: "Vocals", bar: 9, to_bar: 5, to_track: None }).unwrap();
    let deleted = takes.session.change_clip(ClipChange::Delete { track: "Vocals", bar: 1 }).unwrap();

    assert_eq!((moved.proposal_set_aside, deleted.proposal_set_aside), (None, None));
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn moving_a_clip_of_notes_still_asks_with_a_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    open_proposal_id(&mut takes);
    assert!(takes.session.would_set_aside(&HandStep::Edit(moved(takes.riff, BAR_5))));
}

#[test]
fn undoing_or_redoing_a_clip_of_notes_move_or_delete_still_asks_with_a_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(moved(takes.riff, BAR_5)).unwrap();
    takes.session.edit(vec![Command::DeleteClip { clip: takes.riff }]).unwrap();
    takes.session.undo().unwrap();
    open_proposal_id(&mut takes);

    assert!(takes.session.would_set_aside(&HandStep::Undo));
    assert!(takes.session.would_set_aside(&HandStep::Redo));
}

fn refused_earlier_start_of_the_chorus() -> String {
    "the audio clip \"Chorus take\" (bars 9 to 12) on \"Vocals\" cannot start before its audio does".to_string()
}

fn chorus_from(chorus: ClipId, start_tick: u64) -> Command {
    Command::ResizeClip { clip: chorus, start_tick, end_tick: BAR_9 + FOUR_BARS }
}

#[test]
fn an_audio_clip_started_before_its_audio_by_hand_or_by_claude_is_refused_and_nothing_changes() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    let by_hand = refused_changing_nothing(&mut takes.session, vec![chorus_from(takes.chorus, BAR_7)]);
    let by_claude = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 9, start_bar: Some(7), end_bar: None });

    assert_eq!(by_hand, refused_earlier_start_of_the_chorus());
    assert_eq!(by_claude, Err(format!("nothing was changed: {}", refused_earlier_start_of_the_chorus())));
    assert_eq!(takes.session.project(), &before);
}

const A_BAR_OF_THE_FILE_AT_120_BPM: u64 = 2 * 44_100;

fn chorus_trimmed(takes: &Takes) -> (u64, u64) {
    let on = &clips_on_track(takes.session.project(), takes.vocals)[1];
    assert_eq!(on.placement.offset_ticks, 0, "an audio clip's trim is held in frames of its file");
    (on.placement.start_tick, on.clip.audio_source().expect("an audio clip").trimmed_frames)
}

#[test]
fn an_audio_clip_started_later_and_then_back_where_its_audio_starts_plays_its_audio_where_it_was() {
    let mut takes = a_synth_and_two_takes();

    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + BAR)]).unwrap();
    let started_later = chorus_trimmed(&takes);
    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9)]).unwrap();
    let back = chorus_trimmed(&takes);

    assert_eq!(started_later, (BAR_9 + BAR, A_BAR_OF_THE_FILE_AT_120_BPM));
    assert_eq!(back, (BAR_9, 0));
    assert_eq!(source_of(takes.session.project(), takes.chorus), source("audio/chorus.wav"));
}

#[test]
fn an_audio_clip_started_later_may_start_earlier_again_as_far_as_its_audio_but_no_further() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + 2 * BAR)]).unwrap();

    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + BAR)]).unwrap();
    let a_bar_back = chorus_trimmed(&takes);
    let past_its_audio = refused_changing_nothing(&mut takes.session, vec![chorus_from(takes.chorus, BAR_7)]);

    assert_eq!(a_bar_back, (BAR_9 + BAR, A_BAR_OF_THE_FILE_AT_120_BPM));
    assert_eq!(past_its_audio, "the audio clip \"Chorus take\" (bars 10 to 12) on \"Vocals\" cannot start before its audio does");
}

#[test]
fn an_audio_clip_started_two_bars_later_at_120_bpm_gives_back_all_its_trim_by_starting_one_bar_earlier_at_60() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + 2 * BAR)]).unwrap();
    takes.session.edit(vec![Command::SetTempo { bpm: 60.0 }]).unwrap();

    let two_bars_back = refused_changing_nothing(&mut takes.session, vec![chorus_from(takes.chorus, BAR_9)]);
    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + BAR)]).unwrap();

    assert_eq!(two_bars_back, "the audio clip \"Chorus take\" (bars 11 to 12) on \"Vocals\" cannot start before its audio does");
    assert_eq!(chorus_trimmed(&takes), (BAR_9 + BAR, 0));
}

#[test]
fn an_audio_clip_started_later_into_the_silence_past_its_audio_keeps_all_of_that_trim_when_started_a_bar_back() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::SetTempo { bpm: 30.0 }]).unwrap();
    let two_bars_of_the_take_at_30_bpm = 16 * 44_100;

    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + 3 * BAR)]).unwrap();
    takes.session.edit(vec![chorus_from(takes.chorus, BAR_9 + 2 * BAR)]).unwrap();

    assert_eq!(chorus_trimmed(&takes), (BAR_9 + 2 * BAR, two_bars_of_the_take_at_30_bpm));
    assert_eq!(source_of(takes.session.project(), takes.chorus).frames_heard(), 0);
}
