mod common;

use common::{clip_ids_in_list_order, four_four, placed, saved_json, BAR, C4, E4, G4, QUARTER};
use saw_core::{Clip, ClipChange, ClipEdge, ClipId, ClipPlacement, Command, Note, NoteRef, Project, Session, TrackId, Transform, TransformError, TransformTarget};

const BARS: u32 = 16;
const FOUR_BARS: u64 = 4 * BAR;
const EIGHT_BARS: u64 = 8 * BAR;
const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_6: u64 = 5 * BAR;
const BAR_9: u64 = 8 * BAR;
const BAR_10: u64 = 9 * BAR;
const BAR_13: u64 = 12 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_11: u64 = 10 * BAR;
const BAR_16: u64 = 15 * BAR;
const CHORUS_NOTES_IN_BARS_13_TO_16: usize = 3;

struct Keys {
    session: Session,
    track: TrackId,
    intro: ClipId,
    fill: ClipId,
    chorus: ClipId,
}

fn note(pitch: u8, start_tick: u64) -> Note {
    Note::new(pitch, start_tick, QUARTER, 100)
}

fn keys_with(intro: Vec<Note>, fill: Vec<Note>, chorus: Vec<Note>) -> Keys {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Keys");
    let intro = project.add_clip(Clip::midi(FOUR_BARS, intro).named("Intro"));
    let fill = project.add_clip(Clip::midi(BAR, fill).named("Fill"));
    let chorus = project.add_clip(Clip::midi(EIGHT_BARS, chorus).named("Chorus"));
    project.place_clip(track, intro, 0);
    project.place_clip(track, fill, BAR_6);
    project.place_clip(track, chorus, BAR_9);
    Keys { session: Session::new(project), track, intro, fill, chorus }
}

fn intro_fill_and_chorus() -> Keys {
    let intro = vec![note(C4, 0), note(E4, BAR_3)];
    let fill = vec![note(C4, 0), note(G4, QUARTER)];
    let chorus = vec![note(C4, 0), note(E4, BAR), note(G4, 4 * BAR), note(C4, 5 * BAR), note(E4, 7 * BAR)];
    keys_with(intro, fill, chorus)
}

fn move_clip(session: &mut Session, clip: ClipId, start_tick: u64) -> Result<(), String> {
    session.edit(vec![Command::MoveClip { clip, start_tick }]).map(|_| ()).map_err(|refusal| refusal.to_string())
}

fn claude_moves(keys: &mut Keys, bar: u32, to_bar: u32) -> Result<Vec<String>, String> {
    keys.session
        .change_clip(ClipChange::Move { track: "Keys", bar, to_bar })
        .map(|made| made.changes)
        .map_err(|refusal| refusal.to_string())
}

fn heard_from(p: &Project, clip: ClipId) -> Vec<(NoteRef, u64)> {
    p.timeline_notes().iter().filter(|n| n.id.clip == clip).map(|n| (n.id, n.start_tick)).collect()
}

fn refs_of(p: &Project, clip: ClipId) -> Vec<NoteRef> {
    let held = p.clip(clip).expect("the clip is there");
    held.notes().iter().map(|(note, _)| NoteRef { clip, note: *note }).collect()
}

fn lengthened(p: &Project, clip: ClipId, length_ticks: u64) -> Command {
    Command::RestoreExtent { bars: p.length_bars(), loop_range: p.loop_range(), clip_lengths: vec![(clip, length_ticks)] }
}

#[test]
fn a_move_over_the_end_of_another_clip_shortens_it_and_hides_the_notes_it_covers() {
    let mut keys = intro_fill_and_chorus();
    let chorus_refs = refs_of(keys.session.project(), keys.chorus);

    move_clip(&mut keys.session, keys.intro, BAR_13).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track), vec![(keys.fill, BAR_6, BAR), (keys.chorus, BAR_9, FOUR_BARS), (keys.intro, BAR_13, FOUR_BARS)]);
    assert_eq!(refs_of(p, keys.chorus), chorus_refs, "the covered notes are kept in the clip");
    let heard: Vec<u64> = heard_from(p, keys.chorus).iter().map(|(_, tick)| *tick).collect();
    assert_eq!(heard, vec![BAR_9, BAR_10], "the notes in bars 13 to 16 are hidden");
    assert_eq!(heard_from(p, keys.intro).first().map(|(_, tick)| *tick), Some(BAR_13));
}

#[test]
fn a_move_over_all_of_another_clip_takes_it_out_with_its_notes() {
    let mut keys = intro_fill_and_chorus();

    move_clip(&mut keys.session, keys.intro, BAR_5).unwrap();

    let p = keys.session.project();
    assert_eq!(p.clip(keys.fill), None);
    assert_eq!(placed(p, keys.track), vec![(keys.intro, BAR_5, FOUR_BARS), (keys.chorus, BAR_9, EIGHT_BARS)]);
    assert!(heard_from(p, keys.fill).is_empty());
}

#[test]
fn one_move_can_shorten_one_clip_and_take_out_another() {
    let mut keys = intro_fill_and_chorus();

    move_clip(&mut keys.session, keys.chorus, BAR_3).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track), vec![(keys.intro, 0, 2 * BAR), (keys.chorus, BAR_3, EIGHT_BARS)]);
    assert_eq!(p.clip(keys.fill), None);
    assert_eq!(keys.session.done_step_ids().len(), 1, "the whole gesture is one step");
}

#[test]
fn one_undo_restores_every_clip_it_touched_exactly_ids_included_and_redo_cuts_again() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();
    move_clip(&mut keys.session, keys.chorus, BAR_3).unwrap();
    let cut = keys.session.project().clone();

    keys.session.undo().unwrap();

    assert_eq!(keys.session.project(), &before);
    assert_eq!(refs_of(keys.session.project(), keys.fill), refs_of(&before, keys.fill));

    keys.session.redo().unwrap();

    assert_eq!(keys.session.project(), &cut);
}

#[test]
fn a_cut_clip_lengthened_again_plays_its_hidden_notes_again() {
    let mut keys = intro_fill_and_chorus();
    let before = heard_from(keys.session.project(), keys.chorus);
    move_clip(&mut keys.session, keys.intro, BAR_13).unwrap();
    move_clip(&mut keys.session, keys.intro, 0).unwrap();
    let lengthen = lengthened(keys.session.project(), keys.chorus, EIGHT_BARS);

    keys.session.edit(vec![lengthen]).unwrap();

    assert_eq!(heard_from(keys.session.project(), keys.chorus), before);
}

#[test]
fn a_move_that_touches_another_clip_cuts_nothing() {
    let mut keys = intro_fill_and_chorus();

    move_clip(&mut keys.session, keys.fill, BAR_5).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[0], (keys.intro, 0, FOUR_BARS));
}

#[test]
fn a_clip_another_track_also_plays_loses_only_the_placement_covered() {
    let keys = intro_fill_and_chorus();
    let mut project = keys.session.project().clone();
    let other = project.add_track("Pads");
    project.place_clip(other, keys.fill, BAR_6);
    let mut session = Session::new(project);
    let before = session.project().clone();

    move_clip(&mut session, keys.intro, BAR_5).unwrap();

    assert_eq!(placed(session.project(), other), vec![(keys.fill, BAR_6, BAR)]);
    assert_eq!(placed(session.project(), keys.track)[0], (keys.intro, BAR_5, FOUR_BARS));
    session.undo().unwrap();
    assert_eq!(session.project(), &before);
}

#[test]
fn claudes_card_says_what_was_cut_and_what_was_hidden() {
    let mut keys = intro_fill_and_chorus();

    assert_eq!(
        claude_moves(&mut keys, 1, 13),
        Ok(vec![
            "Moved \"Intro\" on \"Keys\" from bars 1 to 4 to bars 13 to 16".to_string(),
            format!("It cut \"Chorus\" (bars 9 to 16) to bars 9 to 12; its {CHORUS_NOTES_IN_BARS_13_TO_16} notes in 13 to 16 are hidden, not deleted"),
        ])
    );
}

#[test]
fn claudes_card_says_what_was_taken_out_with_its_notes() {
    let mut keys = intro_fill_and_chorus();

    assert_eq!(
        claude_moves(&mut keys, 1, 5),
        Ok(vec![
            "Moved \"Intro\" on \"Keys\" from bars 1 to 4 to bars 5 to 8".to_string(),
            "It took out \"Fill\" (bar 6) with its 2 notes".to_string(),
        ])
    );
}

#[test]
fn claudes_card_has_one_line_per_clip_cut_in_the_order_they_play() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();

    let made = keys.session.change_clip(ClipChange::Move { track: "Keys", bar: 9, to_bar: 3 }).unwrap();

    assert_eq!(
        made.changes,
        vec![
            "Moved \"Chorus\" on \"Keys\" from bars 9 to 16 to bars 3 to 10".to_string(),
            "It cut \"Intro\" (bars 1 to 4) to bars 1 to 2; its 1 note in 3 to 4 is hidden, not deleted".to_string(),
            "It took out \"Fill\" (bar 6) with its 2 notes".to_string(),
        ]
    );
    assert_eq!(keys.session.undo_step(made.step), Ok(true));
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_card_words_a_clip_cut_by_one_bar_or_with_no_notes_there_and_one_taken_out_with_one_note_or_none() {
    let mut keys = keys_with(Vec::new(), vec![note(C4, 0)], vec![note(C4, 0)]);

    assert_eq!(
        claude_moves(&mut keys, 9, 4),
        Ok(vec![
            "Moved \"Chorus\" on \"Keys\" from bars 9 to 16 to bars 4 to 11".to_string(),
            "It cut \"Intro\" (bars 1 to 4) to bars 1 to 3; it had no notes in bar 4".to_string(),
            "It took out \"Fill\" (bar 6) with its 1 note".to_string(),
        ])
    );

    let mut empty_fill = keys_with(Vec::new(), Vec::new(), Vec::new());
    assert_eq!(
        claude_moves(&mut empty_fill, 1, 5).map(|lines| lines[1].clone()),
        Ok("It took out \"Fill\" (bar 6), which had no notes".to_string())
    );
}

#[test]
fn claudes_card_counts_only_the_notes_the_cut_hides_not_those_hidden_before() {
    let already_past_its_end = note(G4, EIGHT_BARS + QUARTER);
    let chorus = vec![note(C4, 0), note(G4, 4 * BAR), note(C4, 5 * BAR), note(E4, 7 * BAR), already_past_its_end];
    let mut keys = keys_with(Vec::new(), Vec::new(), chorus);

    assert_eq!(
        claude_moves(&mut keys, 1, 13).map(|lines| lines[1].clone()),
        Ok(format!("It cut \"Chorus\" (bars 9 to 16) to bars 9 to 12; its {CHORUS_NOTES_IN_BARS_13_TO_16} notes in 13 to 16 are hidden, not deleted"))
    );
}

const PAD_BARS: u32 = 20;
const SIXTEEN_BARS: u64 = 16 * BAR;
const BAR_14: u64 = 13 * BAR;
const BAR_15: u64 = 14 * BAR;
const BAR_17: u64 = 16 * BAR;

struct Pad {
    session: Session,
    track: TrackId,
    pad: ClipId,
    lead: ClipId,
}

fn pad_and_lead(pad_length: u64, lead_length: u64) -> Pad {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: PAD_BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Keys");
    let pad_notes = vec![note(C4, 0), note(E4, BAR_9), note(G4, BAR_11), note(C4, BAR_13), note(E4, BAR_15 + QUARTER)];
    let pad = project.add_clip(Clip::midi(pad_length, pad_notes.into_iter().filter(|n| n.start_tick < pad_length).collect()).named("Pad"));
    let lead = project.add_clip(Clip::midi(lead_length, vec![note(G4, 0)]).named("Lead"));
    project.place_clip(track, pad, 0);
    project.place_clip(track, lead, BAR_17);
    Pad { session: Session::new(project), track, pad, lead }
}

fn sixteen_bars_of_pad() -> Pad {
    pad_and_lead(SIXTEEN_BARS, FOUR_BARS)
}

fn part_after(p: &Project, track: TrackId) -> ClipId {
    placed(p, track)[2].0
}

fn notes_held(p: &Project, clip: ClipId) -> Vec<u64> {
    p.clip(clip).expect("the clip is there").notes().iter().map(|(_, n)| n.start_tick).collect()
}

#[test]
fn a_clip_moved_into_the_middle_of_another_leaves_three_clips_the_part_after_a_new_one_from_the_moved_clips_end() {
    let mut pad = sixteen_bars_of_pad();
    let pad_refs = refs_of(pad.session.project(), pad.pad);

    move_clip(&mut pad.session, pad.lead, BAR_9).unwrap();

    let p = pad.session.project();
    let after = part_after(p, pad.track);
    assert_eq!(placed(p, pad.track), vec![(pad.pad, 0, EIGHT_BARS), (pad.lead, BAR_9, FOUR_BARS), (after, BAR_13, FOUR_BARS)]);
    assert!(after != pad.pad && after != pad.lead, "the part after is a clip of its own");
    assert_eq!(p.clip(after).map(Clip::name), Some("Pad"));
    assert_eq!(refs_of(p, pad.pad), pad_refs[..3].to_vec(), "the part before keeps its notes up to the moved clip's end, under their ids");
    assert_eq!(notes_held(p, pad.pad), vec![0, BAR_9, BAR_11]);
    assert_eq!(notes_held(p, after), vec![0, 2 * BAR + QUARTER], "the part after holds the notes from bar 13 on");
    let heard_of_pad: Vec<u64> = heard_from(p, pad.pad).iter().map(|(_, tick)| *tick).collect();
    assert_eq!(heard_of_pad, vec![0], "the notes the moved clip covers are hidden");
    let heard_after: Vec<u64> = heard_from(p, after).iter().map(|(_, tick)| *tick).collect();
    assert_eq!(heard_after, vec![BAR_13, BAR_15 + QUARTER], "the notes after the moved clip are heard where they were");
    assert_eq!(pad.session.done_step_ids().len(), 1, "the whole gesture is one step");
}

#[test]
fn the_part_after_is_independent_of_the_part_before() {
    let mut pad = sixteen_bars_of_pad();
    move_clip(&mut pad.session, pad.lead, BAR_9).unwrap();
    let after = part_after(pad.session.project(), pad.track);
    let before = pad.session.project().clip(pad.pad).cloned();

    pad.session
        .edit(vec![
            Command::AddNote { track: pad.track, pitch: G4, start_tick: BAR_14, duration_ticks: QUARTER, velocity: 90 },
            Command::RenameClip { clip: after, name: "Pad end".to_string() },
        ])
        .unwrap();

    let p = pad.session.project();
    assert_eq!(p.clip(pad.pad).cloned(), before);
    assert_eq!(notes_held(p, after), vec![0, 2 * BAR + QUARTER, BAR]);
}

#[test]
fn one_undo_restores_the_clip_split_exactly_ids_included_and_redo_gives_the_part_after_the_same_id() {
    let mut pad = sixteen_bars_of_pad();
    let before = pad.session.project().clone();
    move_clip(&mut pad.session, pad.lead, BAR_9).unwrap();
    let split = pad.session.project().clone();
    let after = part_after(&split, pad.track);

    pad.session.undo().unwrap();

    let p = pad.session.project();
    assert_eq!(p.tracks(), before.tracks());
    assert_eq!(p.clip(pad.pad), before.clip(pad.pad));
    assert_eq!(p.clip(pad.lead), before.clip(pad.lead));
    assert_eq!(p.clip(after), None);
    assert_eq!(clip_ids_in_list_order(p), vec![pad.pad, pad.lead]);
    assert_eq!(refs_of(p, pad.pad), refs_of(&before, pad.pad));

    pad.session.redo().unwrap();

    assert_eq!(pad.session.project(), &split);
}

#[test]
fn the_part_after_is_listed_right_after_the_part_before() {
    let mut pad = sixteen_bars_of_pad();

    move_clip(&mut pad.session, pad.lead, BAR_9).unwrap();

    let p = pad.session.project();
    assert_eq!(clip_ids_in_list_order(p), vec![pad.pad, part_after(p, pad.track), pad.lead]);
}

#[test]
fn a_move_into_another_clip_with_no_ids_left_is_refused_and_changes_nothing() {
    let pad = sixteen_bars_of_pad();
    let mut file = saved_json(pad.session.project());
    file["next_id"] = serde_json::json!(1u32 << 31);
    let mut session = Session::new(Project::from_file_text(&file.to_string()).expect("the file opens"));
    let before = session.project().clone();

    assert_eq!(
        move_clip(&mut session, pad.lead, BAR_9),
        Err("there are no ids left to number it with: the clip has numbered as many notes as it can, or the project as many tracks and clips".to_string())
    );
    assert_eq!(session.project(), &before);
}

#[test]
fn claudes_card_says_which_clip_was_split_and_into_which_bars() {
    let mut pad = sixteen_bars_of_pad();
    let before = pad.session.project().clone();

    let made = pad.session.change_clip(ClipChange::Move { track: "Keys", bar: 17, to_bar: 9 }).unwrap();

    assert_eq!(
        made.changes,
        vec![
            "Moved \"Lead\" on \"Keys\" from bars 17 to 20 to bars 9 to 12".to_string(),
            "It split \"Pad\" (bars 1 to 16) into bars 1 to 8 and 13 to 16".to_string(),
        ]
    );
    assert_eq!(pad.session.undo_step(made.step), Ok(true));
    assert_eq!(pad.session.project().tracks(), before.tracks());
}

#[test]
fn claudes_card_names_a_one_bar_part_as_a_bar() {
    let mut pad = pad_and_lead(3 * BAR, BAR);

    assert_eq!(
        pad.session.change_clip(ClipChange::Move { track: "Keys", bar: 17, to_bar: 2 }).map(|made| made.changes[1].clone()),
        Ok("It split \"Pad\" (bars 1 to 3) into bar 1 and bar 3".to_string())
    );
}

const SIX_BARS: u64 = 6 * BAR;
const TWO_BARS: u64 = 2 * BAR;

fn placement_of(p: &Project, clip: ClipId) -> ClipPlacement {
    p.tracks().iter().flat_map(|t| &t.placements).find(|placed| placed.clip == clip).copied().expect("the clip is placed")
}

fn ticks_heard_from(p: &Project, clip: ClipId) -> Vec<u64> {
    heard_from(p, clip).iter().map(|(_, tick)| *tick).collect()
}

fn heard_from_on(before: &[(NoteRef, u64)], ticks: std::ops::Range<u64>) -> Vec<(NoteRef, u64)> {
    before.iter().filter(|(_, tick)| ticks.contains(tick)).copied().collect()
}

fn chorus_trimmed_to_bar_11() -> Keys {
    let mut keys = intro_fill_and_chorus();
    move_clip(&mut keys.session, keys.intro, BAR_7).unwrap();
    keys
}

fn heard_note_at(p: &Project, clip: ClipId, tick: u64) -> NoteRef {
    heard_from(p, clip).into_iter().find(|(_, at)| *at == tick).map(|(note, _)| note).expect("a note is heard there")
}

#[test]
fn a_move_over_the_start_of_another_clip_trims_it_and_its_notes_still_sound_where_they_did() {
    let mut keys = intro_fill_and_chorus();
    let chorus_refs = refs_of(keys.session.project(), keys.chorus);
    let heard_before = heard_from(keys.session.project(), keys.chorus);

    move_clip(&mut keys.session, keys.intro, BAR_7).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track), vec![(keys.fill, BAR_6, BAR), (keys.intro, BAR_7, FOUR_BARS), (keys.chorus, BAR_11, SIX_BARS)]);
    assert_eq!(placement_of(p, keys.chorus).offset_ticks, TWO_BARS, "the chorus now plays from its third bar");
    assert_eq!(refs_of(p, keys.chorus), chorus_refs, "the covered notes are kept in the clip, every note under its id");
    assert_eq!(heard_from(p, keys.chorus), heard_from_on(&heard_before, BAR_11..BAR_17), "the notes from bar 11 on sound at the same ticks");
    assert_eq!(keys.session.done_step_ids().len(), 1, "the whole gesture is one step");
}

#[test]
fn a_move_starting_where_another_clip_starts_and_ending_inside_it_trims_it() {
    let mut keys = intro_fill_and_chorus();
    let heard_before = heard_from(keys.session.project(), keys.chorus);

    move_clip(&mut keys.session, keys.fill, BAR_9).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track)[1..], [(keys.fill, BAR_9, BAR), (keys.chorus, BAR_10, EIGHT_BARS - BAR)]);
    assert_eq!(heard_from(p, keys.chorus), heard_from_on(&heard_before, BAR_10..BAR_17));
}

#[test]
fn one_undo_restores_a_trimmed_clip_exactly_and_redo_trims_it_again() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();
    move_clip(&mut keys.session, keys.intro, BAR_7).unwrap();
    let trimmed = keys.session.project().clone();

    keys.session.undo().unwrap();

    assert_eq!(keys.session.project(), &before);
    assert_eq!(placement_of(keys.session.project(), keys.chorus).offset_ticks, 0);

    keys.session.redo().unwrap();

    assert_eq!(keys.session.project(), &trimmed);
}

#[test]
fn a_note_added_moved_resized_quantised_and_deleted_in_a_trimmed_clip_sounds_where_it_is_put_and_each_undoes() {
    let mut keys = chorus_trimmed_to_bar_11();
    let off_the_grid = BAR_11 + QUARTER + 7;
    let mut heard_before_each_edit = vec![keys.session.project().timeline_notes()];

    let added = keys.session.edit(vec![Command::AddNote { track: keys.track, pitch: G4, start_tick: off_the_grid, duration_ticks: QUARTER, velocity: 90 }]).unwrap();
    assert_eq!(heard_from(keys.session.project(), keys.chorus)[0], (added[0], off_the_grid));
    heard_before_each_edit.push(keys.session.project().timeline_notes());

    keys.session.edit(vec![Command::QuantiseNotes { notes: added.clone(), step_ticks: QUARTER }]).unwrap();
    assert_eq!(heard_from(keys.session.project(), keys.chorus)[0], (added[0], BAR_11 + QUARTER));
    heard_before_each_edit.push(keys.session.project().timeline_notes());

    keys.session.edit(vec![Command::MoveNotes { notes: added.clone(), delta_ticks: -(QUARTER as i64), delta_pitch: 0 }]).unwrap();
    assert_eq!(heard_from(keys.session.project(), keys.chorus)[0], (added[0], BAR_11), "a note can be moved to the trimmed clip's first tick");
    heard_before_each_edit.push(keys.session.project().timeline_notes());

    keys.session.edit(vec![Command::ResizeNotes { notes: added.clone(), delta_ticks: QUARTER as i64 }]).unwrap();
    let resized = keys.session.project().timeline_notes().into_iter().find(|n| n.id == added[0]).expect("the note is heard");
    assert_eq!((resized.start_tick, resized.duration_ticks), (BAR_11, 2 * QUARTER));
    heard_before_each_edit.push(keys.session.project().timeline_notes());

    keys.session.edit(vec![Command::DeleteNotes { notes: added.clone() }]).unwrap();
    assert_eq!(heard_from(keys.session.project(), keys.chorus)[0].1, BAR_13);

    while let Some(heard_before) = heard_before_each_edit.pop() {
        keys.session.undo().unwrap();
        assert_eq!(keys.session.project().timeline_notes(), heard_before);
    }
    assert_eq!(keys.session.project().tracks(), chorus_trimmed_to_bar_11().session.project().tracks());
}

#[test]
fn a_note_added_at_a_trimmed_clips_first_tick_is_held_as_far_into_the_clip_as_it_plays_from() {
    let mut keys = chorus_trimmed_to_bar_11();

    let added = keys.session.edit(vec![Command::AddNote { track: keys.track, pitch: G4, start_tick: BAR_11, duration_ticks: QUARTER, velocity: 90 }]).unwrap();

    let held = keys.session.project().clip(keys.chorus).and_then(|chorus| chorus.notes().iter().find(|(id, _)| *id == added[0].note).map(|(_, n)| n.start_tick));
    assert_eq!(held, Some(TWO_BARS));
}

#[test]
fn claude_may_move_a_note_in_a_trimmed_clip_to_its_first_tick_but_not_into_the_part_trimmed_off() {
    let mut keys = chorus_trimmed_to_bar_11();
    let bar_13 = TransformTarget::Bars { track: "Keys", start_bar: 13, end_bar: 13 };

    assert_eq!(
        keys.session.transform_notes(bar_13, Transform::Move { ticks: -((TWO_BARS + 1) as i64) }).unwrap_err(),
        TransformError::OutOfItsClip { position: "13.1.000".into(), clip: "Chorus".into(), edge: ClipEdge::Start { bar: 11 } }
    );
    assert!(keys.session.transform_notes(bar_13, Transform::Move { ticks: -(TWO_BARS as i64) }).is_ok());
}

#[test]
fn a_note_in_a_trimmed_clip_cannot_be_moved_into_the_part_trimmed_off() {
    let mut keys = chorus_trimmed_to_bar_11();
    let trimmed = keys.session.project().clone();
    let at_bar_13 = heard_note_at(&trimmed, keys.chorus, BAR_13);

    let refused = keys.session.edit(vec![Command::MoveNotes { notes: vec![at_bar_13], delta_ticks: -((TWO_BARS + 1) as i64), delta_pitch: 0 }]);

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(keys.session.project(), &trimmed);
}

#[test]
fn a_trimmed_clip_moved_again_takes_its_notes_with_it() {
    let mut keys = chorus_trimmed_to_bar_11();
    let heard_trimmed = ticks_heard_from(keys.session.project(), keys.chorus);

    move_clip(&mut keys.session, keys.chorus, BAR_13).unwrap();

    let two_bars_later: Vec<u64> = heard_trimmed.iter().map(|tick| tick + TWO_BARS).filter(|tick| *tick < BAR_17).collect();
    assert_eq!(ticks_heard_from(keys.session.project(), keys.chorus), two_bars_later);
    assert_eq!(placement_of(keys.session.project(), keys.chorus).offset_ticks, TWO_BARS);
}

#[test]
fn a_trimmed_clip_trimmed_again_keeps_its_notes_where_they_sound() {
    let mut keys = chorus_trimmed_to_bar_11();
    let heard_trimmed = heard_from(keys.session.project(), keys.chorus);

    move_clip(&mut keys.session, keys.intro, BAR_9).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track)[2], (keys.chorus, BAR_13, FOUR_BARS));
    assert_eq!(placement_of(p, keys.chorus).offset_ticks, FOUR_BARS);
    assert_eq!(heard_from(p, keys.chorus), heard_from_on(&heard_trimmed, BAR_13..BAR_17));
}

#[test]
fn a_trimmed_clip_shortened_by_a_move_over_its_end_keeps_its_notes_where_they_sound() {
    let mut keys = chorus_trimmed_to_bar_11();
    let heard_trimmed = heard_from(keys.session.project(), keys.chorus);

    move_clip(&mut keys.session, keys.fill, BAR_16).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track)[1], (keys.chorus, BAR_11, 5 * BAR));
    assert_eq!(heard_from(p, keys.chorus), heard_from_on(&heard_trimmed, BAR_11..BAR_16));
}

#[test]
fn a_trimmed_clip_split_at_a_bar_or_by_a_move_inside_it_keeps_its_notes_where_they_sound() {
    let mut keys = chorus_trimmed_to_bar_11();
    let heard_trimmed = ticks_heard_from(keys.session.project(), keys.chorus);

    keys.session.edit(vec![Command::SplitClip { clip: keys.chorus, bar: 14 }]).unwrap();

    let p = keys.session.project();
    let part_after = placed(p, keys.track)[3].0;
    assert_eq!(placed(p, keys.track)[2..], [(keys.chorus, BAR_11, 3 * BAR), (part_after, BAR_14, 3 * BAR)]);
    let mut heard: Vec<u64> = [keys.chorus, part_after].iter().flat_map(|clip| ticks_heard_from(p, *clip)).collect();
    heard.sort();
    assert_eq!(heard, heard_trimmed);

    let mut moved_inside = chorus_trimmed_to_bar_11();
    move_clip(&mut moved_inside.session, moved_inside.fill, BAR_15).unwrap();

    let p = moved_inside.session.project();
    let part_after = placed(p, moved_inside.track)[3].0;
    assert_eq!(placed(p, moved_inside.track)[1..], [(moved_inside.chorus, BAR_11, FOUR_BARS), (moved_inside.fill, BAR_15, BAR), (part_after, BAR_16, BAR)]);
    let mut heard: Vec<u64> = [moved_inside.chorus, part_after].iter().flat_map(|clip| ticks_heard_from(p, *clip)).collect();
    heard.sort();
    let not_under_the_fill: Vec<u64> = heard_trimmed.into_iter().filter(|tick| !(BAR_15..BAR_16).contains(tick)).collect();
    assert_eq!(heard, not_under_the_fill);
}

#[test]
fn claudes_card_says_which_clip_was_trimmed_where_it_now_starts_and_how_many_notes_are_hidden() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();

    let made = keys.session.change_clip(ClipChange::Move { track: "Keys", bar: 1, to_bar: 7 }).unwrap();

    assert_eq!(
        made.changes,
        vec![
            "Moved \"Intro\" on \"Keys\" from bars 1 to 4 to bars 7 to 10".to_string(),
            "It trimmed \"Chorus\" to start at bar 11; its 2 notes in bars 9 to 10 are hidden".to_string(),
        ]
    );
    assert_eq!(keys.session.undo_step(made.step), Ok(true));
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_card_words_a_trim_of_one_bar_with_one_note_there_or_none() {
    let mut keys = intro_fill_and_chorus();

    assert_eq!(
        claude_moves(&mut keys, 6, 9).map(|lines| lines[1].clone()),
        Ok("It trimmed \"Chorus\" to start at bar 10; its 1 note in bar 9 is hidden".to_string())
    );

    let mut no_notes_there = keys_with(Vec::new(), Vec::new(), vec![note(C4, BAR)]);
    assert_eq!(
        claude_moves(&mut no_notes_there, 6, 9).map(|lines| lines[1].clone()),
        Ok("It trimmed \"Chorus\" to start at bar 10; it had no notes in bar 9".to_string())
    );
}
