use crate::common;

use common::{C4, SIXTEENTH, track_names};
use saw_core::{Command, CommandError, History, Lyric, NotesWrite, Project, Session, Sound, TimeSignature, TrackChange, TrackChangeError, TrackId, TrackKind};

fn four_tracks() -> Project {
    let mut p = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    for name in ["Bass", "Keys", "Pad"] {
        p.apply(Command::AddTrack { name: name.to_string(), kind: TrackKind::Instrument(Sound::Synth) }).unwrap();
    }
    p
}

fn id_of(p: &Project, name: &str) -> TrackId {
    p.tracks().iter().find(|t| t.name == name).expect("the track is there").id
}

fn move_to(p: &Project, name: &str, place: usize) -> Command {
    Command::MoveTrack { track: id_of(p, name), place }
}

#[test]
fn a_track_moved_up_or_down_takes_the_place_asked_and_the_others_close_up() {
    let mut p = four_tracks();

    p.apply(move_to(&p, "Pad", 0)).unwrap();
    assert_eq!(track_names(&p), ["Pad", "Synth", "Bass", "Keys"]);

    p.apply(move_to(&p, "Synth", 3)).unwrap();
    assert_eq!(track_names(&p), ["Pad", "Bass", "Keys", "Synth"]);

    p.apply(move_to(&p, "Bass", 2)).unwrap();
    assert_eq!(track_names(&p), ["Pad", "Keys", "Bass", "Synth"]);
}

#[test]
fn moving_a_track_keeps_its_notes_and_settings_with_it() {
    let mut p = four_tracks();
    let keys = id_of(&p, "Keys");
    p.apply(Command::AddNote { track: keys, pitch: C4, start_tick: 0, duration_ticks: SIXTEENTH, velocity: 100, lyric: Lyric::NONE }).unwrap();
    let keys_before = p.tracks()[2].clone();
    let notes_before = p.timeline_notes();

    p.apply(move_to(&p, "Keys", 0)).unwrap();

    assert_eq!(p.tracks()[0], keys_before);
    assert_eq!(p.timeline_notes().len(), notes_before.len());
    assert!(p.timeline_notes().iter().all(|n| n.track == keys));
}

#[test]
fn undo_puts_a_moved_track_back_in_its_place_and_redo_moves_it_again() {
    let mut p = four_tracks();
    let before = p.clone();
    let mut history = History::new();

    let bass_last = move_to(&p, "Bass", 3);
    history.apply(&mut p, vec![bass_last]).unwrap();
    let moved = p.clone();
    assert_eq!(track_names(&p), ["Synth", "Keys", "Pad", "Bass"]);

    history.undo(&mut p).unwrap();
    assert_eq!(p, before);

    history.redo(&mut p).unwrap();
    assert_eq!(p, moved);
}

#[test]
fn a_place_past_the_last_track_is_refused_and_changes_nothing() {
    let mut p = four_tracks();
    let before = p.clone();

    let refused = p.apply(move_to(&p, "Bass", 4)).unwrap_err();

    assert_eq!(refused, CommandError::NoTrackPlace { place: 4, tracks: 4 });
    assert_eq!(refused.to_string(), "there is no place 5 among the 4 tracks");
    assert_eq!(p, before);
}

#[test]
fn moving_a_track_that_is_not_there_is_refused() {
    let mut p = four_tracks();

    assert_eq!(p.apply(Command::MoveTrack { track: TrackId(999), place: 0 }), Err(CommandError::UnknownTrack(TrackId(999))));
}

#[test]
fn the_order_of_the_tracks_is_saved_with_the_project_and_comes_back() {
    let mut p = four_tracks();
    p.apply(move_to(&p, "Pad", 0)).unwrap();
    p.apply(move_to(&p, "Synth", 2)).unwrap();

    let back = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!(track_names(&back), ["Pad", "Bass", "Synth", "Keys"]);
    assert_eq!(back, p);
}

#[test]
fn moving_a_track_by_hand_keeps_an_open_proposal_open_and_is_a_change_to_save() {
    let mut s = Session::new(four_tracks());
    s.write_notes(NotesWrite::new("Keys", 1, 1, "1.1.000 C4 1/4 v100")).unwrap();
    let pad = id_of(s.project(), "Pad");

    s.edit(vec![Command::MoveTrack { track: pad, place: 0 }]).unwrap();

    assert!(s.proposal().is_some());
    assert!(s.has_unsaved_changes());
    assert_eq!(track_names(s.project()), ["Pad", "Synth", "Bass", "Keys"]);
}

#[test]
fn the_model_moves_a_track_to_a_place_counted_from_one_with_a_card_and_one_undo_step() {
    let mut s = Session::new(four_tracks());

    let change = s.change_track(TrackChange::Move { track: "Pad", place: 0 }).unwrap();

    assert_eq!(track_names(s.project()), ["Pad", "Synth", "Bass", "Keys"]);
    assert_eq!(change.changes, ["Moved the track \"Pad\" to place 1 (it was in place 4)"]);
    assert!(s.undo_step(change.step).unwrap());
    assert_eq!(track_names(s.project()), ["Synth", "Bass", "Keys", "Pad"]);
}

#[test]
fn the_model_moving_a_track_keeps_its_proposal_open() {
    let mut s = Session::new(four_tracks());
    s.write_notes(NotesWrite::new("Keys", 1, 1, "1.1.000 C4 1/4 v100")).unwrap();

    let change = s.change_track(TrackChange::Move { track: "Keys", place: 0 }).unwrap();

    assert!(s.proposal().is_some());
    assert_eq!(change.proposal_set_aside, None);
}

#[test]
fn the_model_moving_a_track_to_where_it_is_or_past_the_end_is_refused_naming_the_order() {
    let mut s = Session::new(four_tracks());

    let already = s.change_track(TrackChange::Move { track: "Bass", place: 1 }).unwrap_err();
    assert_eq!(already, TrackChangeError::AlreadySo);

    let past = s.change_track(TrackChange::Move { track: "Bass", place: 4 }).unwrap_err().to_string();
    assert_eq!(
        past,
        "nothing was changed: there is no place 5 among the 4 tracks. From the top they are: \"Synth\", \"Bass\", \"Keys\", \"Pad\"."
    );
    assert_eq!(track_names(s.project()), ["Synth", "Bass", "Keys", "Pad"]);
}
