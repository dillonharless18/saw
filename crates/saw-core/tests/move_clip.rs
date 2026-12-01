mod common;

use common::{four_four, placed, BAR, C4, E4, G4, QUARTER};
use saw_core::{Clip, ClipChange, ClipId, Command, HandStep, Note, NoteRef, NotesWrite, Project, Session, TrackId, WhySetAside};

const BARS: u32 = 16;
const FOUR_BARS: u64 = 4 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_9: u64 = 8 * BAR;
const BAR_13: u64 = 12 * BAR;
const BAR_15: u64 = 14 * BAR;
const BAR_17: u64 = 16 * BAR;
const THIRD_BAR_OF_THE_CLIP: u64 = 2 * BAR;
const NOT_A_CLIP: ClipId = ClipId(99);

struct Keys {
    session: Session,
    track: TrackId,
    verse: ClipId,
    chorus: ClipId,
}

fn note(pitch: u8, start_tick: u64) -> Note {
    Note::new(pitch, start_tick, QUARTER, 100)
}

fn verse_then_a_gap_then_chorus() -> Keys {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Keys");
    let verse = project.add_clip(Clip::midi(FOUR_BARS, vec![note(C4, 0)]).named("Verse"));
    let chorus_notes = vec![note(C4, 0), note(E4, QUARTER), note(G4, THIRD_BAR_OF_THE_CLIP)];
    let chorus = project.add_clip(Clip::midi(FOUR_BARS, chorus_notes).named("Chorus"));
    project.place_clip(track, verse, 0);
    project.place_clip(track, chorus, BAR_9);
    Keys { session: Session::new(project), track, verse, chorus }
}

fn move_clip(session: &mut Session, clip: ClipId, start_tick: u64) -> Result<(), String> {
    session
        .edit(vec![Command::MoveClip { clip, start_tick }])
        .map(|notes| assert_eq!(notes, vec![], "a move reports no notes to select"))
        .map_err(|refusal| refusal.to_string())
}

fn heard_from(p: &Project, clip: ClipId) -> Vec<(NoteRef, u64)> {
    p.timeline_notes().iter().filter(|n| n.id.clip == clip).map(|n| (n.id, n.start_tick)).collect()
}

fn placements_as_stored(p: &Project, track: TrackId) -> Vec<(ClipId, u64)> {
    let track = p.tracks().iter().find(|t| t.id == track).expect("the track is there");
    track.placements.iter().map(|placed| (placed.clip, placed.start_tick)).collect()
}

fn change_clip(keys: &mut Keys, bar: u32, to_bar: u32) -> Result<String, String> {
    keys.session
        .change_clip(ClipChange::Move { track: "Keys", bar, to_bar })
        .map(|made| made.changes.join("\n"))
        .map_err(|refusal| refusal.to_string())
}

fn open_proposal(keys: &mut Keys) -> saw_core::Proposal {
    keys.session.write_notes(NotesWrite::new("Keys", 3, 3, "3.1.000 C3 1/4 v100")).unwrap().clone()
}

#[test]
fn a_move_by_hand_puts_the_clip_at_its_new_start_as_one_step() {
    let mut keys = verse_then_a_gap_then_chorus();

    move_clip(&mut keys.session, keys.chorus, BAR_5).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track), vec![(keys.verse, 0, FOUR_BARS), (keys.chorus, BAR_5, FOUR_BARS)]);
    assert_eq!(keys.session.done_step_ids().len(), 1);
}

#[test]
fn undo_restores_the_clip_where_it_was_and_redo_moves_it_again() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();
    move_clip(&mut keys.session, keys.chorus, BAR_5).unwrap();
    let moved = keys.session.project().clone();

    keys.session.undo().unwrap();

    assert_eq!(keys.session.project(), &before);

    keys.session.redo().unwrap();

    assert_eq!(keys.session.project(), &moved);
}

#[test]
fn the_notes_keep_their_refs_and_are_heard_at_the_new_bars() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = heard_from(keys.session.project(), keys.chorus);

    move_clip(&mut keys.session, keys.chorus, BAR_5).unwrap();

    let after = heard_from(keys.session.project(), keys.chorus);
    let refs = |heard: &[(NoteRef, u64)]| heard.iter().map(|(r, _)| *r).collect::<Vec<_>>();
    assert_eq!(refs(&after), refs(&before));
    let shifted: Vec<(NoteRef, u64)> = before.iter().map(|(r, tick)| (*r, tick - BAR_9 + BAR_5)).collect();
    assert_eq!(after, shifted);
}

#[test]
fn a_move_to_where_the_clip_already_starts_is_no_undo_step() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    move_clip(&mut keys.session, keys.chorus, BAR_9).unwrap();

    assert_eq!(keys.session.project(), &before);
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn the_track_keeps_its_placements_in_the_order_they_start() {
    let mut keys = verse_then_a_gap_then_chorus();

    move_clip(&mut keys.session, keys.verse, BAR_13).unwrap();

    assert_eq!(placements_as_stored(keys.session.project(), keys.track), vec![(keys.chorus, BAR_9), (keys.verse, BAR_13)]);
}

#[test]
fn a_move_onto_another_clip_is_refused_in_words_and_changes_nothing() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    assert_eq!(
        move_clip(&mut keys.session, keys.chorus, 2 * BAR),
        Err("the clip \"Chorus\" on \"Keys\" cannot move to bars 3 to 6: it would land on the clip \"Verse\" (bars 1 to 4). \
             Move it into bars the track has no clip in."
            .to_string())
    );
    assert_eq!(keys.session.project(), &before);
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn a_move_onto_two_clips_names_both() {
    let keys = verse_then_a_gap_then_chorus();
    let mut project = keys.session.project().clone();
    let fill = project.add_clip(Clip::midi(BAR, Vec::new()).named("Fill"));
    project.place_clip(keys.track, fill, BAR_5 + BAR);
    let mut session = Session::new(project);

    assert_eq!(
        move_clip(&mut session, keys.chorus, 3 * BAR),
        Err("the clip \"Chorus\" on \"Keys\" cannot move to bars 4 to 7: it would land on the clips \"Verse\" (bars 1 to 4) \
             and \"Fill\" (bar 6). Move it into bars the track has no clip in."
            .to_string())
    );
}

#[test]
fn a_move_to_start_at_or_past_the_project_end_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert_eq!(
        move_clip(&mut keys.session, keys.chorus, BAR_17),
        Err("the project is 16 bars long, so a clip cannot start at bar 17; start it at bar 16 or earlier".to_string())
    );
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn a_move_that_reaches_past_the_project_end_hides_the_notes_there() {
    let mut keys = verse_then_a_gap_then_chorus();

    move_clip(&mut keys.session, keys.chorus, BAR_15).unwrap();

    let heard: Vec<u64> = heard_from(keys.session.project(), keys.chorus).iter().map(|(_, tick)| *tick).collect();
    assert_eq!(heard, vec![BAR_15, BAR_15 + QUARTER], "the note in the clip's third bar lies past bar 16");
    assert_eq!(keys.session.project().clip(keys.chorus).expect("the clip is there").notes().len(), 3, "and is kept");
}

#[test]
fn moving_a_clip_that_is_not_there_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert_eq!(move_clip(&mut keys.session, NOT_A_CLIP, BAR_5), Err("there is no clip 99".to_string()));
}

#[test]
fn the_gate_asks_before_a_move_by_hand_with_a_proposal_open() {
    let mut keys = verse_then_a_gap_then_chorus();
    open_proposal(&mut keys);

    assert!(keys.session.would_set_aside(&HandStep::Edit(vec![Command::MoveClip { clip: keys.chorus, start_tick: BAR_5 }])));
}

#[test]
fn claudes_move_names_the_clip_its_track_and_its_bars_before_and_after_and_its_card_undoes_it() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    let made = keys.session.change_clip(ClipChange::Move { track: "Keys", bar: 10, to_bar: 5 }).unwrap();

    assert_eq!(made.changes, vec!["Moved \"Chorus\" on \"Keys\" from bars 9 to 12 to bars 5 to 8".to_string()]);
    assert_eq!(placed(keys.session.project(), keys.track)[1], (keys.chorus, BAR_5, FOUR_BARS));
    assert_eq!(keys.session.undo_step(made.step), Ok(true));
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_move_to_where_the_clip_already_starts_is_refused_and_leaves_a_proposal_open() {
    let mut keys = verse_then_a_gap_then_chorus();
    let open = open_proposal(&mut keys);

    assert_eq!(
        change_clip(&mut keys, 12, 9),
        Err("nothing was changed: the clip \"Chorus\" on \"Keys\" already starts at bar 9".to_string())
    );
    assert_eq!(keys.session.proposal().map(|p| p.id), Some(open.id));
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn claudes_move_onto_another_clip_is_refused_in_words() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert_eq!(
        change_clip(&mut keys, 9, 2),
        Err("nothing was changed: the clip \"Chorus\" on \"Keys\" cannot move to bars 2 to 5: it would land on the clip \"Verse\" (bars 1 to 4). \
             Move it into bars the track has no clip in."
            .to_string())
    );
}

#[test]
fn claudes_move_past_the_end_or_to_bar_zero_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert_eq!(change_clip(&mut keys, 9, 17), Err("nothing was changed: the project is 16 bars long, so a clip cannot start at bar 17; start it at bar 16 or earlier".to_string()));
    assert_eq!(change_clip(&mut keys, 9, 0), Err("nothing was changed: bars count from 1, so there is no bar 0".to_string()));
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn claudes_move_of_a_one_bar_clip_names_its_bars_singly() {
    let mut keys = verse_then_a_gap_then_chorus();
    keys.session.edit(vec![Command::SplitClip { clip: keys.chorus, bar: 12 }]).unwrap();

    assert_eq!(change_clip(&mut keys, 12, 14), Ok("Moved \"Chorus\" on \"Keys\" from bar 12 to bar 14".to_string()));
}

#[test]
fn claudes_move_keeps_a_clip_off_the_bar_line_off_it_by_as_much() {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).unwrap();
    let track = project.add_track("Keys");
    let clip = project.add_clip(Clip::midi(BAR, Vec::new()).named("Pickup"));
    project.place_clip(track, clip, BAR_9 + QUARTER);
    let mut session = Session::new(project);

    session.change_clip(ClipChange::Move { track: "Keys", bar: 10, to_bar: 5 }).unwrap();

    assert_eq!(placed(session.project(), track), vec![(clip, BAR_5 + QUARTER, BAR)]);
}

#[test]
fn claudes_move_sets_an_open_proposal_aside_as_a_clip_change() {
    let mut keys = verse_then_a_gap_then_chorus();
    let open = open_proposal(&mut keys);

    let made = keys.session.change_clip(ClipChange::Move { track: "Keys", bar: 9, to_bar: 5 }).unwrap();

    assert_eq!(made.proposal_set_aside, Some(open.id));
    let newest = &keys.session.set_aside()[0];
    assert_eq!((&newest.proposal, newest.why), (&open, WhySetAside::ClipChange));
}
