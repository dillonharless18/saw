use crate::common;

use common::audio_takes::{Takes, a_synth_and_two_takes, parts_on_vocals, source_of};
use common::{BAR, BAR_9, refused_changing_nothing, saved_json};
use saw_core::{ClipId, Command, Fades, Project};
use serde_json::Value;

const SECOND: u64 = 44_100;
const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_6: u64 = 5 * BAR;
const BAR_8: u64 = 7 * BAR;
const BAR_10: u64 = 9 * BAR;
const BAR_13: u64 = 12 * BAR;

fn seconds(seconds: f64) -> u64 {
    (seconds * SECOND as f64) as u64
}

fn crossfaded(clip: ClipId, length_seconds: f64) -> Vec<Command> {
    vec![Command::CrossfadeClips { clip, frames: seconds(length_seconds) }]
}

fn crossfade_of(p: &Project, clip: ClipId) -> u64 {
    source_of(p, clip).crossfade_frames
}

fn fades_of(p: &Project, clip: ClipId) -> Fades {
    source_of(p, clip).fades
}

fn the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends() -> Takes {
    let mut takes = a_synth_and_two_takes();
    let chorus = takes.chorus;
    takes.session.edit(vec![Command::ResizeClip { clip: chorus, start_tick: BAR_10, end_tick: BAR_13 }]).unwrap();
    takes.session.edit(vec![Command::MoveClip { clip: chorus, start_tick: BAR_5, to_track: None }]).unwrap();
    takes
}

fn crossfaded_a_second() -> Takes {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    takes.session.edit(crossfaded(takes.verse, 1.0)).unwrap();
    takes
}

fn the_verse_split_at_bar_3() -> (Takes, ClipId) {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::SplitClip { clip: takes.verse, bar: 3 }]).unwrap();
    let second_part = takes.session.project().tracks()[1].placements.iter().find(|placed| placed.start_tick == BAR_3).expect("the second part").clip;
    (takes, second_part)
}

fn edit_undone_and_redone(takes: &mut Takes, commands: impl FnOnce(&Takes) -> Vec<Command>) -> Project {
    let commands = commands(takes);
    let vocals = |takes: &Takes| parts_on_vocals(takes.session.project(), takes);
    let before = vocals(takes);
    takes.session.edit(commands).unwrap();
    let after = takes.session.project().clone();
    let parts_after = vocals(takes);
    takes.session.undo().unwrap();
    assert_eq!(vocals(takes), before, "one undo puts it all back");
    takes.session.redo().unwrap();
    assert_eq!(vocals(takes), parts_after);
    after
}

#[test]
fn two_audio_clips_that_touch_crossfade_and_one_undo_takes_it_away() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();

    let after = edit_undone_and_redone(&mut takes, |takes| crossfaded(takes.verse, 1.0));

    assert_eq!(crossfade_of(&after, takes.verse), SECOND);
    assert_eq!(crossfade_of(&after, takes.chorus), 0);
}

#[test]
fn a_crossfade_replaces_the_fade_out_and_fade_in_at_its_join_and_leaves_the_other_fades() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    let faded = |clip, in_seconds, out_seconds| Command::FadeClip { clip, fades: Fades { in_frames: seconds(in_seconds), out_frames: seconds(out_seconds) } };
    takes.session.edit(vec![faded(takes.verse, 0.5, 1.0), faded(takes.chorus, 1.0, 2.0)]).unwrap();

    let after = edit_undone_and_redone(&mut takes, |takes| crossfaded(takes.verse, 1.0));

    assert_eq!(fades_of(&after, takes.verse), Fades { in_frames: seconds(0.5), out_frames: 0 });
    assert_eq!(fades_of(&after, takes.chorus), Fades { in_frames: 0, out_frames: seconds(2.0) });
}

#[test]
fn a_crossfade_is_taken_off_by_setting_it_to_nothing() {
    let mut takes = crossfaded_a_second();

    takes.session.edit(crossfaded(takes.verse, 0.0)).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), 0);
}

#[test]
fn a_crossfade_is_no_longer_than_the_hidden_audio_on_both_sides_allows_and_says_how_long_it_can_be() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();

    let refusal = refused_changing_nothing(&mut takes.session, crossfaded(takes.verse, 4.5));
    takes.session.edit(crossfaded(takes.verse, 4.0)).unwrap();

    assert_eq!(refusal, "a crossfade between \"Verse take\" and \"Chorus take\" on \"Vocals\" can last at most 4 seconds: \"Chorus take\" has only 2 seconds of hidden audio before its start");
}

#[test]
fn a_crossfade_leaves_room_for_the_fade_at_each_clips_other_edge() {
    let (mut takes, second_part) = the_verse_split_at_bar_3();
    takes.session.edit(vec![Command::FadeClip { clip: second_part, fades: Fades { in_frames: 0, out_frames: seconds(3.0) } }]).unwrap();

    let refusal = refused_changing_nothing(&mut takes.session, crossfaded(takes.verse, 3.0));
    takes.session.edit(crossfaded(takes.verse, 2.0)).unwrap();

    assert_eq!(refusal, "a crossfade between \"Verse take\" and \"Verse take\" on \"Vocals\" can last at most 2 seconds: \"Verse take\" has only 1 second left beside its other fade");
}

#[test]
fn with_no_hidden_audio_after_the_first_clip_it_says_why_and_offers_nothing() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::ResizeClip { clip: takes.verse, start_tick: 0, end_tick: BAR_9 }]).unwrap();

    let refusal = refused_changing_nothing(&mut takes.session, crossfaded(takes.verse, 1.0));

    assert_eq!(refusal, "\"Verse take\" has no more audio after its end to crossfade with");
}

#[test]
fn with_no_hidden_audio_before_the_second_clip_it_says_why() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::MoveClip { clip: takes.chorus, start_tick: BAR_5, to_track: None }]).unwrap();

    let refusal = refused_changing_nothing(&mut takes.session, crossfaded(takes.verse, 1.0));

    assert_eq!(refusal, "\"Chorus take\" has no audio before its start to crossfade with");
}

#[test]
fn clips_that_do_not_touch_are_refused_with_a_reason() {
    let mut takes = a_synth_and_two_takes();

    let refusal = refused_changing_nothing(&mut takes.session, crossfaded(takes.verse, 1.0));

    assert_eq!(refusal, "no audio clip starts where \"Verse take\" on \"Vocals\" ends, so there is nothing to crossfade it with");
}

#[test]
fn a_clip_of_notes_does_not_crossfade_and_says_so() {
    let mut takes = a_synth_and_two_takes();

    let refusal = refused_changing_nothing(&mut takes.session, crossfaded(takes.riff, 1.0));

    assert_eq!(refusal, "the clip \"Riff\" on \"Synth\" holds notes, and only audio clips crossfade");
}

#[test]
fn moving_the_second_clip_away_takes_the_crossfade_off_in_the_same_undo_step_and_leaves_both_edges_as_they_were() {
    let mut takes = crossfaded_a_second();

    let after = edit_undone_and_redone(&mut takes, |takes| vec![Command::MoveClip { clip: takes.chorus, start_tick: BAR_13, to_track: None }]);

    assert_eq!(crossfade_of(&after, takes.verse), 0);
    assert_eq!((fades_of(&after, takes.verse), fades_of(&after, takes.chorus)), (Fades::NONE, Fades::NONE));
}

#[test]
fn moving_the_first_clip_takes_the_crossfade_off() {
    let mut takes = crossfaded_a_second();

    let after = edit_undone_and_redone(&mut takes, |takes| vec![Command::MoveClip { clip: takes.verse, start_tick: BAR_13, to_track: None }]);

    assert_eq!(crossfade_of(&after, takes.verse), 0);
}

#[test]
fn trimming_the_first_clips_end_away_from_the_join_takes_the_crossfade_off() {
    let mut takes = crossfaded_a_second();

    let after = edit_undone_and_redone(&mut takes, |takes| vec![Command::ResizeClip { clip: takes.verse, start_tick: 0, end_tick: BAR_3 }]);

    assert_eq!(crossfade_of(&after, takes.verse), 0);
}

#[test]
fn trimming_the_second_clips_start_away_from_the_join_takes_the_crossfade_off() {
    let mut takes = crossfaded_a_second();

    let after = edit_undone_and_redone(&mut takes, |takes| vec![Command::ResizeClip { clip: takes.chorus, start_tick: BAR_6, end_tick: BAR_8 }]);

    assert_eq!(crossfade_of(&after, takes.verse), 0);
}

#[test]
fn trimming_the_far_ends_keeps_the_crossfade() {
    let mut takes = crossfaded_a_second();

    takes.session.edit(vec![Command::ResizeClip { clip: takes.chorus, start_tick: BAR_5, end_tick: BAR_6 }]).unwrap();
    takes.session.edit(vec![Command::ResizeClip { clip: takes.verse, start_tick: BAR, end_tick: BAR_5 }]).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), SECOND);
}

#[test]
fn deleting_either_clip_takes_the_crossfade_off_and_undo_brings_both_back() {
    let mut takes = crossfaded_a_second();

    let after = edit_undone_and_redone(&mut takes, |takes| vec![Command::DeleteClip { clip: takes.chorus }]);

    assert_eq!(crossfade_of(&after, takes.verse), 0);
}

#[test]
fn a_crossfade_fitted_after_a_trim_gives_way_to_what_is_left() {
    let mut takes = crossfaded_a_second();
    takes.session.edit(crossfaded(takes.verse, 4.0)).unwrap();

    takes.session.edit(vec![Command::ResizeClip { clip: takes.chorus, start_tick: BAR_5, end_tick: BAR_5 + BAR / 2 }]).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), seconds(2.0), "half of it is in the chorus, now a second long");
}

#[test]
fn splitting_the_first_clip_gives_its_crossfade_to_the_second_part_and_the_cut_has_none() {
    let mut takes = crossfaded_a_second();

    let after = edit_undone_and_redone(&mut takes, |takes| vec![Command::SplitClip { clip: takes.verse, bar: 3 }]);

    let parts = parts_on_vocals(&after, &takes);
    assert_eq!(parts.iter().map(|part| (part.start_tick, part.source.crossfade_frames)).collect::<Vec<_>>(), vec![(0, 0), (BAR_3, SECOND), (BAR_5, 0)]);
}

#[test]
fn splitting_the_second_clip_keeps_the_crossfade() {
    let mut takes = crossfaded_a_second();

    takes.session.edit(vec![Command::SplitClip { clip: takes.chorus, bar: 6 }]).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), SECOND);
}

#[test]
fn a_split_clips_two_parts_crossfade_over_what_each_hides() {
    let (mut takes, second_part) = the_verse_split_at_bar_3();

    takes.session.edit(crossfaded(takes.verse, 8.0)).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), seconds(8.0));
    assert_eq!(crossfade_of(takes.session.project(), second_part), 0);
}

#[test]
fn a_looped_clip_crossfades_at_the_end_of_its_last_repeat() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    takes.session.edit(vec![Command::MoveClip { clip: takes.chorus, start_tick: BAR_9, to_track: None }]).unwrap();
    takes.session.edit(vec![Command::LoopClip { clip: takes.verse, end_tick: BAR_9 }]).unwrap();

    takes.session.edit(crossfaded(takes.verse, 1.0)).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), SECOND);
}

#[test]
fn a_fade_where_a_clip_crossfades_is_refused() {
    let mut takes = crossfaded_a_second();
    let fade = |clip, fades| vec![Command::FadeClip { clip, fades }];

    let at_the_first_clips_end = refused_changing_nothing(&mut takes.session, fade(takes.verse, Fades { in_frames: 0, out_frames: SECOND }));
    let at_the_second_clips_start = refused_changing_nothing(&mut takes.session, fade(takes.chorus, Fades { in_frames: SECOND, out_frames: 0 }));
    takes.session.edit(fade(takes.verse, Fades { in_frames: SECOND, out_frames: 0 })).unwrap();

    assert_eq!(at_the_first_clips_end, "\"Verse take\" on \"Vocals\" crossfades with \"Chorus take\" at its end; take the crossfade off first");
    assert_eq!(at_the_second_clips_start, "\"Chorus take\" on \"Vocals\" crossfades with \"Verse take\" at its start; take the crossfade off first");
}

fn record_of(file: &mut Value, clip: ClipId) -> &mut Value {
    let clips = file["clips"].as_array_mut().expect("a project file lists its clips");
    clips.iter_mut().find(|c| c["id"] == clip.0).expect("the clip is saved")
}

#[test]
fn a_crossfade_is_saved_in_frames_of_the_first_clips_file_and_reopens_as_it_was() {
    let takes = crossfaded_a_second();
    let project = takes.session.project();
    let mut file = saved_json(project);

    let reopened = Project::from_file_text(&project.to_file_text()).unwrap();

    assert_eq!(file["version"], 18);
    assert_eq!(record_of(&mut file, takes.verse)["crossfade_frames"], SECOND);
    assert!(record_of(&mut file, takes.chorus).get("crossfade_frames").is_none());
    assert_eq!(&reopened, project);
}

#[test]
fn a_crossfade_on_a_clip_of_notes_is_damaged() {
    let takes = a_synth_and_two_takes();
    let mut file = saved_json(takes.session.project());
    record_of(&mut file, takes.riff)["crossfade_frames"] = 1.into();

    let refused = Project::from_file_text(&file.to_string()).map_err(|refused| refused.to_string()).unwrap_err();

    assert_eq!(refused, format!("it is damaged: clip {} holds notes and also says where its audio is", takes.riff.0));
}

#[test]
fn a_clip_with_its_own_crossfade_landed_where_another_was_crossfaded_does_not_take_that_crossfade_on() {
    let mut takes = crossfaded_a_second();
    takes.session.edit(vec![Command::SplitClip { clip: takes.verse, bar: 3 }]).unwrap();
    takes.session.edit(crossfaded(takes.verse, 1.0)).unwrap();

    takes.session.edit(vec![Command::MoveClip { clip: takes.verse, start_tick: BAR_3, to_track: None }]).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), 0, "the verse never crossfaded with the chorus");
}

#[test]
fn a_looped_clip_cut_short_crossfades_no_further_than_its_last_repeat_lasts() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    let a_beat_into_bar_5 = BAR_5 + BAR / 4;
    takes.session.edit(vec![Command::MoveClip { clip: takes.chorus, start_tick: BAR_9, to_track: None }]).unwrap();
    takes.session.edit(vec![Command::LoopClip { clip: takes.verse, end_tick: a_beat_into_bar_5 }]).unwrap();
    takes.session.edit(vec![Command::MoveClip { clip: takes.chorus, start_tick: a_beat_into_bar_5, to_track: None }]).unwrap();

    let refusal = refused_changing_nothing(&mut takes.session, crossfaded(takes.verse, 1.5));
    takes.session.edit(crossfaded(takes.verse, 1.0)).unwrap();

    assert_eq!(refusal, "a crossfade between \"Verse take\" and \"Chorus take\" on \"Vocals\" can last at most 1 second: \"Verse take\" lasts only 0.5 seconds");
}

#[test]
fn a_looped_second_clip_crossfades_at_its_first_start() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    takes.session.edit(vec![Command::LoopClip { clip: takes.chorus, end_tick: BAR_13 }]).unwrap();

    takes.session.edit(crossfaded(takes.verse, 1.0)).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), SECOND);
}
