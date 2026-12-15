use crate::common;

use common::{BAR, C4, four_four_bars_long, placed, quarter_note};
use saw_core::disk;
use saw_core::storage;
use saw_core::{AudioOnto, AudioSource, Clip, ClipChange, Command, PickedAudio, Project, Session, Sound, TrackId, TrackKind};

const RATE: u32 = 44_100;
const FRAMES_IN_A_BAR_AT_120: u64 = 2 * RATE as u64;
const VOX_FILE: &str = "audio/Vox take.wav";

fn vox(frames: u64) -> PickedAudio {
    PickedAudio { file: VOX_FILE.to_string(), frames, rate: RATE }
}

struct Song {
    session: Session,
    synth: TrackId,
    vocals: TrackId,
}

fn a_song_with_a_vocal_track() -> Song {
    let mut project = four_four_bars_long(16);
    let synth = project.add_track_playing("Synth", Sound::Synth);
    let notes = project.add_clip(Clip::midi(16 * BAR, vec![quarter_note(C4, 0)]).named("Synth"));
    project.place_clip(synth, notes, 0);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    Song { session: Session::new(project), synth, vocals }
}

fn track_named(project: &Project, name: &str) -> TrackId {
    project.tracks().iter().find(|t| t.name == name).expect("the track is there").id
}

#[test]
fn a_picked_file_names_its_clip_without_its_folder_or_ending() {
    assert_eq!(vox(1).clip_name(), "Vox take");
    assert_eq!(PickedAudio { file: "audio/drums.loop.wav".into(), frames: 1, rate: RATE }.clip_name(), "drums.loop");
    assert_eq!(PickedAudio { file: "audio/hum".into(), frames: 1, rate: RATE }.clip_name(), "hum");
}

#[test]
fn imported_audio_is_as_many_whole_bars_long_as_hold_it_at_the_tempo() {
    let project = four_four_bars_long(16);
    let bars = |frames| project.bars_to_hold(&vox(frames));

    assert_eq!(bars(FRAMES_IN_A_BAR_AT_120), 1);
    assert_eq!(bars(FRAMES_IN_A_BAR_AT_120 + 1), 2);
    assert_eq!(bars(3 * FRAMES_IN_A_BAR_AT_120), 3);
    assert_eq!(bars(1), 1);

    let mut slower = project.clone();
    slower.apply(Command::SetTempo { bpm: 60.0 }).unwrap();
    assert_eq!(slower.bars_to_hold(&vox(3 * FRAMES_IN_A_BAR_AT_120)), 2);
}

#[test]
fn audio_placed_on_an_audio_track_starts_at_its_bar_with_the_files_whole_length_and_name() {
    let Song { mut session, vocals, .. } = a_song_with_a_vocal_track();
    let picked = vox(3 * FRAMES_IN_A_BAR_AT_120 - 100);

    let place = session.project().audio_placed(Some(vocals), 5, &picked).unwrap();
    session.edit(vec![place]).unwrap();

    let [(clip, start, length)] = placed(session.project(), vocals)[..] else { panic!("one clip on the vocals") };
    assert_eq!((start, length), (4 * BAR, 3 * BAR));
    let clip = session.project().clip(clip).unwrap();
    assert_eq!(clip.name(), "Vox take");
    assert_eq!(clip.audio_source(), Some(&AudioSource { file: VOX_FILE.into(), start_frame: 0, frames: picked.frames, rate: RATE, trimmed_frames: 0 }));
}

#[test]
fn audio_placed_on_a_new_track_adds_an_audio_track_and_one_undo_takes_both_away() {
    let Song { mut session, .. } = a_song_with_a_vocal_track();
    let before = session.project().clone();

    let place = session.project().audio_placed(None, 1, &vox(FRAMES_IN_A_BAR_AT_120)).unwrap();
    session.edit(vec![place]).unwrap();

    let added = session.project().tracks().last().unwrap().clone();
    assert_eq!((added.name.as_str(), added.sound()), ("Audio", None));
    assert_eq!(placed(session.project(), added.id).len(), 1);

    session.undo().unwrap();
    assert_eq!(session.project().tracks(), before.tracks());
    session.redo().unwrap();
    assert_eq!(placed(session.project(), track_named(session.project(), "Audio")).len(), 1);
}

#[test]
fn audio_is_refused_on_a_track_that_plays_notes_and_past_the_projects_end_when_asked_and_when_applied() {
    let Song { session, synth, vocals, .. } = a_song_with_a_vocal_track();
    let project = session.project();
    let on_the_synth = Command::PlaceAudio { onto: AudioOnto::Track(synth), start_tick: 0, clip: Clip::audio(BAR, vox(1).into()).named("Vox take") };
    let refusal = "the clip \"Vox take\" is audio, and \"Synth\" is an instrument track, which holds notes alone; put it on an audio track";

    assert_eq!(project.audio_placed(Some(synth), 1, &vox(1)).map_err(|e| e.to_string()), Err(refusal.to_string()));
    assert_eq!(project.clone().apply(on_the_synth).map_err(|e| e.to_string()), Err(refusal.to_string()));
    assert!(project.audio_placed(Some(vocals), 17, &vox(1)).is_err());
    assert!(project.audio_placed(Some(vocals), 0, &vox(1)).is_err());
}

#[test]
fn audio_running_past_the_projects_end_keeps_its_whole_length() {
    let Song { mut session, vocals, .. } = a_song_with_a_vocal_track();

    let place = session.project().audio_placed(Some(vocals), 15, &vox(4 * FRAMES_IN_A_BAR_AT_120)).unwrap();
    session.edit(vec![place]).unwrap();

    assert_eq!(placed(session.project(), vocals)[0].2, 4 * BAR);
}

#[test]
fn audio_placed_over_another_audio_clips_end_cuts_it_short() {
    let Song { mut session, vocals, .. } = a_song_with_a_vocal_track();
    let first = session.project().audio_placed(Some(vocals), 1, &vox(4 * FRAMES_IN_A_BAR_AT_120)).unwrap();
    session.edit(vec![first]).unwrap();

    let second = session.project().audio_placed(Some(vocals), 3, &vox(2 * FRAMES_IN_A_BAR_AT_120)).unwrap();
    session.edit(vec![second]).unwrap();

    let spans: Vec<(u64, u64)> = placed(session.project(), vocals).into_iter().map(|(_, start, length)| (start, length)).collect();
    assert_eq!(spans, [(0, 2 * BAR), (2 * BAR, 2 * BAR)]);
}

#[test]
fn claudes_import_onto_a_new_track_says_the_clip_track_and_bars_and_never_the_file() {
    let Song { mut session, .. } = a_song_with_a_vocal_track();
    let picked = vox(3 * FRAMES_IN_A_BAR_AT_120);

    let made = session.change_clip(ClipChange::Import { track: None, bar: 5, audio: Some(&picked) }).unwrap();

    assert_eq!(made.changes, ["Imported \"Vox take\" onto a new audio track \"Audio\", bars 5 to 7"]);
    assert!(made.changes.iter().all(|line| !line.contains("audio/") && !line.contains(".wav")));
    assert_eq!(session.undo_step(made.step), Ok(true));
    assert_eq!(session.project().tracks().len(), 2);
}

#[test]
fn claudes_import_onto_an_audio_track_names_it_and_says_what_it_cut() {
    let Song { mut session, .. } = a_song_with_a_vocal_track();
    let long = vox(4 * FRAMES_IN_A_BAR_AT_120);
    session.change_clip(ClipChange::Import { track: Some("Vocals"), bar: 1, audio: Some(&long) }).unwrap();

    let made = session.change_clip(ClipChange::Import { track: Some("Vocals"), bar: 4, audio: Some(&vox(1)) }).unwrap();

    assert_eq!(
        made.changes,
        ["Imported \"Vox take\" onto \"Vocals\", bar 4", "It cut the audio clip \"Vox take\" (bars 1 to 4) to bars 1 to 3; its audio in bar 4 is hidden, not deleted"]
    );
}

#[test]
fn claudes_import_is_refused_onto_an_unknown_or_instrument_track_and_with_nothing_picked() {
    let Song { mut session, .. } = a_song_with_a_vocal_track();
    let picked = vox(1);
    let mut refused = |track, audio| session.change_clip(ClipChange::Import { track, bar: 1, audio }).map_err(|e| e.to_string()).unwrap_err();

    assert!(refused(Some("Pads"), Some(&picked)).contains("there is no track named \"Pads\""));
    assert!(refused(Some("Synth"), Some(&picked)).contains("put it on an audio track"));
    assert!(refused(None, None).contains("only the user can pick an audio file"));
}

#[test]
fn the_chat_context_after_an_import_names_the_clip_and_no_file() {
    let Song { mut session, .. } = a_song_with_a_vocal_track();
    session.change_clip(ClipChange::Import { track: Some("Vocals"), bar: 1, audio: Some(&vox(FRAMES_IN_A_BAR_AT_120)) }).unwrap();
    let clip = placed(session.project(), track_named(session.project(), "Vocals"))[0].0;

    for context in [session.chat_context(&[], None), session.clip_chat_context(clip, None)] {
        assert!(context.contains("\"Vox take\""), "{context}");
        assert!(!context.contains("audio/") && !context.contains(".wav"), "{context}");
    }
}

fn scratch(test: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-import-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn an_imported_file_is_named_in_the_audio_folder_after_the_file_with_a_number_when_that_is_taken() {
    let none_taken = |_: &str| false;
    assert_eq!(storage::free_audio_file("Vox take.wav", none_taken), "audio/Vox take.wav");
    assert_eq!(storage::free_audio_file("Loop.WAVE", none_taken), "audio/Loop.wav");
    assert_eq!(storage::free_audio_file("odd:name\\here.wav", none_taken), "audio/odd-name-here.wav");
    assert_eq!(storage::free_audio_file(".wav", none_taken), "audio/audio.wav");
    let two_taken = |file: &str| ["audio/Vox.wav", "audio/Vox 2.wav"].contains(&file);
    assert_eq!(storage::free_audio_file("Vox.wav", two_taken), "audio/Vox 3.wav");
}

#[test]
fn a_file_copied_into_a_project_is_there_whole_with_no_unfinished_copy_beside_it() {
    let outside = scratch("outside");
    let project = scratch("project.saw");
    let chosen = outside.join("Vox.wav");
    std::fs::write(&chosen, b"the samples").unwrap();

    disk::copy_audio_in(&project, &chosen, "audio/Vox.wav").unwrap();

    let found = disk::audio_file_to_read(&project, "audio/Vox.wav").unwrap();
    assert_eq!(std::fs::read(found.path).unwrap(), b"the samples");
    let beside: Vec<_> = std::fs::read_dir(project.join("audio")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(beside, ["Vox.wav"]);
    assert!(chosen.exists());
}

#[cfg(unix)]
#[test]
fn audio_is_copied_into_a_project_only_through_folders_that_lie_inside_it() {
    let chosen_from = scratch("linked-chosen");
    let elsewhere = scratch("linked-elsewhere");
    let project = scratch("linked-project.saw");
    let chosen = chosen_from.join("my vocal.wav");
    std::fs::write(&chosen, b"the user's take").unwrap();
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(elsewhere.join("takes")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, project.join("audio")).unwrap();
    std::fs::create_dir_all(project.join("inside")).unwrap();
    std::os::unix::fs::symlink(project.join("inside"), project.join("also")).unwrap();

    let refused = disk::copy_audio_in(&project, &chosen, "audio/my vocal.wav").unwrap_err();
    let deeper = disk::copy_audio_in(&project, &chosen, "audio/takes/my vocal.wav").unwrap_err();
    let made_through = disk::copy_audio_in(&project, &chosen, "audio/new/my vocal.wav").unwrap_err();

    let words = "it could not be written: the audio could not be copied into the project: the audio folder lies outside the project folder";
    assert_eq!(refused.to_string(), words);
    assert_eq!(deeper.to_string(), words);
    assert_eq!(made_through.to_string(), words);
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>(), ["takes"]);
    assert_eq!(std::fs::read_dir(elsewhere.join("takes")).unwrap().count(), 0);
    disk::copy_audio_in(&project, &chosen, "also/my vocal.wav").unwrap();
    assert_eq!(std::fs::read(project.join("inside").join("my vocal.wav")).unwrap(), b"the user's take");
}
