mod common;

use common::{
    BAR, C4, E4, G4, four_four_bars_long, heard_from, newest_set_aside, open_proposal_on, placed,
    quarter_note,
};
use saw_core::{
    Clip, ClipChange, ClipId, ClipPlacement, Command, HandStep, NoteRef, Session, TrackId,
    WhySetAside,
};

const BARS: u32 = 16;
const FOUR_BARS: u64 = 4 * BAR;
const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_9: u64 = 8 * BAR;
const BAR_11: u64 = 10 * BAR;
const BAR_13: u64 = 12 * BAR;
const BAR_15: u64 = 14 * BAR;
const BAR_17: u64 = 16 * BAR;
const NOT_A_CLIP: ClipId = ClipId(99);

struct Keys {
    session: Session,
    track: TrackId,
    verse: ClipId,
    chorus: ClipId,
}

fn verse_then_chorus_at(chorus_start: u64) -> Keys {
    let mut project = four_four_bars_long(BARS);
    let track = project.add_track("Keys");
    let verse_notes = vec![
        quarter_note(C4, 0),
        quarter_note(E4, BAR),
        quarter_note(G4, 3 * BAR),
    ];
    let verse = project.add_clip(Clip::midi(FOUR_BARS, verse_notes).named("Verse"));
    let chorus = project.add_clip(
        Clip::midi(
            FOUR_BARS,
            vec![quarter_note(C4, 0), quarter_note(G4, 3 * BAR)],
        )
        .named("Chorus"),
    );
    project.place_clip(track, verse, 0);
    project.place_clip(track, chorus, chorus_start);
    Keys {
        session: Session::new(project),
        track,
        verse,
        chorus,
    }
}

fn verse_then_a_gap_then_chorus() -> Keys {
    verse_then_chorus_at(BAR_9)
}

fn resize(session: &mut Session, clip: ClipId, end_tick: u64) -> Result<(), String> {
    let start_tick = played_from(session, clip);
    resize_to(session, clip, start_tick, end_tick)
}

fn played_from(session: &Session, clip: ClipId) -> u64 {
    session
        .project()
        .tracks()
        .iter()
        .flat_map(|track| &track.placements)
        .find(|placed| placed.clip == clip)
        .map_or(0, |placed| placed.start_tick)
}

fn resize_to(session: &mut Session, clip: ClipId, start_tick: u64, end_tick: u64) -> Result<(), String> {
    session
        .edit(vec![Command::ResizeClip { clip, start_tick, end_tick }])
        .map(|notes| assert_eq!(notes, vec![], "a resize reports no notes to select"))
        .map_err(|refusal| refusal.to_string())
}

fn heard_refs(session: &Session, clip: ClipId) -> Vec<(NoteRef, u64)> {
    heard_from(session.project(), clip)
}

fn change_clip(
    keys: &mut Keys,
    bar: u32,
    start_bar: Option<u32>,
    end_bar: Option<u32>,
) -> Result<String, String> {
    keys.session
        .change_clip(ClipChange::Resize {
            track: "Keys",
            bar,
            start_bar,
            end_bar,
        })
        .map(|made| made.changes.join("\n"))
        .map_err(|refusal| refusal.to_string())
}

#[test]
fn shortening_hides_the_notes_past_the_new_end_and_lengthening_brings_the_same_notes_back() {
    let mut keys = verse_then_a_gap_then_chorus();
    let heard_before = heard_refs(&keys.session, keys.verse);

    resize(&mut keys.session, keys.verse, BAR_3).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[0], (keys.verse, 0, 2 * BAR));
    assert_eq!(heard_refs(&keys.session, keys.verse), heard_before[..2].to_vec());
    assert_eq!(keys.session.project().clip(keys.verse).unwrap().notes().len(), 3, "hidden, not deleted");

    resize(&mut keys.session, keys.verse, BAR_5).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[0], (keys.verse, 0, FOUR_BARS));
    assert_eq!(heard_refs(&keys.session, keys.verse), heard_before);
}

#[test]
fn a_resize_is_one_exact_undo_step() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    resize(&mut keys.session, keys.verse, BAR_3).unwrap();
    let shortened = keys.session.project().clone();
    assert_eq!(keys.session.done_step_ids().len(), 1);

    keys.session.undo().unwrap();
    assert_eq!(keys.session.project(), &before);
    keys.session.redo().unwrap();
    assert_eq!(keys.session.project(), &shortened);
}

#[test]
fn a_resize_to_the_same_size_is_no_undo_step() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    resize(&mut keys.session, keys.verse, BAR_5).unwrap();

    assert_eq!(keys.session.project(), &before);
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn lengthening_over_a_neighbours_start_trims_it_and_undo_is_exact() {
    let mut keys = verse_then_chorus_at(BAR_5);
    let before = keys.session.project().clone();
    let chorus_heard_from_bar_7: Vec<(NoteRef, u64)> = heard_refs(&keys.session, keys.chorus)
        .into_iter()
        .filter(|(_, tick)| *tick >= BAR_7)
        .collect();

    resize(&mut keys.session, keys.verse, BAR_7).unwrap();

    assert_eq!(
        placed(keys.session.project(), keys.track),
        vec![(keys.verse, 0, 6 * BAR), (keys.chorus, BAR_7, 2 * BAR)]
    );
    assert_eq!(heard_refs(&keys.session, keys.chorus), chorus_heard_from_bar_7);

    keys.session.undo().unwrap();
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn lengthening_over_all_of_a_neighbour_takes_it_out() {
    let mut keys = verse_then_chorus_at(BAR_5);

    resize(&mut keys.session, keys.verse, BAR_11).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track), vec![(keys.verse, 0, 10 * BAR)]);
    assert!(keys.session.project().clip(keys.chorus).is_none());
}

#[test]
fn a_resize_to_end_at_or_before_the_start_is_refused_and_changes_nothing() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    let refusal = resize(&mut keys.session, keys.chorus, BAR_9).unwrap_err();
    assert!(refusal.contains("must end after it starts"), "{refusal}");
    assert!(resize(&mut keys.session, keys.chorus, BAR_5).is_err());

    assert_eq!(keys.session.project(), &before);
}

#[test]
fn lengthening_past_the_project_end_is_refused() {
    let mut keys = verse_then_chorus_at(BAR_13);
    let before = keys.session.project().clone();

    let refusal = resize(&mut keys.session, keys.chorus, BAR_17 + BAR).unwrap_err();

    assert!(refusal.contains("cannot end at bar 17"), "{refusal}");
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn a_clip_reaching_past_the_end_can_still_be_shortened() {
    let mut keys = verse_then_chorus_at(BAR_15);

    resize(&mut keys.session, keys.chorus, BAR_17).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[1], (keys.chorus, BAR_15, 2 * BAR));
}

#[test]
fn resizing_a_clip_that_is_not_there_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert!(resize(&mut keys.session, NOT_A_CLIP, BAR_3).is_err());
}

#[test]
fn the_gate_asks_before_a_resize_by_hand_with_a_proposal_open() {
    let mut keys = verse_then_a_gap_then_chorus();
    open_proposal_on(&mut keys.session, "Keys", 3);

    assert!(keys.session.would_set_aside(&HandStep::Edit(vec![Command::ResizeClip {
        clip: keys.verse,
        start_tick: 0,
        end_tick: BAR_3,
    }])));
    assert!(keys.session.would_set_aside(&HandStep::Edit(vec![Command::ResizeClip {
        clip: keys.verse,
        start_tick: BAR_3,
        end_tick: BAR_5,
    }])));
}

#[test]
fn claudes_shortening_says_which_notes_are_hidden_and_its_card_undoes_it() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    let made = keys
        .session
        .change_clip(ClipChange::Resize {
            track: "Keys",
            bar: 3,
            start_bar: None,
            end_bar: Some(2),
        })
        .unwrap();

    assert_eq!(
        made.changes,
        vec![r#"Shortened "Verse" on "Keys" to bars 1 to 2; its 1 note in bars 3 to 4 is hidden, not deleted"#]
    );
    assert_eq!(keys.session.undo_step(made.step), Ok(true));
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_lengthening_says_which_notes_are_heard_again_and_what_it_cut() {
    let mut keys = verse_then_chorus_at(BAR_7);
    change_clip(&mut keys, 1, None, Some(2)).unwrap();

    let card = change_clip(&mut keys, 1, Some(1), Some(7)).unwrap();

    assert_eq!(
        card,
        "Lengthened \"Verse\" on \"Keys\" to bars 1 to 7; its 1 note in bars 3 to 7 is heard again\n\
         It trimmed \"Chorus\" to start at bar 8; its 1 note in bar 7 is hidden"
    );
}

#[test]
fn claudes_lengthening_over_empty_bars_says_only_the_new_bars() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert_eq!(
        change_clip(&mut keys, 1, None, Some(6)),
        Ok(r#"Lengthened "Verse" on "Keys" to bars 1 to 6"#.to_string())
    );
}

#[test]
fn claudes_resize_that_changes_nothing_is_refused_in_words() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();
    let already = "nothing was changed: the clip \"Verse\" on \"Keys\" already plays bars 1 to 4".to_string();

    assert_eq!(change_clip(&mut keys, 2, None, Some(4)), Err(already.clone()));
    assert_eq!(change_clip(&mut keys, 2, None, None), Err(already.clone()));
    assert_eq!(change_clip(&mut keys, 2, Some(1), None), Err(already));
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_resize_to_end_before_the_start_or_past_the_end_is_refused() {
    let mut keys = verse_then_chorus_at(BAR_13);

    assert_eq!(
        change_clip(&mut keys, 13, None, Some(11)),
        Err("nothing was changed: a clip cannot end at bar 11, before it starts at bar 13; end it at bar 13 or later".to_string())
    );
    assert!(change_clip(&mut keys, 13, None, Some(17)).unwrap_err().contains("cannot end at bar 17"));
    assert!(change_clip(&mut keys, 0, None, Some(4)).unwrap_err().contains("no bar 0"));
}

#[test]
fn claudes_resize_to_the_largest_bar_number_is_refused_as_past_the_end() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    let refusal = change_clip(&mut keys, 1, None, Some(u32::MAX)).unwrap_err();

    assert!(refusal.contains(&format!("cannot end at bar {}", u32::MAX)), "{refusal}");
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_resize_sets_an_open_proposal_aside_as_a_clip_change() {
    let mut keys = verse_then_a_gap_then_chorus();
    let open = open_proposal_on(&mut keys.session, "Keys", 3);

    let made = keys
        .session
        .change_clip(ClipChange::Resize {
            track: "Keys",
            bar: 1,
            start_bar: None,
            end_bar: Some(6),
        })
        .unwrap();

    assert_eq!(made.proposal_set_aside, Some(open.id));
    assert_eq!(newest_set_aside(&keys.session), (&open, WhySetAside::ClipChange));
}

#[test]
fn a_trimmed_clip_resizes_from_where_it_plays_and_its_notes_keep_their_ticks() {
    let mut keys = verse_then_chorus_at(BAR_5);
    resize(&mut keys.session, keys.verse, BAR_7).unwrap();
    let chorus_heard = heard_refs(&keys.session, keys.chorus);
    assert_eq!(chorus_heard.iter().map(|(_, tick)| *tick).collect::<Vec<_>>(), vec![BAR_7 + BAR]);

    let card = change_clip(&mut keys, 7, None, Some(7)).unwrap();

    assert_eq!(card, r#"Shortened "Chorus" on "Keys" to bar 7; its 1 note in bar 8 is hidden, not deleted"#);
    assert_eq!(heard_refs(&keys.session, keys.chorus), vec![]);

    resize(&mut keys.session, keys.chorus, BAR_9).unwrap();

    assert_eq!(heard_refs(&keys.session, keys.chorus), chorus_heard);
    assert_eq!(placed(keys.session.project(), keys.track)[1], (keys.chorus, BAR_7, 2 * BAR));
}

#[test]
fn trimming_the_start_hides_the_notes_before_it_and_moving_it_back_brings_the_same_notes_back_on_their_ticks() {
    let mut keys = verse_then_a_gap_then_chorus();
    let heard_before = heard_refs(&keys.session, keys.verse);

    resize_to(&mut keys.session, keys.verse, BAR_3, BAR_5).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[0], (keys.verse, BAR_3, 2 * BAR));
    assert_eq!(heard_refs(&keys.session, keys.verse), heard_before[2..].to_vec());
    assert_eq!(keys.session.project().clip(keys.verse).unwrap().notes().len(), 3, "hidden, not deleted");

    resize_to(&mut keys.session, keys.verse, 0, BAR_5).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[0], (keys.verse, 0, FOUR_BARS));
    assert_eq!(heard_refs(&keys.session, keys.verse), heard_before);
}

#[test]
fn a_start_trim_is_one_exact_undo_step() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    resize_to(&mut keys.session, keys.verse, BAR_3, BAR_5).unwrap();
    let trimmed = keys.session.project().clone();
    assert_eq!(keys.session.done_step_ids().len(), 1);

    keys.session.undo().unwrap();
    assert_eq!(keys.session.project(), &before);
    keys.session.redo().unwrap();
    assert_eq!(keys.session.project(), &trimmed);
}

#[test]
fn both_edges_where_they_are_is_no_undo_step() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    resize_to(&mut keys.session, keys.chorus, BAR_9, BAR_13).unwrap();

    assert_eq!(keys.session.project(), &before);
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn moving_the_start_earlier_over_the_previous_clip_cuts_it_and_undo_is_exact() {
    let mut keys = verse_then_chorus_at(BAR_5);
    let before = keys.session.project().clone();
    let chorus_heard = heard_refs(&keys.session, keys.chorus);
    let verse_heard_before_bar_3: Vec<(NoteRef, u64)> =
        heard_refs(&keys.session, keys.verse).into_iter().filter(|(_, tick)| *tick < BAR_3).collect();

    resize_to(&mut keys.session, keys.chorus, BAR_3, BAR_9).unwrap();

    assert_eq!(
        placed(keys.session.project(), keys.track),
        vec![(keys.verse, 0, 2 * BAR), (keys.chorus, BAR_3, 6 * BAR)]
    );
    assert_eq!(heard_refs(&keys.session, keys.chorus), chorus_heard);
    assert_eq!(heard_refs(&keys.session, keys.verse), verse_heard_before_bar_3);

    keys.session.undo().unwrap();
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn moving_the_start_earlier_than_the_clip_ever_began_keeps_every_note_on_its_tick() {
    let mut keys = verse_then_a_gap_then_chorus();
    let chorus_heard = heard_refs(&keys.session, keys.chorus);

    resize_to(&mut keys.session, keys.chorus, BAR_7, BAR_13).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[1], (keys.chorus, BAR_7, 6 * BAR));
    assert_eq!(heard_refs(&keys.session, keys.chorus), chorus_heard);

    resize_to(&mut keys.session, keys.chorus, BAR_11, BAR_13).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[1], (keys.chorus, BAR_11, 2 * BAR));
    assert_eq!(heard_refs(&keys.session, keys.chorus), chorus_heard[1..].to_vec());
}

#[test]
fn a_start_at_or_after_the_end_or_past_the_project_end_is_refused_and_changes_nothing() {
    let mut keys = verse_then_chorus_at(BAR_15);
    let before = keys.session.project().clone();

    let refusal = resize_to(&mut keys.session, keys.verse, BAR_5, BAR_5).unwrap_err();
    assert!(refusal.contains("must end after it starts"), "{refusal}");
    assert!(resize_to(&mut keys.session, keys.verse, BAR_7, BAR_5).is_err());
    let past = resize_to(&mut keys.session, keys.chorus, BAR_17, BAR_17 + 2 * BAR).unwrap_err();
    assert!(past.contains("cannot start at bar 17"), "{past}");

    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_start_trim_says_which_notes_are_hidden_and_its_card_undoes_it() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    let made = keys
        .session
        .change_clip(ClipChange::Resize {
            track: "Keys",
            bar: 4,
            start_bar: Some(3),
            end_bar: None,
        })
        .unwrap();

    assert_eq!(
        made.changes,
        vec![r#"Trimmed "Verse" on "Keys" to start at bar 3; its 2 notes in bars 1 to 2 are hidden, not deleted"#]
    );
    assert_eq!(keys.session.undo_step(made.step), Ok(true));
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_resize_moves_both_edges_in_one_call_with_a_line_for_each_and_for_what_it_cut() {
    let mut keys = verse_then_chorus_at(BAR_5);

    let card = change_clip(&mut keys, 5, Some(3), Some(6)).unwrap();

    assert_eq!(
        card,
        "Extended \"Chorus\" on \"Keys\" to start at bar 3\n\
         Shortened \"Chorus\" on \"Keys\" to bars 3 to 6; its 1 note in bars 7 to 8 is hidden, not deleted\n\
         It cut \"Verse\" (bars 1 to 4) to bars 1 to 2; its 1 note in 3 to 4 is hidden, not deleted"
    );
    assert_eq!(placed(keys.session.project(), keys.track), vec![(keys.verse, 0, 2 * BAR), (keys.chorus, BAR_3, 4 * BAR)]);
}

#[test]
fn claudes_start_moved_back_says_which_notes_are_heard_again() {
    let mut keys = verse_then_a_gap_then_chorus();
    change_clip(&mut keys, 1, Some(3), None).unwrap();

    assert_eq!(
        change_clip(&mut keys, 3, Some(1), None),
        Ok(r#"Extended "Verse" on "Keys" to start at bar 1; its 2 notes in bars 1 to 2 are heard again"#.to_string())
    );
}

#[test]
fn claudes_start_after_the_clips_end_is_refused_in_words() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert_eq!(
        change_clip(&mut keys, 2, Some(6), None),
        Err("nothing was changed: a clip cannot end at bar 4, before it starts at bar 6; end it at bar 6 or later".to_string())
    );
    assert!(change_clip(&mut keys, 2, Some(6), Some(5)).is_err());
}

#[test]
fn claudes_start_bar_and_end_bar_naming_the_bars_a_clip_already_starts_and_ends_in_keep_its_off_bar_edges() {
    let mut project = four_four_bars_long(BARS);
    let track = project.add_track("Keys");
    let pickup = project.add_clip(Clip::midi(FOUR_BARS, vec![quarter_note(C4, 0)]).named("Pickup"));
    let off_the_bar_line = BAR_9 + BAR / 4;
    project.place_clip(track, pickup, off_the_bar_line);
    let mut keys = Keys { session: Session::new(project), track, verse: pickup, chorus: pickup };

    let kept = change_clip(&mut keys, 10, Some(9), Some(13));
    assert!(kept.clone().unwrap_err().contains("already plays"), "{kept:?}");

    change_clip(&mut keys, 10, Some(9), Some(11)).unwrap();

    assert_eq!(placed(keys.session.project(), track), vec![(pickup, off_the_bar_line, BAR_11 + BAR - off_the_bar_line)]);
}

#[test]
fn claudes_resize_moving_both_edges_past_the_old_end_counts_only_the_notes_that_change() {
    let mut keys = verse_then_a_gap_then_chorus();
    change_clip(&mut keys, 1, None, Some(2)).unwrap();

    let card = change_clip(&mut keys, 1, Some(4), Some(5)).unwrap();

    assert_eq!(
        card,
        "Trimmed \"Verse\" on \"Keys\" to start at bar 4; its 2 notes in bars 1 to 2 are hidden, not deleted\n\
         Lengthened \"Verse\" on \"Keys\" to bars 4 to 5; its 1 note in bars 4 to 5 is heard again"
    );
}

#[test]
fn a_looped_clip_whose_start_moves_keeps_where_its_loop_ends() {
    let mut project = four_four_bars_long(BARS);
    let track = project.add_track("Keys");
    let riff = project.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0)]).named("Riff"));
    project.place(track, ClipPlacement::at(riff, BAR_3).looping_over(FOUR_BARS));
    let mut session = Session::new(project);

    resize_to(&mut session, riff, BAR, BAR_5).unwrap();

    let moved = session.project().tracks()[0].placements[0];
    assert_eq!((moved.start_tick, moved.start_tick + moved.loop_ticks), (BAR, BAR_3 + FOUR_BARS));
}
