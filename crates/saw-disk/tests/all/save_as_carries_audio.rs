use crate::common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{BAR, four_four_bars_long};
use saw_disk as disk;
use saw_core::storage;
use saw_core::{AudioSource, Clip, ClipId, Note, Project, TrackKind};

const TAKE: &str = "audio/take 1.wav";
const SECOND_TAKE: &str = "audio/more/take 2.wav";
const RATE: u32 = 44_100;

fn source(file: &str) -> AudioSource {
    AudioSource { file: file.to_string(), start_frame: 0, frames: u64::from(RATE), rate: RATE, trimmed_frames: 0 }
}

fn bytes_of(file: &str) -> Vec<u8> {
    format!("the samples of {file}").into_bytes()
}

struct WithTakes {
    project: Project,
    first: ClipId,
    second: ClipId,
}

fn two_takes_in_two_folders() -> WithTakes {
    let mut project = four_four_bars_long(4);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let first = project.add_clip(Clip::audio(BAR, source(TAKE)).named("Take 1"));
    project.place_clip(vocals, first, BAR);
    let second = project.add_clip(Clip::audio(BAR, source(SECOND_TAKE)).named("Take 2"));
    project.place_clip(vocals, second, 3 * BAR);
    WithTakes { project, first, second }
}

fn scratch(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-save-as-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn put(folder: &Path, file: &str) {
    let path = disk::audio_file_in(folder, file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes_of(file)).unwrap();
}

fn saved_with_its_audio(folder: &Path, project: &Project, files: &[&str]) {
    disk::save(folder, project).unwrap();
    files.iter().for_each(|file| put(folder, file));
}

fn read_back(folder: &Path, file: &str) -> Vec<u8> {
    fs::read(disk::audio_file_to_read(folder, file).unwrap().path).unwrap()
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn after_save_as_and_the_old_folder_deleted_the_project_reopens_with_its_audio() {
    let scratch = scratch("carried");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let takes = two_takes_in_two_folders();
    saved_with_its_audio(&old, &takes.project, &[TAKE, SECOND_TAKE]);

    disk::save_carrying_audio(Some(&old), &new, &takes.project).unwrap();
    fs::remove_dir_all(&old).unwrap();
    let reopened = disk::open(&new).unwrap();

    assert_eq!(reopened, takes.project);
    assert_eq!(reopened.clip(takes.first).unwrap().audio_source(), Some(&source(TAKE)));
    assert_eq!(reopened.clip(takes.second).unwrap().audio_source(), Some(&source(SECOND_TAKE)));
    assert_eq!(read_back(&new, TAKE), bytes_of(TAKE));
    assert_eq!(read_back(&new, SECOND_TAKE), bytes_of(SECOND_TAKE));
}

#[test]
fn a_copy_that_fails_leaves_no_project_file_in_the_new_folder() {
    let scratch = scratch("missing-take");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let takes = two_takes_in_two_folders();
    saved_with_its_audio(&old, &takes.project, &[TAKE]);

    let refused = disk::save_carrying_audio(Some(&old), &new, &takes.project).unwrap_err();

    assert!(refused.to_string().starts_with(&format!("it could not be written: the audio file {SECOND_TAKE} could not be copied: ")), "{refused}");
    assert!(!new.join(storage::PROJECT_FILE).exists());
}

fn too_large_to_save(mut project: Project) -> Project {
    let synth = project.add_track("Synth");
    let hidden_past_its_end = (0..600_000).map(|_| Note::new(60, BAR, 1, 100)).collect();
    let clip = project.add_clip(Clip::midi(BAR, hidden_past_its_end));
    project.place_clip(synth, clip, 0);
    project
}

#[test]
fn a_project_too_large_to_save_is_refused_before_any_audio_is_copied_into_the_new_folder() {
    let scratch = scratch("too-large");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let takes = two_takes_in_two_folders();
    saved_with_its_audio(&old, &takes.project, &[TAKE, SECOND_TAKE]);

    let refused = disk::save_carrying_audio(Some(&old), &new, &too_large_to_save(takes.project)).unwrap_err();

    assert_eq!(refused.to_string(), "it could not be written: the project file is larger than the 64 MiB SAW reads");
    assert!(!new.exists());
}

#[test]
fn a_folder_in_the_way_of_a_copy_leaves_the_project_file_there_before_unchanged() {
    let scratch = scratch("folder-in-the-way");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Other.saw"));
    let takes = two_takes_in_two_folders();
    saved_with_its_audio(&old, &takes.project, &[TAKE, SECOND_TAKE]);
    let before = four_four_bars_long(2);
    disk::save(&new, &before).unwrap();
    fs::create_dir_all(disk::audio_file_in(&new, SECOND_TAKE)).unwrap();

    let refused = disk::save_carrying_audio(Some(&old), &new, &takes.project).unwrap_err();

    assert!(refused.to_string().contains(SECOND_TAKE), "{refused}");
    assert_eq!(disk::open(&new).unwrap(), before);
}

#[test]
fn a_copy_lands_whole_under_its_name_with_nothing_left_beside_it() {
    let scratch = scratch("nothing-beside");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let takes = two_takes_in_two_folders();
    saved_with_its_audio(&old, &takes.project, &[TAKE, SECOND_TAKE]);

    disk::save_carrying_audio(Some(&old), &new, &takes.project).unwrap();

    assert_eq!(names_in(&new.join("audio")), vec!["more", "take 1.wav"]);
    assert_eq!(names_in(&new.join("audio").join("more")), vec!["take 2.wav"]);
}

#[test]
fn saving_again_in_the_same_folder_copies_nothing_and_writes_the_project() {
    let scratch = scratch("same-folder");
    let folder = scratch.join("Song.saw");
    let takes = two_takes_in_two_folders();
    saved_with_its_audio(&folder, &four_four_bars_long(2), &[TAKE, SECOND_TAKE]);
    let the_same_folder_another_way = scratch.join(".").join("Song.saw");

    disk::save_carrying_audio(Some(&the_same_folder_another_way), &folder, &takes.project).unwrap();

    assert_eq!(disk::open(&folder).unwrap(), takes.project);
    assert_eq!(read_back(&folder, TAKE), bytes_of(TAKE));
    assert_eq!(names_in(&folder.join("audio")), vec!["more", "take 1.wav"]);
}

#[test]
fn a_first_save_has_nowhere_to_carry_audio_from_and_writes_the_project() {
    let folder = scratch("first-save").join("Song.saw");
    let takes = two_takes_in_two_folders();

    disk::save_carrying_audio(None, &folder, &takes.project).unwrap();

    assert_eq!(disk::open(&folder).unwrap(), takes.project);
}

#[test]
fn a_project_whose_audio_file_is_gone_still_opens_and_saved_in_place_keeps_naming_it() {
    let folder = scratch("gone").join("Song.saw");
    let takes = two_takes_in_two_folders();
    saved_with_its_audio(&folder, &takes.project, &[TAKE, SECOND_TAKE]);
    fs::remove_file(disk::audio_file_in(&folder, TAKE)).unwrap();

    let opened = disk::open(&folder).unwrap();
    disk::save_carrying_audio(Some(&folder), &folder, &opened).unwrap();
    let reopened = disk::open(&folder).unwrap();

    assert!(disk::audio_file_to_read(&folder, TAKE).is_err());
    assert_eq!(reopened, takes.project);
    assert_eq!(reopened.clip(takes.first).unwrap().audio_source(), Some(&source(TAKE)));
    put(&folder, TAKE);
    assert_eq!(read_back(&folder, TAKE), bytes_of(TAKE));
}

fn a_take_a_bar_naming(files: &[impl AsRef<str>]) -> Project {
    let mut project = four_four_bars_long(files.len() as u32);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    for (file, bar) in files.iter().zip(0..) {
        let clip = project.add_clip(Clip::audio(BAR, source(file.as_ref())).named(&format!("Take {bar}")));
        project.place_clip(vocals, clip, bar * BAR);
    }
    project
}

fn one_file_under_many_names(names: usize) -> (Project, Vec<String>) {
    let files: Vec<String> = (0..names).map(|n| format!("audio/name {n}.wav")).collect();
    (a_take_a_bar_naming(&files), files)
}

#[cfg(unix)]
fn ordinary_files_and_their_bytes(folder: &Path) -> (usize, u64) {
    use std::os::unix::fs::MetadataExt;
    let mut inodes = std::collections::HashSet::new();
    let entries = fs::read_dir(folder).unwrap().map(|entry| fs::symlink_metadata(entry.unwrap().path()).unwrap());
    let ordinary: Vec<fs::Metadata> = entries.filter(fs::Metadata::is_file).collect();
    let bytes = ordinary.iter().filter(|found| inodes.insert(found.ino())).map(fs::Metadata::len).sum();
    (ordinary.len(), bytes)
}

#[cfg(unix)]
#[test]
fn every_name_for_one_audio_file_is_carried_as_one_copy_on_disk() {
    let scratch = scratch("one-file-many-names");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let (project, files) = one_file_under_many_names(60);
    disk::save(&old, &project).unwrap();
    put(&old, &files[0]);
    std::os::unix::fs::symlink("name 0.wav", disk::audio_file_in(&old, &files[1])).unwrap();
    for file in &files[2..] {
        fs::hard_link(disk::audio_file_in(&old, &files[0]), disk::audio_file_in(&old, file)).unwrap();
    }
    let opened = disk::open(&old).unwrap();

    disk::save_carrying_audio(Some(&old), &new, &opened).unwrap();

    assert_eq!(ordinary_files_and_their_bytes(&new.join("audio")), (60, bytes_of(&files[0]).len() as u64));
    for file in &files {
        assert_eq!(read_back(&new, file), bytes_of(&files[0]), "{file}");
    }
    assert_eq!(disk::open(&new).unwrap(), project);
}

#[cfg(target_os = "macos")]
#[test]
fn names_of_one_audio_file_in_other_letter_cases_are_carried_as_the_one_file() {
    let scratch = scratch("one-file-letter-cases");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let project = a_take_a_bar_naming(&["audio/take.wav", "audio/TAKE.wav", "audio/Take.wav"]);
    saved_with_its_audio(&old, &project, &["audio/take.wav"]);

    disk::save_carrying_audio(Some(&old), &new, &project).unwrap();

    assert_eq!(names_in(&new.join("audio")), vec!["take.wav"]);
    assert_eq!(read_back(&new, "audio/Take.wav"), bytes_of("audio/take.wav"));
}

#[test]
fn a_file_two_clips_play_is_carried_once() {
    let scratch = scratch("two-clips-one-file");
    let (old, new) = (scratch.join("Song.saw"), scratch.join("Song copy.saw"));
    let mut takes = two_takes_in_two_folders();
    let vocals = takes.project.tracks().iter().find(|track| track.kind == TrackKind::Audio).unwrap().id;
    let again = takes.project.add_clip(Clip::audio(BAR, source(TAKE)).named("Take 1 again"));
    takes.project.place_clip(vocals, again, 2 * BAR);
    saved_with_its_audio(&old, &takes.project, &[TAKE, SECOND_TAKE]);

    disk::save_carrying_audio(Some(&old), &new, &takes.project).unwrap();

    assert_eq!(names_in(&new.join("audio")), ["more", "take 1.wav"]);
    assert_eq!(disk::open(&new).unwrap().clip(again).unwrap().audio_source(), Some(&source(TAKE)));
    assert_eq!(read_back(&new, TAKE), bytes_of(TAKE));
}
