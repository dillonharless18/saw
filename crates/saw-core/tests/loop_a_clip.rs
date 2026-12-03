mod common;

use common::verse_and_chorus::{Keys, verse_then_a_gap_then_chorus, verse_then_chorus_at};
use common::{BAR, BAR_9, C4, clips_on_track, newest_set_aside, open_proposal_on, refused_changing_nothing};
use saw_core::{ClipChange, Session, ClipChangeError, ClipId, Command, HandStep, SettingsChange, WhySetAside};

const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_6: u64 = 5 * BAR;
const BAR_11: u64 = 10 * BAR;
const BAR_13: u64 = 12 * BAR;
const BAR_17: u64 = 16 * BAR;

fn loop_to(session: &mut Session, clip: ClipId, end_tick: u64) -> Result<(), String> {
    session
        .edit(vec![Command::LoopClip { clip, end_tick }])
        .map(|notes| assert_eq!(notes, vec![], "a loop reports no notes to select"))
        .map_err(|refusal| refusal.to_string())
}

fn loop_ticks_of(keys: &Keys, clip: ClipId) -> u64 {
    clips_on_track(keys.session.project(), keys.track)
        .iter()
        .find(|on| on.placement.clip == clip)
        .map(|on| on.placement.loop_ticks)
        .expect("the clip is placed")
}

fn verse_starts_heard(keys: &Keys) -> Vec<(u64, bool)> {
    let verse_notes_at = |tick: u64| tick < BAR_13;
    keys.session
        .project()
        .heard_notes()
        .iter()
        .filter(|heard| heard.note.pitch == C4 && verse_notes_at(heard.note.start_tick))
        .map(|heard| (heard.note.start_tick, heard.repeat))
        .collect()
}

fn claude(keys: &mut Keys, change: ClipChange) -> Result<SettingsChange, ClipChangeError> {
    keys.session.change_clip(change)
}

fn card(keys: &mut Keys, change: ClipChange) -> Result<String, String> {
    claude(keys, change).map(|made| made.changes.join("\n")).map_err(|refusal| refusal.to_string())
}

fn loops(bar: u32, end_bar: u32) -> ClipChange<'static> {
    ClipChange::Loop { track: "Keys", bar, end_bar }
}

fn unloops(bar: u32) -> ClipChange<'static> {
    ClipChange::Unloop { track: "Keys", bar }
}

#[test]
fn a_loop_repeats_the_clip_up_to_the_end_asked_and_unlooping_stops_it() {
    let mut keys = verse_then_chorus_at(BAR_13);

    loop_to(&mut keys.session, keys.verse, BAR_11).unwrap();

    assert_eq!(loop_ticks_of(&keys, keys.verse), BAR_11);
    assert_eq!(verse_starts_heard(&keys), vec![(0, false), (BAR_5, true), (2 * BAR_5, true)]);

    loop_to(&mut keys.session, keys.verse, BAR_5).unwrap();

    assert_eq!(loop_ticks_of(&keys, keys.verse), 0);
    assert_eq!(verse_starts_heard(&keys), vec![(0, false)]);
}

#[test]
fn a_loop_asked_past_the_next_clips_start_stops_there() {
    let mut keys = verse_then_a_gap_then_chorus();

    loop_to(&mut keys.session, keys.verse, BAR_13).unwrap();

    assert_eq!(loop_ticks_of(&keys, keys.verse), BAR_9);
    assert_eq!(loop_ticks_of(&keys, keys.chorus), 0, "the chorus is left as it was");
}

#[test]
fn claudes_loop_card_says_where_the_loop_ends_and_which_clip_stopped_it() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert_eq!(card(&mut keys, loops(2, 12)), Ok("\"Verse\" on \"Keys\" (bars 1 to 4) now loops to bar 8, where \"Chorus\" starts".to_string()));
    assert_eq!(loop_ticks_of(&keys, keys.verse), BAR_9);

    let mut keys = verse_then_chorus_at(BAR_13);
    assert_eq!(card(&mut keys, loops(1, 10)), Ok("\"Verse\" on \"Keys\" (bars 1 to 4) now loops to bar 10".to_string()));
}

#[test]
fn a_loop_and_its_undo_are_exact_and_a_loop_already_ending_there_is_no_step() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().to_file_text();

    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();
    let looped = keys.session.project().to_file_text();
    keys.session.undo().unwrap();

    assert_eq!(keys.session.project().to_file_text(), before);
    keys.session.redo().unwrap();
    assert_eq!(keys.session.project().to_file_text(), looped);
    let steps = keys.session.done_step_ids();
    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();
    loop_to(&mut keys.session, keys.chorus, BAR_13).unwrap();
    assert_eq!(keys.session.done_step_ids(), steps, "looping to where it loops, or unlooping a clip that does not loop, is no step");
}

#[test]
fn a_loop_past_the_projects_end_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();

    let refusal = refused_changing_nothing(&mut keys.session, vec![Command::LoopClip { clip: keys.chorus, end_tick: BAR_17 + BAR }]);

    assert!(refusal.contains("cannot end at bar 17"), "{refusal}");
}

#[test]
fn resizing_a_looped_clips_time_through_keeps_the_loops_span() {
    let mut keys = verse_then_chorus_at(BAR_13);
    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();

    keys.session.edit(vec![Command::ResizeClip { clip: keys.verse, start_tick: 0, end_tick: BAR_3 }]).unwrap();

    assert_eq!(loop_ticks_of(&keys, keys.verse), BAR_9);
    assert_eq!(verse_starts_heard(&keys), vec![(0, false), (BAR_3, true), (2 * BAR_3, true), (3 * BAR_3, true)]);
}

#[test]
fn a_clip_moved_duplicated_or_drawn_onto_repeats_is_refused_saying_unloop_first() {
    let mut keys = verse_then_a_gap_then_chorus();
    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();
    let on_repeats = "bars 5 to 8 of \"Keys\" repeat bars 1 to 4 of \"Verse\", and no other clip can play there: unloop \"Verse\" first";

    let moved = refused_changing_nothing(&mut keys.session, vec![Command::MoveClip { clip: keys.chorus, start_tick: BAR_6, to_track: None }]);
    let copied = refused_changing_nothing(&mut keys.session, vec![Command::DuplicateClip { clip: keys.chorus, start_tick: BAR_6, to_track: None }]);
    let drawn = refused_changing_nothing(
        &mut keys.session,
        vec![Command::CreateClip { track: keys.track, start_tick: BAR_6, end_tick: BAR_6 + BAR, name: String::new() }],
    );

    assert_eq!([moved.as_str(), copied.as_str(), drawn.as_str()], [on_repeats; 3]);
}

#[test]
fn a_looped_clip_whose_repeats_would_land_on_another_clip_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();
    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();

    let moved = refused_changing_nothing(&mut keys.session, vec![Command::MoveClip { clip: keys.verse, start_tick: BAR_3, to_track: None }]);

    assert_eq!(moved, "bars 7 to 10 of \"Keys\" repeat bars 3 to 6 of \"Verse\", and no other clip can play there: unloop \"Verse\" first");
}

#[test]
fn a_clip_cut_short_under_a_moved_clip_cannot_keep_repeats_that_run_on_under_it() {
    let mut keys = verse_then_chorus_at(BAR_13);
    loop_to(&mut keys.session, keys.verse, BAR_13).unwrap();

    let refusal = refused_changing_nothing(&mut keys.session, vec![Command::MoveClip { clip: keys.chorus, start_tick: BAR_3, to_track: None }]);

    assert!(refusal.ends_with("unloop \"Verse\" first"), "{refusal}");
}

#[test]
fn splitting_a_looped_clip_is_refused_saying_unloop_first() {
    let mut keys = verse_then_a_gap_then_chorus();
    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();

    let refusal = refused_changing_nothing(&mut keys.session, vec![Command::SplitClip { clip: keys.verse, bar: 3 }]);

    assert!(refusal.ends_with("unloop \"Verse\" first"), "{refusal}");
}

#[test]
fn the_gate_asks_before_a_loop_by_hand_with_a_proposal_open_and_claudes_loop_sets_it_aside() {
    let mut keys = verse_then_a_gap_then_chorus();
    let open = open_proposal_on(&mut keys.session, "Keys", 3);

    assert!(keys.session.would_set_aside(&HandStep::Edit(vec![Command::LoopClip { clip: keys.verse, end_tick: BAR_9 }])));

    let made = claude(&mut keys, loops(1, 8)).unwrap();

    assert_eq!(made.proposal_set_aside, Some(open.id));
    assert_eq!(newest_set_aside(&keys.session), (&open, WhySetAside::ClipChange));
}

#[test]
fn claude_can_name_a_looped_clip_by_a_bar_of_its_repeats_to_loop_or_unloop_it() {
    let mut keys = verse_then_a_gap_then_chorus();
    card(&mut keys, loops(1, 6)).unwrap();

    assert_eq!(card(&mut keys, loops(6, 8)), Ok("\"Verse\" on \"Keys\" (bars 1 to 4) now loops to bar 8".to_string()));
    assert_eq!(card(&mut keys, unloops(7)), Ok("\"Verse\" on \"Keys\" (bars 1 to 4) no longer loops".to_string()));
    assert_eq!(loop_ticks_of(&keys, keys.verse), 0);
}

#[test]
fn claudes_loop_is_refused_in_words_when_it_would_change_nothing_or_end_inside_the_clip() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert_eq!(
        card(&mut keys, unloops(2)),
        Err("nothing was changed: the clip \"Verse\" on \"Keys\" does not loop".to_string())
    );
    assert_eq!(
        card(&mut keys, loops(2, 4)),
        Err("nothing was changed: the clip \"Verse\" on \"Keys\" plays bars 1 to 4, so a loop must reach past bar 4; to stop its loop, unloop it".to_string())
    );
    card(&mut keys, loops(2, 8)).unwrap();
    assert_eq!(card(&mut keys, loops(2, 8)), Err("nothing was changed: the clip \"Verse\" on \"Keys\" already loops to bar 8".to_string()));
    assert!(card(&mut keys, loops(6, 0)).unwrap_err().contains("no bar 0"));
}

#[test]
fn a_loop_on_a_bar_with_no_clip_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();

    let refusal = card(&mut keys, loops(6, 8)).unwrap_err();

    assert!(refusal.contains("no clip"), "{refusal}");
}

#[test]
fn a_refused_duplicate_gives_out_no_clip_id_so_the_next_clip_made_takes_the_id_it_would_have() {
    let mut keys = verse_then_a_gap_then_chorus();
    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();
    let next_id = ClipId(keys.verse.0.max(keys.chorus.0) + 1);

    refused_changing_nothing(&mut keys.session, vec![Command::DuplicateClip { clip: keys.chorus, start_tick: BAR_6, to_track: None }]);
    keys.session.edit(vec![Command::CreateClip { track: keys.track, start_tick: BAR_13, end_tick: BAR_13 + BAR, name: String::new() }]).unwrap();

    let made = clips_on_track(keys.session.project(), keys.track).last().map(|on| on.placement.clip);
    assert_eq!(made, Some(next_id));
}

#[test]
fn a_time_through_lengthened_to_the_loops_end_ends_the_loop_and_shortening_it_again_brings_no_repeats_back() {
    let mut keys = verse_then_chorus_at(BAR_13);
    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();

    keys.session.edit(vec![Command::ResizeClip { clip: keys.verse, start_tick: 0, end_tick: BAR_11 }]).unwrap();
    assert_eq!(loop_ticks_of(&keys, keys.verse), 0);

    keys.session.edit(vec![Command::ResizeClip { clip: keys.verse, start_tick: 0, end_tick: BAR_5 }]).unwrap();
    assert_eq!(verse_starts_heard(&keys), vec![(0, false)]);
}

#[test]
fn a_clip_whose_start_is_dragged_earlier_onto_repeats_is_refused_saying_unloop_first() {
    let mut keys = verse_then_a_gap_then_chorus();
    loop_to(&mut keys.session, keys.verse, BAR_9).unwrap();

    let refusal = refused_changing_nothing(&mut keys.session, vec![Command::ResizeClip { clip: keys.chorus, start_tick: BAR_6 + BAR, end_tick: BAR_13 }]);

    assert!(refusal.ends_with("unloop \"Verse\" first"), "{refusal}");
}
