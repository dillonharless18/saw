use crate::common;

use common::verse_and_chorus::{Keys, verse_then_a_gap_then_chorus, verse_then_chorus_at};
use common::{BAR, BAR_9, C4, clips_on_track, refused_changing_nothing};
use saw_core::{ClipChange, ClipId, Command, Session};

const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_6: u64 = 5 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_13: u64 = 12 * BAR;

fn edit(session: &mut Session, command: Command) {
    session.edit(vec![command]).expect("the edit applies");
}

fn verse_looped_to_bar_8() -> Keys {
    let mut keys = verse_then_a_gap_then_chorus();
    edit(&mut keys.session, Command::LoopClip { clip: keys.verse, end_tick: BAR_9 });
    keys
}

fn placed(keys: &Keys) -> Vec<(ClipId, u64, u64)> {
    clips_on_track(keys.session.project(), keys.track)
        .iter()
        .map(|on| (on.placement.clip, on.placement.start_tick, on.placement.loop_ticks))
        .collect()
}

fn loop_ticks_of(keys: &Keys, clip: ClipId) -> u64 {
    placed(keys).iter().find(|(placed, _, _)| *placed == clip).map(|(_, _, loop_ticks)| *loop_ticks).expect("the clip is placed")
}

fn placements_and_clips(keys: &Keys) -> String {
    let file = keys.session.project().to_file_text();
    file.lines().filter(|line| !line.trim_start().starts_with("\"next_id\"")).collect::<Vec<_>>().join("\n")
}

fn card(keys: &mut Keys, change: ClipChange) -> Result<String, String> {
    keys.session.change_clip(change).map(|made| made.changes.join("\n")).map_err(|refusal| refusal.to_string())
}

fn c4_starts_heard(keys: &Keys) -> Vec<u64> {
    keys.session.project().heard_notes().iter().filter(|heard| heard.note.pitch == C4).map(|heard| heard.note.start_tick).collect()
}

#[test]
fn a_clip_moved_over_repeats_shortens_the_loop_to_end_where_it_starts_and_undo_restores_it_exactly() {
    let mut keys = verse_looped_to_bar_8();
    let before = keys.session.project().to_file_text();

    edit(&mut keys.session, Command::MoveClip { clip: keys.chorus, start_tick: BAR_6, to_track: None });
    let after = keys.session.project().to_file_text();
    assert_eq!(loop_ticks_of(&keys, keys.verse), BAR_6);
    assert_eq!(c4_starts_heard(&keys), vec![0, BAR_5, BAR_6], "the verse once, its repeat in bar 5, then the chorus");

    keys.session.undo().expect("the move is undone");
    assert_eq!(keys.session.project().to_file_text(), before);
    keys.session.redo().expect("the move is done again");
    assert_eq!(keys.session.project().to_file_text(), after);
}

#[test]
fn moving_the_cutting_clip_away_again_does_not_bring_the_repeats_back() {
    let mut keys = verse_looped_to_bar_8();
    edit(&mut keys.session, Command::MoveClip { clip: keys.chorus, start_tick: BAR_6, to_track: None });

    edit(&mut keys.session, Command::MoveClip { clip: keys.chorus, start_tick: BAR_13, to_track: None });

    assert_eq!(loop_ticks_of(&keys, keys.verse), BAR_6);
}

#[test]
fn a_clip_duplicated_drawn_or_lengthened_over_repeats_shortens_the_loop_the_same_way() {
    let duplicated = |keys: &Keys| Command::DuplicateClip { clip: keys.chorus, start_tick: BAR_6, to_track: None };
    let drawn = |keys: &Keys| Command::CreateClip { track: keys.track, start_tick: BAR_6, end_tick: BAR_7, name: String::new() };
    let lengthened = |keys: &Keys| Command::ResizeClip { clip: keys.chorus, start_tick: BAR_6, end_tick: BAR_13 };

    for landing in [duplicated, drawn, lengthened] {
        let mut keys = verse_looped_to_bar_8();
        let command = landing(&keys);
        edit(&mut keys.session, command);
        assert_eq!(loop_ticks_of(&keys, keys.verse), BAR_6);
    }
}

#[test]
fn a_clip_landing_where_the_repeats_begin_ends_the_loop() {
    let mut keys = verse_looped_to_bar_8();

    edit(&mut keys.session, Command::MoveClip { clip: keys.chorus, start_tick: BAR_5, to_track: None });

    assert_eq!(loop_ticks_of(&keys, keys.verse), 0);
}

#[test]
fn a_clip_cutting_a_looped_clips_time_through_ends_its_loop() {
    let mut keys = verse_then_chorus_at(BAR_13);
    edit(&mut keys.session, Command::LoopClip { clip: keys.verse, end_tick: BAR_13 });

    edit(&mut keys.session, Command::MoveClip { clip: keys.chorus, start_tick: BAR_3, to_track: None });

    assert_eq!(loop_ticks_of(&keys, keys.verse), 0);
}

#[test]
fn a_looped_clip_moved_so_its_repeats_reach_another_clip_loops_up_to_that_clip() {
    let mut keys = verse_looped_to_bar_8();

    edit(&mut keys.session, Command::MoveClip { clip: keys.verse, start_tick: BAR_3, to_track: None });

    assert_eq!(placed(&keys), vec![(keys.verse, BAR_3, BAR_9 - BAR_3), (keys.chorus, BAR_9, 0)]);
}

#[test]
fn a_duplicated_looped_clip_is_looped_too() {
    let mut keys = verse_then_chorus_at(BAR_13);
    edit(&mut keys.session, Command::LoopClip { clip: keys.verse, end_tick: BAR_7 });

    edit(&mut keys.session, Command::DuplicateClip { clip: keys.verse, start_tick: BAR_7, to_track: None });

    let copy = placed(&keys)[1];
    assert_eq!((copy.1, copy.2), (BAR_7, BAR_7), "the copy starts at bar 7 and loops for six bars, as the verse does");
    assert_eq!(c4_starts_heard(&keys), vec![0, 4 * BAR, BAR_7, BAR_7 + 4 * BAR, BAR_13]);
}

#[test]
fn a_duplicated_looped_clip_whose_loop_would_reach_the_next_clip_loops_up_to_it() {
    let mut keys = verse_then_chorus_at(BAR_13);
    edit(&mut keys.session, Command::LoopClip { clip: keys.verse, end_tick: BAR_7 });

    edit(&mut keys.session, Command::DuplicateClip { clip: keys.verse, start_tick: BAR_9 - BAR, to_track: None });

    let copy = placed(&keys)[1];
    assert_eq!((copy.1, copy.2), (BAR_9 - BAR, BAR_13 - (BAR_9 - BAR)));
}

#[test]
fn splitting_a_looped_clip_in_its_repeats_or_its_time_through_is_refused_saying_unloop_first() {
    let mut keys = verse_looped_to_bar_8();

    let in_repeats = refused_changing_nothing(&mut keys.session, vec![Command::SplitClip { clip: keys.verse, bar: 6 }]);
    let in_its_time_through = refused_changing_nothing(&mut keys.session, vec![Command::SplitClip { clip: keys.verse, bar: 3 }]);

    let words = "bars 5 to 8 of \"Keys\" repeat bars 1 to 4 of \"Verse\", and a looped clip cannot be split: unloop \"Verse\" first";
    assert_eq!([in_repeats.as_str(), in_its_time_through.as_str()], [words; 2]);
}

#[test]
fn claudes_card_says_which_loop_a_change_shortened_and_where_it_now_ends() {
    let mut keys = verse_looped_to_bar_8();

    let moved = card(&mut keys, ClipChange::Move { track: "Keys", bar: 9, to_bar: 7, to_track: None });

    assert_eq!(
        moved,
        Ok("Moved \"Chorus\" on \"Keys\" from bars 9 to 12 to bars 7 to 10\nIt shortened the loop of \"Verse\" on \"Keys\" to end at bar 6".to_string())
    );
}

#[test]
fn claudes_card_says_a_loop_ended_when_no_repeat_is_left() {
    let mut keys = verse_looped_to_bar_8();

    let made = card(&mut keys, ClipChange::Create { track: "Keys", start_bar: 5, end_bar: 5, name: "Fill" });

    assert_eq!(made, Ok("Made an empty clip \"Fill\" on \"Keys\", bar 5\nIt ended the loop of \"Verse\" on \"Keys\"".to_string()));
}

#[test]
fn claudes_duplicate_with_no_bar_given_lands_after_the_repeats_and_is_looped_too() {
    let mut keys = verse_then_chorus_at(BAR_13);
    edit(&mut keys.session, Command::LoopClip { clip: keys.verse, end_tick: BAR_7 });

    let copied = card(&mut keys, ClipChange::Duplicate { track: "Keys", bar: 1, to_bar: None, to_track: None });

    assert_eq!(copied, Ok("Duplicated \"Verse\" on \"Keys\" to bars 7 to 10".to_string()));
    let copy = placed(&keys)[1];
    assert_eq!((copy.1, copy.2), (BAR_7, BAR_7));
}

#[test]
fn claudes_split_in_a_loops_repeats_is_refused_in_words() {
    let mut keys = verse_looped_to_bar_8();

    let split = card(&mut keys, ClipChange::Split { track: "Keys", bar: 6 });

    assert_eq!(
        split,
        Err("nothing was changed: bars 5 to 8 of \"Keys\" repeat bars 1 to 4 of \"Verse\", and a looped clip cannot be split: unloop \"Verse\" first".to_string())
    );
}

#[test]
fn a_clip_over_a_looped_clips_start_keeps_where_its_loop_ends() {
    let mut keys = verse_then_chorus_at(BAR_13);
    edit(&mut keys.session, Command::LoopClip { clip: keys.verse, end_tick: BAR_9 });

    edit(&mut keys.session, Command::CreateClip { track: keys.track, start_tick: 0, end_tick: BAR, name: String::new() });

    let verse = placed(&keys).into_iter().find(|(clip, _, _)| *clip == keys.verse).expect("the verse is placed");
    assert_eq!((verse.1, verse.1 + verse.2), (BAR, BAR_9), "the verse starts a bar later and its loop still ends at bar 8");
}

#[test]
fn every_way_onto_repeats_is_undone_and_done_again_exactly() {
    let landings: [fn(&Keys) -> Command; 5] = [
        |keys| Command::MoveClip { clip: keys.chorus, start_tick: BAR_6, to_track: None },
        |keys| Command::DuplicateClip { clip: keys.chorus, start_tick: BAR_6, to_track: None },
        |keys| Command::CreateClip { track: keys.track, start_tick: BAR_6, end_tick: BAR_7, name: String::new() },
        |keys| Command::ResizeClip { clip: keys.chorus, start_tick: BAR_6, end_tick: BAR_13 },
        |keys| Command::MoveClip { clip: keys.verse, start_tick: BAR_3, to_track: None },
    ];
    for landing in landings {
        let mut keys = verse_looped_to_bar_8();
        let before = placements_and_clips(&keys);
        let command = landing(&keys);
        edit(&mut keys.session, command);
        let after = placements_and_clips(&keys);

        keys.session.undo().expect("undone");
        assert_eq!(placements_and_clips(&keys), before);
        keys.session.redo().expect("done again");
        assert_eq!(placements_and_clips(&keys), after);
    }
}
