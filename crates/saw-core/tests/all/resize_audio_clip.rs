use crate::common;

use common::audio_takes::{Takes, a_synth_and_two_takes, claude, open_proposal_id, proposal_open, source, source_of};
use common::{BAR, BAR_9, FOUR_BARS, clips_on_track, refused_changing_nothing};
use saw_core::{AudioSource, Clip, ClipChange, ClipId, Command, HandStep, Project};

const BAR_11: u64 = 10 * BAR;
const BAR_13: u64 = 12 * BAR;
const BAR_17: u64 = 16 * BAR;
const BAR_18: u64 = 17 * BAR;

fn chorus_over(chorus: ClipId, start_tick: u64, end_tick: u64) -> Vec<Command> {
    vec![Command::ResizeClip { clip: chorus, start_tick, end_tick }]
}

const TWO_BARS_OF_THE_FILE_AT_120_BPM: u64 = 4 * 44_100;
const TWO_BARS_OF_THE_FILE_AT_40_BPM: u64 = 12 * 44_100;

fn chorus_played(p: &Project, takes: &Takes) -> (u64, u64, u64) {
    let on = &clips_on_track(p, takes.vocals)[1];
    assert_eq!(on.placement.offset_ticks, 0, "an audio clip's trim is held in frames of its file");
    (on.placement.start_tick, on.clip.audio_source().expect("an audio clip").trimmed_frames, on.clip.length_ticks)
}

fn takes_in_a_longer_project() -> Takes {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::SetLength { bars: 24 }]).unwrap();
    takes
}

fn resized_with_exact_undo(takes: &mut Takes, start_tick: u64, end_tick: u64) -> (u64, u64, u64) {
    let before = takes.session.project().clone();
    takes.session.edit(chorus_over(takes.chorus, start_tick, end_tick)).unwrap();
    let after = takes.session.project().clone();
    let played = chorus_played(&after, takes);

    takes.session.undo().unwrap();
    assert_eq!(takes.session.project(), &before);
    takes.session.redo().unwrap();
    assert_eq!(takes.session.project(), &after);
    assert_eq!(AudioSource { trimmed_frames: 0, ..source_of(&after, takes.chorus) }, source("audio/chorus.wav"));
    played
}

#[test]
fn an_audio_clip_shortened_by_hand_plays_less_of_its_file_and_undo_gives_it_back_exactly() {
    let mut takes = a_synth_and_two_takes();

    let played = resized_with_exact_undo(&mut takes, BAR_9, BAR_11);

    assert_eq!(played, (BAR_9, 0, 2 * BAR));
}

#[test]
fn an_audio_clip_lengthened_by_hand_plays_more_of_its_file_and_undo_gives_it_back_exactly() {
    let mut takes = takes_in_a_longer_project();

    let played = resized_with_exact_undo(&mut takes, BAR_9, BAR_17);

    assert_eq!(played, (BAR_9, 0, 8 * BAR));
}

#[test]
fn an_audio_clip_trimmed_by_hand_starts_later_into_its_file_and_undo_gives_it_back_exactly() {
    let mut takes = a_synth_and_two_takes();

    let played = resized_with_exact_undo(&mut takes, BAR_11, BAR_13);

    assert_eq!(played, (BAR_11, TWO_BARS_OF_THE_FILE_AT_120_BPM, 2 * BAR));
}

fn refused_past_its_audio(plays: &str, last_bar: u32) -> String {
    format!("the audio clip \"Chorus take\" ({plays}) on \"Vocals\" cannot end after bar {last_bar}, where its audio file ends")
}

#[test]
fn an_audio_clip_lengthens_as_far_as_the_bar_its_file_ends_in_and_no_further_by_hand_or_by_claude() {
    let mut takes = takes_in_a_longer_project();
    let before = takes.session.project().clone();

    let by_hand = refused_changing_nothing(&mut takes.session, chorus_over(takes.chorus, BAR_9, BAR_18));
    let by_claude = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 9, start_bar: None, end_bar: Some(17) });

    assert_eq!(by_hand, refused_past_its_audio("bars 9 to 12", 16));
    assert_eq!(by_claude, Err(format!("nothing was changed: {}", refused_past_its_audio("bars 9 to 12", 16))));
    assert_eq!(takes.session.project(), &before);
}

#[test]
fn the_first_part_of_a_split_audio_clip_lengthens_back_over_what_the_split_hid() {
    let mut takes = takes_in_a_longer_project();
    takes.session.edit(vec![Command::SplitClip { clip: takes.chorus, bar: 11 }]).unwrap();
    takes.session.edit(vec![Command::DeleteClip { clip: clips_on_track(takes.session.project(), takes.vocals)[2].placement.clip }]).unwrap();

    takes.session.edit(chorus_over(takes.chorus, BAR_9, BAR_17)).unwrap();

    assert_eq!(chorus_played(takes.session.project(), &takes), (BAR_9, 0, 8 * BAR));
}

#[test]
fn a_part_split_from_later_in_the_file_reaches_the_files_end_sooner() {
    let mut takes = takes_in_a_longer_project();
    takes.session.edit(vec![Command::SplitClip { clip: takes.chorus, bar: 11 }]).unwrap();
    let second_part = clips_on_track(takes.session.project(), takes.vocals)[2].placement.clip;

    let refused = refused_changing_nothing(&mut takes.session, vec![Command::ResizeClip { clip: second_part, start_tick: BAR_11, end_tick: BAR_17 + BAR }]);
    takes.session.edit(vec![Command::ResizeClip { clip: second_part, start_tick: BAR_11, end_tick: BAR_17 }]).unwrap();

    assert_eq!(refused, refused_past_its_audio("bars 11 to 12", 16));
    let reaching = &clips_on_track(takes.session.project(), takes.vocals)[2];
    assert_eq!((reaching.placement.start_tick, reaching.placement.offset_ticks), (BAR_11, 0));
    assert_eq!(source_of(takes.session.project(), second_part).trimmed_frames, TWO_BARS_OF_THE_FILE_AT_120_BPM);
    assert_eq!(takes.session.project().clip(second_part).map(|clip| clip.length_ticks), Some(6 * BAR));
}

#[test]
fn at_a_slower_tempo_its_file_ends_in_an_earlier_bar_and_a_clip_past_it_may_still_be_shortened() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::SetTempo { bpm: 40.0 }]).unwrap();

    let lengthened = refused_changing_nothing(&mut takes.session, chorus_over(takes.chorus, BAR_9, BAR_13 + BAR));
    takes.session.edit(chorus_over(takes.chorus, BAR_9, BAR_11 + BAR)).unwrap();

    assert_eq!(lengthened, refused_past_its_audio("bars 9 to 12", 11));
    assert_eq!(chorus_played(takes.session.project(), &takes), (BAR_9, 0, 3 * BAR));
}

#[test]
fn a_clip_past_the_end_of_its_file_may_have_its_start_trimmed_with_its_end_where_it_is() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::SetTempo { bpm: 40.0 }]).unwrap();

    takes.session.edit(chorus_over(takes.chorus, BAR_11, BAR_13)).unwrap();

    assert_eq!(chorus_played(takes.session.project(), &takes), (BAR_11, TWO_BARS_OF_THE_FILE_AT_40_BPM, 2 * BAR));
}

#[test]
fn claudes_cards_for_an_audio_clip_say_what_of_its_audio_is_hidden_or_heard_again() {
    let mut takes = takes_in_a_longer_project();

    let shortened = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 9, start_bar: None, end_bar: Some(10) });
    let lengthened = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 9, start_bar: None, end_bar: Some(14) });
    let trimmed = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 9, start_bar: Some(10), end_bar: None });
    let extended = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 10, start_bar: Some(9), end_bar: None });

    assert_eq!(shortened, Ok(vec!["Shortened the audio clip \"Chorus take\" on \"Vocals\" to bars 9 to 10; its audio in bars 11 to 12 is hidden, not deleted".to_string()]));
    assert_eq!(lengthened, Ok(vec!["Lengthened the audio clip \"Chorus take\" on \"Vocals\" to bars 9 to 14; its audio in bars 11 to 14 is heard".to_string()]));
    assert_eq!(trimmed, Ok(vec!["Trimmed the audio clip \"Chorus take\" on \"Vocals\" to start at bar 10; its audio in bar 9 is hidden, not deleted".to_string()]));
    assert_eq!(extended, Ok(vec!["Extended the audio clip \"Chorus take\" on \"Vocals\" to start at bar 9; its audio in bar 9 is heard".to_string()]));
}

#[test]
fn an_open_proposal_stays_open_through_an_audio_resize_by_hand_and_its_undo_and_redo() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));
    let trimmed = chorus_over(takes.chorus, BAR_11, BAR_13);

    assert!(!takes.session.would_set_aside(&HandStep::Edit(trimmed.clone())));
    takes.session.edit(trimmed).unwrap();
    assert_eq!(proposal_open(&takes), open);
    assert!(!takes.session.would_set_aside(&HandStep::Undo));
    takes.session.undo().unwrap();
    assert!(!takes.session.would_set_aside(&HandStep::Redo));
    takes.session.redo().unwrap();
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn claudes_resize_of_an_audio_clip_leaves_an_open_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));

    let resized = takes.session.change_clip(ClipChange::Resize { track: "Vocals", bar: 9, start_bar: None, end_bar: Some(10) }).unwrap();

    assert_eq!(resized.proposal_set_aside, None);
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn resizing_a_clip_of_notes_still_asks_with_a_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    open_proposal_id(&mut takes);

    assert!(takes.session.would_set_aside(&HandStep::Edit(vec![Command::ResizeClip { clip: takes.riff, start_tick: 0, end_tick: 2 * BAR }])));
}

#[test]
fn the_fixtures_file_lasts_eight_bars_at_120_bpm() {
    let takes = a_synth_and_two_takes();
    assert_eq!(takes.session.project().tick_at_frame(source("audio/chorus.wav").frames, 44_100), 2 * FOUR_BARS);
}

#[test]
fn resizing_a_take_that_claims_more_frames_than_there_can_be_returns_and_leaves_the_session_usable() {
    let mut takes = a_synth_and_two_takes();
    let claimed = AudioSource { file: "audio/long.wav".to_string(), start_frame: 0, frames: u64::MAX, rate: 1, trimmed_frames: 0 };
    let long = Clip::audio(FOUR_BARS, claimed).named("Long take");
    let mut project = takes.session.project().clone();
    let clip = project.add_clip(long);
    project.place_clip(takes.vocals, clip, 4 * BAR);
    takes.session = saw_core::Session::new(project);

    let shortened = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 5, start_bar: None, end_bar: Some(6) });
    let lengthened = claude(&mut takes, ClipChange::Resize { track: "Vocals", bar: 5, start_bar: None, end_bar: Some(7) });

    assert!(shortened.is_ok(), "{shortened:?}");
    assert!(lengthened.is_ok(), "{lengthened:?}");
    assert!(takes.session.edit(vec![Command::SetTempo { bpm: 90.0 }]).is_ok());
}
