use crate::common;

use std::fs;
use std::path::PathBuf;

use common::audio_takes::{Takes, a_synth_and_two_takes, claude, open_proposal_id, proposal_open, source, source_of};
use common::{BAR, BAR_9, FOUR_BARS, assert_as_before_but_the_id_counter, placed};
use saw_core::disk;
use saw_core::storage;
use saw_core::{ClipChange, ClipId, Command, HandStep, Project};

const BAR_13: u64 = 12 * BAR;
const CHORUS_FILE: &str = "audio/chorus.wav";

fn duplicated_after(clip: ClipId) -> Vec<Command> {
    vec![Command::DuplicateClip { clip, start_tick: BAR_13, to_track: None }]
}

fn renamed(clip: ClipId, name: &str) -> Vec<Command> {
    vec![Command::RenameClip { clip, name: name.to_string() }]
}

fn the_copy(takes: &Takes) -> ClipId {
    let on_vocals = placed(takes.session.project(), takes.vocals);
    assert_eq!(on_vocals.len(), 3, "the copy is placed: {on_vocals:?}");
    on_vocals[2].0
}

fn name_of(p: &Project, clip: ClipId) -> &str {
    p.clip(clip).expect("the clip is in the project").name()
}

fn scratch(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-duplicate-audio-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn files_in_the_audio_folder(folder: &std::path::Path) -> Vec<String> {
    let audio = disk::audio_file_in(folder, CHORUS_FILE).parent().unwrap().to_path_buf();
    let mut names: Vec<String> = fs::read_dir(audio).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn an_audio_clip_duplicated_by_hand_is_a_clip_of_its_own_playing_the_same_file_and_undo_takes_it_away() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    takes.session.edit(duplicated_after(takes.chorus)).unwrap();
    let copy = the_copy(&takes);
    let p = takes.session.project();

    assert_ne!(copy, takes.chorus);
    assert_eq!(placed(p, takes.vocals)[2], (copy, BAR_13, FOUR_BARS));
    assert_eq!(source_of(p, copy), source(CHORUS_FILE));
    assert_eq!(name_of(p, copy), "Chorus take");
    takes.session.undo().unwrap();
    assert_as_before_but_the_id_counter(takes.session.project(), &before);
}

#[test]
fn the_file_an_audio_clip_and_its_duplicate_share_is_named_once_and_saved_once() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(duplicated_after(takes.chorus)).unwrap();
    let copy = the_copy(&takes);
    let scratch = scratch("saved-once");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    disk::save(&old, takes.session.project()).unwrap();
    for file in ["audio/verse.wav", CHORUS_FILE] {
        let path = disk::audio_file_in(&old, file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file.as_bytes()).unwrap();
    }

    let named = storage::audio_files_named(takes.session.project());
    disk::save_carrying_audio(Some(&old), &new, takes.session.project()).unwrap();
    let reopened = disk::open(&new).unwrap();

    assert_eq!(named, vec!["audio/verse.wav", CHORUS_FILE]);
    assert_eq!(files_in_the_audio_folder(&new), vec!["chorus.wav", "verse.wav"]);
    assert_eq!(source_of(&reopened, copy), source(CHORUS_FILE));
    assert_eq!(source_of(&reopened, takes.chorus), source(CHORUS_FILE));
    let _ = fs::remove_dir_all(&scratch);
}

#[test]
fn renaming_an_audio_clip_or_its_duplicate_leaves_the_other_and_their_file_as_they_were() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(duplicated_after(takes.chorus)).unwrap();
    let copy = the_copy(&takes);

    takes.session.edit(renamed(copy, "Chorus double")).unwrap();
    takes.session.edit(renamed(takes.chorus, "Chorus lead")).unwrap();
    let p = takes.session.project();

    assert_eq!((name_of(p, takes.chorus), name_of(p, copy)), ("Chorus lead", "Chorus double"));
    assert_eq!((source_of(p, takes.chorus), source_of(p, copy)), (source(CHORUS_FILE), source(CHORUS_FILE)));
}

#[test]
fn claudes_duplicate_of_an_audio_clip_by_track_and_bar_says_audio_clip() {
    let mut takes = a_synth_and_two_takes();

    let lines = claude(&mut takes, ClipChange::Duplicate { track: "Vocals", bar: 10, to_bar: None, to_track: None });

    assert_eq!(lines, Ok(vec!["Duplicated the audio clip \"Chorus take\" on \"Vocals\" to bars 13 to 16".to_string()]));
    let copy = the_copy(&takes);
    assert_eq!(source_of(takes.session.project(), copy), source(CHORUS_FILE));
}

#[test]
fn claudes_rename_of_an_audio_clip_renames_that_clip_alone() {
    let mut takes = a_synth_and_two_takes();
    takes.session.edit(duplicated_after(takes.chorus)).unwrap();
    let copy = the_copy(&takes);

    let lines = claude(&mut takes, ClipChange::Rename { track: "Vocals", bar: 14, name: "Chorus double" });

    assert_eq!(lines, Ok(vec!["Renamed the clip at bars 13 to 16 of \"Vocals\" to \"Chorus double\"".to_string()]));
    let p = takes.session.project();
    assert_eq!((name_of(p, takes.chorus), name_of(p, copy)), ("Chorus take", "Chorus double"));
}

#[test]
fn an_open_proposal_stays_open_through_an_audio_clips_duplicate_and_rename_by_hand_and_their_undo() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));
    let rename = renamed(takes.verse, "Verse lead");

    assert!(!takes.session.would_set_aside(&HandStep::Edit(duplicated_after(takes.chorus))));
    assert!(!takes.session.would_set_aside(&HandStep::Edit(rename.clone())));
    takes.session.edit(duplicated_after(takes.chorus)).unwrap();
    takes.session.edit(rename).unwrap();
    assert_eq!(proposal_open(&takes), open);
    assert!(!takes.session.would_set_aside(&HandStep::Undo));
    takes.session.undo().unwrap();
    takes.session.undo().unwrap();
    assert!(!takes.session.would_set_aside(&HandStep::Redo));
    takes.session.redo().unwrap();
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn claudes_duplicate_and_rename_of_an_audio_clip_leave_an_open_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    let open = Some(open_proposal_id(&mut takes));

    let duplicated = takes.session.change_clip(ClipChange::Duplicate { track: "Vocals", bar: 9, to_bar: None, to_track: None }).unwrap();
    let renamed = takes.session.change_clip(ClipChange::Rename { track: "Vocals", bar: 13, name: "Chorus double" }).unwrap();

    assert_eq!((duplicated.proposal_set_aside, renamed.proposal_set_aside), (None, None));
    assert_eq!(proposal_open(&takes), open);
}

#[test]
fn duplicating_a_clip_of_notes_still_asks_with_a_proposal_open() {
    let mut takes = a_synth_and_two_takes();
    open_proposal_id(&mut takes);

    let riff_at_bar_9 = vec![Command::DuplicateClip { clip: takes.riff, start_tick: BAR_9, to_track: None }];

    assert!(takes.session.would_set_aside(&HandStep::Edit(riff_at_bar_9)));
}

#[test]
fn an_audio_clips_duplicate_over_its_own_end_shortens_it_and_undo_brings_it_back() {
    let mut takes = a_synth_and_two_takes();
    let before = takes.session.project().clone();

    let lines = claude(&mut takes, ClipChange::Duplicate { track: "Vocals", bar: 1, to_bar: Some(3), to_track: None });

    assert_eq!(
        lines,
        Ok(vec![
            "Duplicated the audio clip \"Verse take\" on \"Vocals\" to bars 3 to 6".to_string(),
            "It cut the audio clip \"Verse take\" (bars 1 to 4) to bars 1 to 2; its audio in 3 to 4 is hidden, not deleted".to_string(),
        ])
    );
    let on_vocals = placed(takes.session.project(), takes.vocals);
    assert_eq!((on_vocals[0], on_vocals[1].1), ((takes.verse, 0, 2 * BAR), 2 * BAR));
    assert_eq!(source_of(takes.session.project(), on_vocals[1].0), source("audio/verse.wav"));
    takes.session.undo().unwrap();
    assert_as_before_but_the_id_counter(takes.session.project(), &before);
}
