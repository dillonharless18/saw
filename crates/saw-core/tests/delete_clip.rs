mod common;

use common::{add_sixteenth, clip_ids_in_list_order, four_four, BAR, C4, E4, G4, QUARTER};
use saw_core::{Clip, ClipChange, ClipId, Command, CommandError, HandStep, Note, NoteId, NotesWrite, Project, Session, TrackId, WhySetAside};

const BARS: u32 = 16;
const BAR_9: u64 = 8 * BAR;
const BAR_13: u64 = 12 * BAR;
const IN_BAR_14: u64 = 13 * BAR;
const FOUR_BARS: u64 = 4 * BAR;
const LONGER: u32 = 20;
const NOT_A_CLIP: ClipId = ClipId(99);

struct Keys {
    session: Session,
    track: TrackId,
    verse: ClipId,
    fill: ClipId,
    outro: ClipId,
}

fn note(pitch: u8, start_tick: u64) -> Note {
    Note::new(pitch, start_tick, QUARTER, 100)
}

fn verse_fill_and_outro(fill_notes: Vec<Note>) -> Keys {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Keys");
    let verse = project.add_clip(Clip::midi(BAR_9, vec![note(C4, 0)]).named("Verse"));
    let fill = project.add_clip(Clip::midi(FOUR_BARS, fill_notes).named("Fill"));
    let outro = project.add_clip(Clip::midi(FOUR_BARS, vec![note(C4, QUARTER)]).named("Outro"));
    project.place_clip(track, verse, 0);
    project.place_clip(track, fill, BAR_9);
    project.place_clip(track, outro, BAR_13);
    Keys { session: Session::new(project), track, verse, fill, outro }
}

fn three_notes() -> Vec<Note> {
    vec![note(C4, 0), note(E4, QUARTER), note(G4, 2 * QUARTER)]
}

fn keys() -> Keys {
    verse_fill_and_outro(three_notes())
}

fn delete(session: &mut Session, clip: ClipId) -> Result<(), String> {
    session
        .edit(vec![Command::DeleteClip { clip }])
        .map(|notes| assert_eq!(notes, vec![], "a delete reports no notes to select"))
        .map_err(|refusal| refusal.to_string())
}

fn placed(p: &Project, track: TrackId) -> Vec<(ClipId, u64, u64)> {
    let track = p.tracks().iter().find(|t| t.id == track).expect("the track is there");
    p.clips_on(track).iter().map(|on| (on.placement.clip, on.placement.start_tick, on.clip.length_ticks)).collect()
}

fn heard_from(p: &Project, clip: ClipId) -> usize {
    p.timeline_notes().iter().filter(|n| n.id.clip == clip).count()
}

fn change_clip(keys: &mut Keys, bar: u32) -> Result<String, String> {
    keys.session
        .change_clip(ClipChange::Delete { track: "Keys", bar })
        .map(|made| made.changes.join("\n"))
        .map_err(|refusal| refusal.to_string())
}

#[test]
fn a_delete_by_hand_takes_the_clip_its_placement_and_its_notes_as_one_step() {
    let mut keys = keys();

    delete(&mut keys.session, keys.fill).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track), vec![(keys.verse, 0, BAR_9), (keys.outro, BAR_13, FOUR_BARS)]);
    assert_eq!(p.clip(keys.fill), None);
    assert_eq!(clip_ids_in_list_order(p), vec![keys.verse, keys.outro]);
    assert_eq!(heard_from(p, keys.fill), 0);
    assert_eq!(keys.session.done_step_ids().len(), 1);
}

#[test]
fn undo_brings_the_clip_back_at_its_place_in_the_list_and_on_the_track_with_its_note_ids_and_redo_deletes_it_again() {
    let mut keys = keys();
    let before = keys.session.project().clone();
    let ids_before: Vec<NoteId> = before.clip(keys.fill).unwrap().notes().iter().map(|(id, _)| *id).collect();
    delete(&mut keys.session, keys.fill).unwrap();

    keys.session.undo().unwrap();

    let p = keys.session.project();
    assert_eq!(p, &before);
    assert_eq!(placed(p, keys.track)[1], (keys.fill, BAR_9, FOUR_BARS), "second on the track, as it was");
    assert_eq!(clip_ids_in_list_order(p), vec![keys.verse, keys.fill, keys.outro]);
    let ids_after: Vec<NoteId> = p.clip(keys.fill).unwrap().notes().iter().map(|(id, _)| *id).collect();
    assert_eq!(ids_after, ids_before);
    assert_eq!(heard_from(p, keys.fill), 3);

    keys.session.redo().unwrap();

    assert_eq!(keys.session.project().clip(keys.fill), None);
}

#[test]
fn deleting_a_clip_that_is_not_there_is_refused_and_changes_nothing() {
    let mut keys = keys();

    assert_eq!(delete(&mut keys.session, NOT_A_CLIP), Err("there is no clip 99".to_string()));
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn a_track_may_lose_its_every_clip() {
    let mut keys = keys();

    for clip in [keys.verse, keys.fill, keys.outro] {
        delete(&mut keys.session, clip).unwrap();
    }

    assert_eq!(placed(keys.session.project(), keys.track), vec![]);
}

#[test]
fn a_project_with_gaps_and_a_track_with_no_clips_saves_and_opens_again_as_it_was() {
    let mut keys = keys();
    delete(&mut keys.session, keys.fill).unwrap();
    let gapped = keys.session.project().clone();
    let reopened = Project::from_file_text(&gapped.to_file_text()).expect("a project with a gap is a sound file");
    assert_eq!(placed(&reopened, keys.track), placed(&gapped, keys.track));

    for clip in [keys.verse, keys.outro] {
        delete(&mut keys.session, clip).unwrap();
    }
    let empty = Project::from_file_text(&keys.session.project().to_file_text()).expect("a track with no clips is a sound file");
    assert_eq!(placed(&empty, keys.track), vec![]);
}

#[test]
fn a_deleted_tail_stays_a_gap_when_the_project_is_lengthened() {
    let mut keys = keys();
    delete(&mut keys.session, keys.outro).unwrap();

    keys.session.edit(vec![Command::SetLength { bars: LONGER }]).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track), vec![(keys.verse, 0, BAR_9), (keys.fill, BAR_9, FOUR_BARS)], "the fill is not grown over bars 13 on");
    assert!(matches!(p.clone().apply(add_sixteenth(keys.track, C4, IN_BAR_14)), Err(CommandError::NoClipAt { .. })));
}

#[test]
fn a_last_clip_that_reaches_the_end_is_not_grown_with_the_project() {
    let mut keys = keys();

    keys.session.edit(vec![Command::SetLength { bars: LONGER }]).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track)[2], (keys.outro, BAR_13, FOUR_BARS));
    assert!(matches!(p.clone().apply(add_sixteenth(keys.track, C4, BAR_13 + FOUR_BARS)), Err(CommandError::NoClipAt { .. })));
}

#[test]
fn claudes_delete_names_the_clip_its_bars_its_track_and_its_notes_and_its_card_undoes_it() {
    let mut keys = keys();
    let before = keys.session.project().clone();

    let made = keys.session.change_clip(ClipChange::Delete { track: "Keys", bar: 10 }).unwrap();

    assert_eq!(made.changes, vec!["Deleted the clip \"Fill\" (bars 9 to 12) on \"Keys\", with its 3 notes".to_string()]);
    assert_eq!(keys.session.project().clip(keys.fill), None);
    assert_eq!(keys.session.done_step_ids(), vec![made.step]);
    assert_eq!(keys.session.undo_step(made.step), Ok(true));
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_delete_card_counts_one_note_or_none() {
    let mut one = verse_fill_and_outro(vec![note(C4, 0)]);
    assert_eq!(change_clip(&mut one, 9), Ok("Deleted the clip \"Fill\" (bars 9 to 12) on \"Keys\", with its 1 note".to_string()));

    let mut none = verse_fill_and_outro(vec![]);
    assert_eq!(change_clip(&mut none, 12), Ok("Deleted the clip \"Fill\" (bars 9 to 12) on \"Keys\", which had no notes".to_string()));
}

#[test]
fn claudes_delete_card_names_a_one_bar_clip_by_its_bar() {
    let mut keys = keys();
    keys.session.edit(vec![Command::SplitClip { clip: keys.fill, bar: 10 }]).unwrap();

    assert_eq!(change_clip(&mut keys, 9), Ok("Deleted the clip \"Fill\" (bar 9) on \"Keys\", with its 3 notes".to_string()));
}

#[test]
fn claude_is_refused_a_delete_in_a_bar_no_clip_plays_with_the_tracks_clips_named() {
    let mut keys = keys();
    delete(&mut keys.session, keys.fill).unwrap();

    assert_eq!(
        change_clip(&mut keys, 10),
        Err("nothing was changed: \"Keys\" has no clip at bars 9 to 12. Its clips are bars 1 to 8 and 13 to 16.".to_string())
    );
    assert_eq!(keys.session.done_step_ids().len(), 1);
}

fn open_proposal(keys: &mut Keys) -> saw_core::Proposal {
    keys.session.write_notes(NotesWrite::new("Keys", 3, 3, "3.1.000 C3 1/4 v100")).unwrap().clone()
}

#[test]
fn the_gate_asks_before_a_delete_by_hand_with_a_proposal_open() {
    let mut keys = keys();
    open_proposal(&mut keys);

    assert!(keys.session.would_set_aside(&HandStep::Edit(vec![Command::DeleteClip { clip: keys.fill }])));
}

#[test]
fn claudes_delete_sets_an_open_proposal_aside_as_a_clip_change() {
    let mut keys = keys();
    let open = open_proposal(&mut keys);

    let made = keys.session.change_clip(ClipChange::Delete { track: "Keys", bar: 9 }).unwrap();

    assert_eq!(made.proposal_set_aside, Some(open.id));
    let newest = &keys.session.set_aside()[0];
    assert_eq!((&newest.proposal, newest.why), (&open, WhySetAside::ClipChange));
}

#[test]
fn a_write_into_the_gap_a_delete_left_makes_a_clip_there_on_accept() {
    let mut keys = keys();
    delete(&mut keys.session, keys.fill).unwrap();

    let id = keys.session.write_notes(NotesWrite::new("Keys", 10, 10, "10.1.000 C3 1/4 v100")).expect("a write into a gap is proposed").id;
    keys.session.accept(id).unwrap();

    let p = keys.session.project();
    let made = placed(p, keys.track)[1];
    assert_eq!((made.1, made.2), (BAR_9 + BAR, BAR), "a clip of bar 10, the bar written");
    assert_eq!(heard_from(p, made.0), 1);
}
