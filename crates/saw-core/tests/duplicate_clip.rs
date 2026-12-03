mod common;

use common::{assert_as_before_but_the_id_counter, four_four_bars_long, heard_from, newest_set_aside, open_proposal_on, placed, quarter_note, ticks_heard_from, BAR, C4, E4, G4, QUARTER};
use saw_core::{Clip, ClipChange, ClipId, Command, HandStep, NoteRef, Project, Session, TrackId, WhySetAside};

const BARS: u32 = 16;
const FOUR_BARS: u64 = 4 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_9: u64 = 8 * BAR;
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
    let verse_notes = vec![quarter_note(C4, 0), quarter_note(E4, BAR), quarter_note(G4, 3 * BAR)];
    let verse = project.add_clip(Clip::midi(FOUR_BARS, verse_notes).named("Verse"));
    let chorus = project.add_clip(Clip::midi(FOUR_BARS, vec![quarter_note(C4, 0), quarter_note(G4, 3 * BAR)]).named("Chorus"));
    project.place_clip(track, verse, 0);
    project.place_clip(track, chorus, chorus_start);
    Keys { session: Session::new(project), track, verse, chorus }
}

fn verse_then_a_gap_then_chorus() -> Keys {
    verse_then_chorus_at(BAR_9)
}

fn duplicate(session: &mut Session, clip: ClipId, start_tick: u64) -> Result<(), String> {
    session
        .edit(vec![Command::DuplicateClip { clip, start_tick, to_track: None }])
        .map(|notes| assert_eq!(notes, vec![], "a duplicate reports no notes to select"))
        .map_err(|refusal| refusal.to_string())
}

fn copy_at(p: &Project, track: TrackId, start_tick: u64, original: ClipId) -> ClipId {
    let (copy, _, _) = *placed(p, track)
        .iter()
        .find(|(clip, start, _)| *start == start_tick && *clip != original)
        .expect("the copy is placed there");
    copy
}

fn notes_of(p: &Project, clip: ClipId) -> Vec<(u8, u64, u64)> {
    let clip = p.clip(clip).expect("the clip is in the list");
    clip.notes().iter().map(|(_, note)| (note.pitch, note.start_tick, note.duration_ticks)).collect()
}

fn change_clip(keys: &mut Keys, bar: u32, to_bar: Option<u32>) -> Result<String, String> {
    keys.session
        .change_clip(ClipChange::Duplicate { track: "Keys", bar, to_bar, to_track: None })
        .map(|made| made.changes.join("\n"))
        .map_err(|refusal| refusal.to_string())
}

#[test]
fn a_duplicate_is_a_new_clip_with_the_same_name_length_and_notes_placed_where_asked() {
    let mut keys = verse_then_a_gap_then_chorus();

    duplicate(&mut keys.session, keys.verse, BAR_5).unwrap();

    let p = keys.session.project();
    let copy = copy_at(p, keys.track, BAR_5, keys.verse);
    assert_ne!(copy, keys.verse);
    assert_eq!(placed(p, keys.track), vec![(keys.verse, 0, FOUR_BARS), (copy, BAR_5, FOUR_BARS), (keys.chorus, BAR_9, FOUR_BARS)]);
    assert_eq!(p.clip(copy).unwrap().name(), "Verse");
    assert_eq!(notes_of(p, copy), notes_of(p, keys.verse));
    assert_eq!(ticks_heard_from(p, copy), vec![BAR_5, BAR_5 + BAR, BAR_5 + 3 * BAR]);
}

#[test]
fn editing_the_copy_leaves_the_original_unchanged() {
    let mut keys = verse_then_a_gap_then_chorus();
    duplicate(&mut keys.session, keys.verse, BAR_5).unwrap();
    let original_before = notes_of(keys.session.project(), keys.verse);
    let copy = copy_at(keys.session.project(), keys.track, BAR_5, keys.verse);
    let copied: Vec<NoteRef> = heard_from(keys.session.project(), copy).iter().map(|(note, _)| *note).collect();

    keys.session.edit(vec![Command::MoveNotes { notes: copied.clone(), delta_ticks: QUARTER as i64, delta_pitch: 2 }]).unwrap();
    keys.session.edit(vec![Command::DeleteNotes { notes: vec![copied[0]] }]).unwrap();
    keys.session.edit(vec![Command::RenameClip { clip: copy, name: "Verse 2".into() }]).unwrap();

    let p = keys.session.project();
    assert_eq!(notes_of(p, keys.verse), original_before);
    assert_eq!(p.clip(keys.verse).unwrap().name(), "Verse");
    assert_eq!(ticks_heard_from(p, keys.verse), vec![0, BAR, 3 * BAR]);
    assert_eq!(ticks_heard_from(p, copy), vec![BAR_5 + BAR + QUARTER, BAR_5 + 3 * BAR + QUARTER]);
}

#[test]
fn editing_the_original_leaves_the_copy_unchanged() {
    let mut keys = verse_then_a_gap_then_chorus();
    duplicate(&mut keys.session, keys.verse, BAR_5).unwrap();
    let copy = copy_at(keys.session.project(), keys.track, BAR_5, keys.verse);
    let copy_before = notes_of(keys.session.project(), copy);
    let originals: Vec<NoteRef> = heard_from(keys.session.project(), keys.verse).iter().map(|(note, _)| *note).collect();

    keys.session.edit(vec![Command::DeleteNotes { notes: originals }]).unwrap();

    assert_eq!(notes_of(keys.session.project(), copy), copy_before);
}

#[test]
fn a_duplicate_over_the_next_clips_start_trims_it_and_undo_is_exact() {
    let mut keys = verse_then_chorus_at(BAR_7);
    let before = keys.session.project().clone();
    let chorus_heard_after_bar_9: Vec<(NoteRef, u64)> =
        heard_from(&before, keys.chorus).into_iter().filter(|(_, tick)| *tick >= BAR_9).collect();

    duplicate(&mut keys.session, keys.verse, BAR_5).unwrap();

    let p = keys.session.project();
    let copy = copy_at(p, keys.track, BAR_5, keys.verse);
    assert_eq!(placed(p, keys.track), vec![(keys.verse, 0, FOUR_BARS), (copy, BAR_5, FOUR_BARS), (keys.chorus, BAR_9, 2 * BAR)]);
    assert_eq!(heard_from(p, keys.chorus), chorus_heard_after_bar_9);
    assert_eq!(p.clip(keys.chorus).unwrap().notes().len(), 2, "the trimmed-off note is hidden, not deleted");

    keys.session.undo().unwrap();
    assert_as_before_but_the_id_counter(keys.session.project(), &before);

    keys.session.redo().unwrap();
    assert_eq!(placed(keys.session.project(), keys.track)[1], (copy, BAR_5, FOUR_BARS));
    assert_eq!(placed(keys.session.project(), keys.track)[2], (keys.chorus, BAR_9, 2 * BAR));
}

#[test]
fn a_duplicate_over_all_of_the_original_takes_it_out_and_the_copy_plays_its_notes() {
    let mut keys = verse_then_a_gap_then_chorus();

    duplicate(&mut keys.session, keys.verse, 0).unwrap();

    let p = keys.session.project();
    let copy = copy_at(p, keys.track, 0, keys.verse);
    assert_eq!(placed(p, keys.track), vec![(copy, 0, FOUR_BARS), (keys.chorus, BAR_9, FOUR_BARS)]);
    assert!(p.clip(keys.verse).is_none());
    assert_eq!(ticks_heard_from(p, copy), vec![0, BAR, 3 * BAR]);
}

#[test]
fn a_duplicate_starting_at_or_past_the_project_end_is_refused_and_changes_nothing() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    let refusal = duplicate(&mut keys.session, keys.verse, BAR_17).unwrap_err();

    assert!(refusal.contains("cannot start at bar 17"), "{refusal}");
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn a_duplicate_reaching_past_the_project_end_hides_the_notes_there() {
    let mut keys = verse_then_a_gap_then_chorus();

    duplicate(&mut keys.session, keys.verse, BAR_15).unwrap();

    let copy = copy_at(keys.session.project(), keys.track, BAR_15, keys.verse);
    assert_eq!(ticks_heard_from(keys.session.project(), copy), vec![BAR_15, BAR_15 + BAR]);
    assert_eq!(keys.session.project().clip(copy).unwrap().notes().len(), 3);
}

#[test]
fn duplicating_a_clip_that_is_not_there_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert!(duplicate(&mut keys.session, NOT_A_CLIP, BAR_5).is_err());
}

#[test]
fn the_gate_asks_before_a_duplicate_by_hand_with_a_proposal_open() {
    let mut keys = verse_then_a_gap_then_chorus();
    open_proposal_on(&mut keys.session, "Keys", 3);

    assert!(keys.session.would_set_aside(&HandStep::Edit(vec![Command::DuplicateClip { clip: keys.verse, start_tick: BAR_5, to_track: None }])));
}

#[test]
fn claudes_duplicate_with_no_bar_goes_straight_after_and_its_card_undoes_it() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    let made = keys.session.change_clip(ClipChange::Duplicate { track: "Keys", bar: 2, to_bar: None, to_track: None }).unwrap();

    assert_eq!(made.changes, vec![r#"Duplicated "Verse" on "Keys" to bars 5 to 8"#]);
    let p = keys.session.project();
    copy_at(p, keys.track, BAR_5, keys.verse);
    assert_eq!(keys.session.undo_step(made.step), Ok(true));
    assert_as_before_but_the_id_counter(keys.session.project(), &before);
}

#[test]
fn claudes_duplicate_to_a_bar_places_the_copy_there_and_says_what_it_cut() {
    let mut keys = verse_then_a_gap_then_chorus();

    let card = change_clip(&mut keys, 1, Some(11)).unwrap();

    assert_eq!(
        card,
        "Duplicated \"Verse\" on \"Keys\" to bars 11 to 14\n\
         It cut \"Chorus\" (bars 9 to 12) to bars 9 to 10; its 1 note in 11 to 12 is hidden, not deleted"
    );
    copy_at(keys.session.project(), keys.track, 10 * BAR, keys.verse);
}

#[test]
fn claudes_duplicate_to_the_bar_the_clip_starts_at_is_refused_and_changes_nothing() {
    let mut keys = verse_then_a_gap_then_chorus();
    let before = keys.session.project().clone();

    assert_eq!(
        change_clip(&mut keys, 2, Some(1)),
        Err("nothing was changed: the clip \"Verse\" on \"Keys\" already starts at bar 1, so a copy there would only replace it; give to_bar another bar, or 0 for straight after it".to_string())
    );
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_duplicate_past_the_end_or_from_bar_zero_is_refused() {
    let mut keys = verse_then_a_gap_then_chorus();

    assert!(change_clip(&mut keys, 1, Some(17)).unwrap_err().contains("cannot start at bar 17"));
    assert_eq!(change_clip(&mut keys, 0, None).unwrap_err(), change_clip(&mut keys, 0, Some(5)).unwrap_err());
    assert!(change_clip(&mut keys, 1, Some(0)).unwrap_err().contains("no bar 0"));
}

#[test]
fn claudes_duplicate_of_the_last_clip_straight_after_at_the_end_is_refused() {
    let mut keys = verse_then_chorus_at(12 * BAR);

    assert!(change_clip(&mut keys, 13, None).unwrap_err().contains("cannot start at bar 17"));
}

#[test]
fn claudes_duplicate_sets_an_open_proposal_aside_as_a_clip_change() {
    let mut keys = verse_then_a_gap_then_chorus();
    let open = open_proposal_on(&mut keys.session, "Keys", 3);

    let made = keys.session.change_clip(ClipChange::Duplicate { track: "Keys", bar: 1, to_bar: None, to_track: None }).unwrap();

    assert_eq!(made.proposal_set_aside, Some(open.id));
    assert_eq!(newest_set_aside(&keys.session), (&open, WhySetAside::ClipChange));
}
