mod common;

use common::{BAR, C4, E4, QUARTER, add_sixteenth, clip_ids_in_list_order, four_four, set_clip_length};
use saw_core::{BarsCopy, Clip, ClipId, ClipOnTimeline, Command, CommandError, Hearing, Note, NotesWrite, Project, Session, TrackId, Transform, TransformTarget};

const BARS: u32 = 16;
const BAR_9: u64 = 8 * BAR;
const BAR_10: u64 = 9 * BAR;
const BAR_11: u64 = 10 * BAR;
const BAR_12: u64 = 11 * BAR;
const BAR_13: u64 = 12 * BAR;
const PROJECT_END: u64 = BARS as u64 * BAR;
const NOT_A_TRACK: TrackId = TrackId(99);
const BARS_9_TO_12: &str = "9.1.000 C4 1/4 v100\n12.4.000 E4 1/4 v100";

struct Keys {
    session: Session,
    track: TrackId,
    verse: ClipId,
    hook: ClipId,
    outro: ClipId,
}

fn note(pitch: u8, start_tick: u64) -> Note {
    Note::new(pitch, start_tick, QUARTER, 100)
}

fn keys_with_a_hook_on_bar_11() -> Keys {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Keys");
    let verse = project.add_clip(Clip::midi(BAR_9, vec![note(C4, 0)]).named("Verse"));
    let hook = project.add_clip(Clip::midi(BAR, vec![note(E4, 0)]).named("Hook"));
    let outro = project.add_clip(Clip::midi(4 * BAR, vec![]).named("Outro"));
    project.place_clip(track, verse, 0);
    project.place_clip(track, hook, BAR_11);
    project.place_clip(track, outro, BAR_13);
    Keys { session: Session::new(project), track, verse, hook, outro }
}

fn keys_without_the_hook() -> Keys {
    let mut keys = keys_with_a_hook_on_bar_11();
    keys.session.edit(vec![Command::DeleteClip { clip: keys.hook }]).unwrap();
    keys
}

fn fill(track: TrackId, start_tick: u64, end_tick: u64) -> Command {
    Command::FillGaps { track, start_tick, end_tick }
}

fn clips_on(p: &Project, track: TrackId) -> Vec<ClipOnTimeline<'_>> {
    let track = p.tracks().iter().find(|t| t.id == track).expect("the track is there");
    p.clips_on(track)
}

fn placed(p: &Project, track: TrackId) -> Vec<(u64, u64, String)> {
    clips_on(p, track)
        .iter()
        .map(|on| (on.placement.start_tick, on.clip.length_ticks, on.clip.name().to_string()))
        .collect()
}

fn named(start_tick: u64, length_ticks: u64, name: &str) -> (u64, u64, String) {
    (start_tick, length_ticks, name.to_string())
}

fn clip_ids_on(p: &Project, track: TrackId) -> Vec<ClipId> {
    clips_on(p, track).iter().map(|on| on.placement.clip).collect()
}

fn as_it_plays(p: &Project) -> (Vec<ClipId>, Vec<Vec<(u64, u64, String)>>, Vec<(u8, u64, ClipId)>) {
    let tracks = p.tracks().iter().map(|t| placed(p, t.id)).collect();
    let notes = p.timeline_notes().iter().map(|n| (n.pitch, n.start_tick, n.id.clip)).collect();
    (clip_ids_in_list_order(p), tracks, notes)
}

fn notes_heard_in(p: &Project, track: TrackId) -> Vec<(u8, u64, ClipId)> {
    p.timeline_notes().iter().filter(|n| n.track == track).map(|n| (n.pitch, n.start_tick, n.id.clip)).collect()
}

#[test]
fn filling_bars_9_to_12_around_a_clip_on_bar_11_makes_clips_on_bars_9_to_10_and_12_only() {
    let mut keys = keys_with_a_hook_on_bar_11();

    keys.session.edit(vec![fill(keys.track, BAR_9, BAR_13)]).unwrap();

    assert_eq!(
        placed(keys.session.project(), keys.track),
        vec![
            named(0, BAR_9, "Verse"),
            named(BAR_9, 2 * BAR, "Keys"),
            named(BAR_11, BAR, "Hook"),
            named(BAR_12, BAR, "Keys"),
            named(BAR_13, 4 * BAR, "Outro"),
        ],
        "each gap gets one clip named after its track, and no neighbour is grown or cut"
    );
    assert_eq!(keys.session.done_step_ids().len(), 1);
}

#[test]
fn undo_takes_away_the_clips_it_made_and_redo_makes_them_again_under_the_same_ids() {
    let mut keys = keys_with_a_hook_on_bar_11();
    let before = keys.session.project().clone();
    keys.session.edit(vec![fill(keys.track, BAR_9, BAR_13)]).unwrap();
    let filled = keys.session.project().clone();

    keys.session.undo().unwrap();

    assert_eq!(as_it_plays(keys.session.project()), as_it_plays(&before), "the id counter moves on, as for a split");
    assert_eq!(clip_ids_in_list_order(keys.session.project()), vec![keys.verse, keys.hook, keys.outro]);

    keys.session.redo().unwrap();

    assert_eq!(clip_ids_on(keys.session.project(), keys.track), clip_ids_on(&filled, keys.track));
    assert_eq!(placed(keys.session.project(), keys.track), placed(&filled, keys.track));
}

#[test]
fn a_range_off_the_bar_lines_fills_the_whole_bars_it_touches() {
    let mut keys = keys_with_a_hook_on_bar_11();

    keys.session.edit(vec![fill(keys.track, BAR_9 + QUARTER, BAR_10 + QUARTER)]).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track)[1], named(BAR_9, 2 * BAR, "Keys"));
}

#[test]
fn a_range_no_gap_lies_in_changes_nothing_and_makes_no_step() {
    let mut keys = keys_with_a_hook_on_bar_11();
    let before = keys.session.project().clone();

    keys.session.edit(vec![fill(keys.track, 0, BAR_9)]).unwrap();
    keys.session.edit(vec![fill(keys.track, BAR_11, BAR_12)]).unwrap();

    assert_eq!(keys.session.project(), &before);
    assert_eq!(keys.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn a_gap_ends_at_the_project_end() {
    let mut keys = keys_with_a_hook_on_bar_11();
    keys.session.edit(vec![Command::DeleteClip { clip: keys.outro }]).unwrap();

    keys.session.edit(vec![fill(keys.track, BAR_13, PROJECT_END + 4 * BAR)]).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track).last(), Some(&named(BAR_13, 4 * BAR, "Keys")));
}

#[test]
fn a_neighbour_ending_inside_a_bar_keeps_that_bar_and_the_new_clip_starts_at_the_next_bar_line() {
    let mut keys = keys_with_a_hook_on_bar_11();
    let mut p = keys.session.project().clone();
    set_clip_length(&mut p, keys.verse, BAR_9 + QUARTER);
    keys.session = Session::new(p);

    keys.session.edit(vec![fill(keys.track, BAR_9, BAR_11)]).unwrap();

    assert_eq!(
        placed(keys.session.project(), keys.track)[..2],
        [named(0, BAR_9 + QUARTER, "Verse"), named(BAR_10, BAR, "Keys")]
    );
}

#[test]
fn filling_on_a_track_that_is_not_there_is_refused() {
    let mut keys = keys_with_a_hook_on_bar_11();

    assert_eq!(keys.session.edit(vec![fill(NOT_A_TRACK, BAR_9, BAR_10)]), Err(CommandError::UnknownTrack(NOT_A_TRACK)));
}

#[test]
fn a_note_added_by_hand_after_its_fill_is_one_step_and_undo_takes_both_away() {
    let mut keys = keys_without_the_hook();
    let before = keys.session.project().clone();

    let added = keys.session.edit(vec![fill(keys.track, BAR_11, BAR_11 + QUARTER), add_sixteenth(keys.track, C4, BAR_11)]).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track)[1], named(BAR_11, BAR, "Keys"), "a click makes a clip of the one bar it is in");
    assert_eq!(added.len(), 1, "the note added is reported to select");
    assert_eq!(keys.session.done_step_ids().len(), 2);

    keys.session.undo().unwrap();

    assert_eq!(as_it_plays(keys.session.project()), as_it_plays(&before));
}

fn write_bars_9_to_12(keys: &mut Keys) -> u32 {
    keys.session.write_notes(NotesWrite::new("Keys", 9, 12, BARS_9_TO_12)).expect("a write into empty bars is proposed").id
}

#[test]
fn a_write_into_empty_bars_is_heard_in_a_clip_over_them_and_accepting_leaves_that_one_clip_holding_the_notes() {
    let mut keys = keys_without_the_hook();
    let id = write_bars_9_to_12(&mut keys);

    assert_eq!(keys.session.hearing(), Hearing::Proposal);
    let heard = keys.session.audible();
    assert_eq!(placed(&heard, keys.track)[1], named(BAR_9, 4 * BAR, "Keys"));
    let new_clip = clip_ids_on(&heard, keys.track)[1];
    assert_eq!(notes_heard_in(&heard, keys.track)[1..], [(C4, BAR_9, new_clip), (E4, BAR_12 + 3 * QUARTER, new_clip)]);
    assert_eq!(placed(keys.session.project(), keys.track).len(), 2, "nothing is made until it is accepted");

    keys.session.accept(id).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track), placed(&heard, keys.track), "accepting leaves exactly the clip it played");
    assert_eq!(notes_heard_in(p, keys.track), notes_heard_in(&heard, keys.track));
}

#[test]
fn rejecting_a_write_into_empty_bars_leaves_no_clip() {
    let mut keys = keys_without_the_hook();
    let before = keys.session.project().clone();
    write_bars_9_to_12(&mut keys);

    keys.session.reject();

    assert_eq!(keys.session.project(), &before);
}

#[test]
fn undoing_an_accepted_write_into_empty_bars_takes_its_clip_away() {
    let mut keys = keys_without_the_hook();
    let before = keys.session.project().clone();
    let id = write_bars_9_to_12(&mut keys);
    keys.session.accept(id).unwrap();

    keys.session.undo().unwrap();

    assert_eq!(as_it_plays(keys.session.project()), as_it_plays(&before));
}

#[test]
fn a_write_set_aside_and_brought_back_makes_its_clip_on_accept_as_the_first_time_did() {
    let mut first = keys_without_the_hook();
    let id = write_bars_9_to_12(&mut first);
    first.session.accept(id).unwrap();
    let accepted_first_time = placed(first.session.project(), first.track);

    let mut keys = keys_without_the_hook();
    let set_aside = write_bars_9_to_12(&mut keys);
    keys.session.reject();
    let brought_back = keys.session.bring_back(set_aside).expect("a rejected write comes back").id;
    keys.session.accept(brought_back).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track), accepted_first_time);
    assert_eq!(
        notes_heard_in(p, keys.track).iter().map(|(pitch, tick, _)| (*pitch, *tick)).collect::<Vec<_>>(),
        [(C4, 0), (C4, BAR_9), (E4, BAR_12 + 3 * QUARTER)]
    );
}

#[test]
fn a_write_over_bars_that_already_have_clips_makes_none() {
    let mut keys = keys_with_a_hook_on_bar_11();
    let before = placed(keys.session.project(), keys.track);

    let id = keys.session.write_notes(NotesWrite::new("Keys", 11, 11, "11.1.000 C4 1/4 v100")).unwrap().id;
    keys.session.accept(id).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track), before);
}

#[test]
fn a_write_of_two_stretches_into_one_proposal_fills_only_the_bars_written() {
    let mut keys = keys_without_the_hook();
    keys.session.edit(vec![Command::DeleteClip { clip: keys.verse }]).unwrap();
    let id = keys.session.write_notes(NotesWrite::new("Keys", 2, 2, "2.1.000 C4 1/4 v100")).unwrap().id;
    keys.session.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Keys", 10, 10, "10.1.000 C4 1/4 v100") }).unwrap();

    keys.session.accept(id).unwrap();

    assert_eq!(
        placed(keys.session.project(), keys.track),
        vec![named(BAR, BAR, "Keys"), named(BAR_10, BAR, "Keys"), named(BAR_13, 4 * BAR, "Outro")]
    );
}

#[test]
fn a_copy_into_empty_bars_makes_the_clip_there_too() {
    let mut keys = keys_without_the_hook();
    let copy = BarsCopy { track: Some("Keys"), from_start_bar: 1, from_end_bar: 1, to_start_bar: 10, times: 1, variation: None, into: None };
    let id = keys.session.copy_bars(copy).expect("a copy into empty bars is proposed").id;

    keys.session.accept(id).unwrap();

    let p = keys.session.project();
    assert_eq!(placed(p, keys.track)[1], named(BAR_10, BAR, "Keys"));
    assert!(notes_heard_in(p, keys.track).contains(&(C4, BAR_10, clip_ids_on(p, keys.track)[1])));
}

#[test]
fn a_transform_across_a_gap_makes_no_clip_in_it() {
    let mut keys = keys_without_the_hook();
    keys.session.edit(vec![add_sixteenth(keys.track, C4, BAR_13)]).unwrap();
    let before = placed(keys.session.project(), keys.track);
    let target = TransformTarget::Bars { track: "Keys", start_bar: 1, end_bar: 16 };
    let id = keys.session.transform_notes(target, Transform::Transpose { semitones: 2 }).unwrap().id;

    keys.session.accept(id).unwrap();

    assert_eq!(placed(keys.session.project(), keys.track), before);
}
