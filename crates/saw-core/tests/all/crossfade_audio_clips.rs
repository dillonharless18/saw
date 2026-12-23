use crate::common;

use common::audio_takes::{Takes, a_synth_and_two_takes, claude, open_proposal_id, parts_on_vocals, proposal_open, source_of};
use common::{BAR, BAR_9, refused_changing_nothing, saved_json};
use saw_core::{ClipChange, ClipId, Command, CommandError, CrossfadeJoin, Fades, Project};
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

    assert_eq!(file["version"], 19);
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

fn join_after(takes: &Takes, clip: ClipId) -> Option<CrossfadeJoin> {
    takes.session.project().crossfade_join(clip)
}

#[test]
fn a_join_says_the_clip_after_it_where_it_is_and_how_long_its_crossfade_may_be() {
    let takes = crossfaded_a_second();

    let join = join_after(&takes, takes.verse).expect("the chorus starts where the verse ends");

    assert_eq!(
        join,
        CrossfadeJoin { next: takes.chorus, next_name: "Chorus take".into(), join_tick: BAR_5, heard_frames: SECOND, longest_frames: seconds(4.0), rate: 44_100, refused: None }
    );
    assert_eq!(join_after(&takes, takes.chorus), None, "nothing starts where the chorus ends");
    assert_eq!(join_after(&takes, takes.riff), None, "a clip of notes has no join");
}

#[test]
fn clips_that_do_not_touch_have_no_join() {
    let takes = a_synth_and_two_takes();

    assert_eq!(join_after(&takes, takes.verse), None);
}

#[test]
fn a_join_with_no_hidden_audio_on_a_side_says_why_none_can_be_set() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(vec![Command::MoveClip { clip: takes.chorus, start_tick: BAR_5, to_track: None }]).unwrap();

    let join = join_after(&takes, takes.verse).unwrap();

    assert_eq!(join.refused, Some(CommandError::NoAudioBeforeItsStart { clip: "Chorus take".into() }));
    assert_eq!(join.longest_frames, 0);
}

#[test]
fn after_a_faster_tempo_the_crossfade_heard_is_shorter_than_the_one_stored() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    takes.session.edit(crossfaded(takes.verse, 4.0)).unwrap();
    takes.session.edit(vec![Command::FadeClip { clip: takes.chorus, fades: Fades { in_frames: 0, out_frames: seconds(1.0) } }]).unwrap();

    takes.session.edit(vec![Command::SetTempo { bpm: 300.0 }]).unwrap();
    let join = join_after(&takes, takes.verse).unwrap();

    assert_eq!(crossfade_of(takes.session.project(), takes.verse), seconds(4.0), "stored as it was set");
    assert_eq!(join.heard_frames, 123_480, "the chorus lasts 2.4 seconds at 300 bpm, 1 of them its fade out");
    assert_eq!(join.longest_frames, 123_480);
}

fn claude_crossfades(takes: &mut Takes, bar: u32, seconds: f64) -> Result<Vec<String>, String> {
    claude(takes, ClipChange::Crossfade { track: "Vocals", bar, seconds })
}

#[test]
fn claude_crossfades_a_clip_into_the_one_after_it_from_any_bar_it_plays_and_the_card_says_so() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();

    let card = claude_crossfades(&mut takes, 3, 0.5).unwrap();

    assert_eq!(card, ["The audio clip \"Verse take\" on \"Vocals\" (bars 1 to 4) now crossfades into \"Chorus take\" over 0.5 seconds"]);
    assert_eq!(crossfade_of(takes.session.project(), takes.verse), seconds(0.5));
    takes.session.undo().unwrap();
    assert_eq!(crossfade_of(takes.session.project(), takes.verse), 0);
}

#[test]
fn claude_takes_a_crossfade_off_with_0_seconds_and_the_card_says_so() {
    let mut takes = crossfaded_a_second();

    let card = claude_crossfades(&mut takes, 1, 0.0).unwrap();

    assert_eq!(card, ["The audio clip \"Verse take\" on \"Vocals\" (bars 1 to 4) no longer crossfades into \"Chorus take\""]);
    assert_eq!(crossfade_of(takes.session.project(), takes.verse), 0);
}

#[test]
fn claude_asking_for_a_crossfade_the_clip_already_has_or_has_not_is_told_so() {
    let mut takes = crossfaded_a_second();

    assert_eq!(
        claude_crossfades(&mut takes, 1, 1.0).unwrap_err(),
        "nothing was changed: the audio clip \"Verse take\" on \"Vocals\" (bars 1 to 4) already crossfades into \"Chorus take\" over 1 second"
    );
    takes.session.edit(crossfaded(takes.verse, 0.0)).unwrap();
    assert_eq!(
        claude_crossfades(&mut takes, 1, 0.0).unwrap_err(),
        "nothing was changed: the audio clip \"Verse take\" on \"Vocals\" (bars 1 to 4) has no crossfade into \"Chorus take\" to take off"
    );
}

#[test]
fn claude_is_refused_with_the_cores_words_for_notes_clips_that_do_not_touch_and_a_crossfade_too_long() {
    let mut takes = a_synth_and_two_takes();
    let notes = claude(&mut takes, ClipChange::Crossfade { track: "Synth", bar: 1, seconds: 1.0 }).unwrap_err();
    let apart = claude_crossfades(&mut takes, 1, 1.0).unwrap_err();
    let mut touching = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    let too_long = claude_crossfades(&mut touching, 1, 4.5).unwrap_err();

    assert_eq!(notes, "nothing was changed: the clip \"Riff\" on \"Synth\" holds notes, and only audio clips crossfade");
    assert_eq!(apart, "nothing was changed: no audio clip starts where \"Verse take\" on \"Vocals\" ends, so there is nothing to crossfade it with");
    assert_eq!(
        too_long,
        "nothing was changed: a crossfade between \"Verse take\" and \"Chorus take\" on \"Vocals\" can last at most 4 seconds: \"Chorus take\" has only 2 seconds of hidden audio before its start"
    );
}

#[test]
fn claude_crossfading_keeps_an_open_proposal_open() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    let open = Some(open_proposal_id(&mut takes));

    claude_crossfades(&mut takes, 1, 1.0).unwrap();

    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn claude_is_told_a_crossfade_as_heard_where_it_is_told_about_the_clip() {
    let takes = crossfaded_a_second();
    let s = &takes.session;

    let context = s.chat_context(&[], None);
    let read = s.project().read_region(1, 12).unwrap();
    let selected = s.clip_chat_context(takes.verse, None);

    let verse = "audio clip \"Verse take\" plays bars 1 to 4, crossfading into \"Chorus take\" over 1 second (you cannot hear or read audio)";
    for text in [&context, &read] {
        assert!(text.contains(verse), "{text}");
    }
    assert!(selected.contains("Selected: audio clip \"Verse take\" on \"Vocals\", bars 1 to 4, crossfading into \"Chorus take\" over 1 second (you cannot"), "{selected}");
}

fn crossfaded_4_seconds_then_300_bpm() -> Takes {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    takes.session.edit(crossfaded(takes.verse, 4.0)).unwrap();
    takes.session.edit(vec![Command::FadeClip { clip: takes.chorus, fades: Fades { in_frames: 0, out_frames: seconds(1.0) } }]).unwrap();
    takes.session.edit(vec![Command::SetTempo { bpm: 300.0 }]).unwrap();
    takes
}

#[test]
fn after_a_faster_tempo_claude_asking_for_the_length_stored_is_told_the_longest_and_asking_for_the_length_heard_is_told_it_already_is() {
    let mut takes = crossfaded_4_seconds_then_300_bpm();

    let stored = claude_crossfades(&mut takes, 1, 4.0).unwrap_err();
    let heard = claude_crossfades(&mut takes, 1, 2.8).unwrap_err();

    assert_eq!(
        stored,
        "nothing was changed: a crossfade between \"Verse take\" and \"Chorus take\" on \"Vocals\" can last at most 2.8 seconds: \"Chorus take\" has only 1.4 seconds left beside its other fade"
    );
    assert_eq!(heard, "nothing was changed: the audio clip \"Verse take\" on \"Vocals\" (bars 1 to 4) already crossfades into \"Chorus take\" over 2.8 seconds");
}

#[test]
fn a_join_where_the_clips_other_edges_leave_no_room_says_why_none_can_be_set() {
    let mut takes = the_chorus_trimmed_by_a_bar_starting_where_the_verse_ends();
    takes.session.edit(vec![Command::FadeClip { clip: takes.chorus, fades: Fades { in_frames: 0, out_frames: seconds(6.0) } }]).unwrap();

    let join = join_after(&takes, takes.verse).unwrap();

    assert_eq!(join.longest_frames, 0);
    assert_eq!(
        join.refused.map(|why| why.to_string()),
        Some("a crossfade between \"Verse take\" and \"Chorus take\" on \"Vocals\" can last at most 0 seconds: \"Chorus take\" has only 0 seconds left beside its other fade".to_string())
    );
}

#[test]
fn the_edges_a_crossfade_takes_are_half_of_it_on_each_clip() {
    let takes = crossfaded_a_second();
    let p = takes.session.project();

    assert_eq!(p.crossfaded_edges(takes.verse), Fades { in_frames: 0, out_frames: SECOND / 2 });
    assert_eq!(p.crossfaded_edges(takes.chorus), Fades { in_frames: SECOND / 2, out_frames: 0 });
    assert_eq!(p.crossfaded_edges(takes.riff), Fades::NONE);
}
