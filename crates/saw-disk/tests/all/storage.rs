use crate::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use common::{BAR, C4, E4, EIGHTH, four_four};
use saw_core::storage::{self, ChatEntry, Lyrics, LyricsCard, LyricsSection, LyricsVersion, PastKindOfChange, PastProposal, PastSettingsChange, PastTrackChange, Speaker, StorageError};
use saw_core::{Clip, Command, Lyric, Note, Project, Sound, TimeSignature, TrackKind};
use saw_disk as disk;
use serde_json::json;

fn busy_project() -> Project {
    let mut p = Project::empty_with_track_named("Synth", TimeSignature::new(6, 8));
    let synth = p.tracks()[0].id;
    let bar = p.time_signature().ticks_per_bar();
    let note = |pitch, start_tick| Command::AddNote { track: synth, pitch, start_tick, duration_ticks: EIGHTH, velocity: 96, lyric: Lyric::NONE };
    p.apply(note(C4, 0)).unwrap();
    let deleted_so_the_ids_have_a_gap = p.apply(note(E4, EIGHTH)).unwrap();
    let hidden_beyond_the_shortened_end = 3 * bar + EIGHTH;
    p.apply(note(E4, hidden_beyond_the_shortened_end)).unwrap();
    p.apply(Command::DeleteNotes { notes: deleted_so_the_ids_have_a_gap }).unwrap();
    let bass = p.add_track("Bass");
    let to_the_end_of_bar_3 = 2 * bar;
    let clip = p.add_clip(Clip::midi(to_the_end_of_bar_3, vec![Note::new(36, 0, bar, 110)]).named("Bass"));
    p.place_clip(bass, clip, bar);
    p.apply(Command::SetLength { bars: 3 }).unwrap();
    p.apply(Command::SetLoop { start_tick: bar, end_tick: 2 * bar }).unwrap();
    p.apply(Command::SetTempo { bpm: 97.3 }).unwrap();
    p
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-storage-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn song_folder(test: &str) -> PathBuf {
    scratch(test).join("Song.saw")
}

fn says(from: storage::Speaker, text: &str) -> storage::ChatEntry {
    storage::ChatEntry::said(from, text)
}

fn file_names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

const REFUSED_AS_WOULD_NOT_OPEN_AGAIN: &str =
    "it could not be written: it would not open again, as it is damaged: a note in clip 2 has a length that is too long";

fn a_project_with_a_note_too_long_to_open_again() -> Project {
    let mut unopenable = four_four();
    let track = unopenable.add_track("Synth");
    let clip = unopenable.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, (1 << 40) + 1, 96)]));
    unopenable.place_clip(track, clip, 0);
    unopenable
}

fn chat_file_written_as(folder: &Path, text: &str) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("chat.json"), text).unwrap();
}

fn kind(kind: &str, notes: u32) -> PastKindOfChange {
    PastKindOfChange { kind: kind.to_string(), notes }
}

fn rows_of_the_busy_take() -> Vec<PastTrackChange> {
    vec![
        PastTrackChange { name: "Bass “low”".to_string(), notes: 8, kinds: vec![kind("new", 8)], summary: String::new() },
        PastTrackChange { name: "Drums".to_string(), notes: 4, kinds: vec![kind("moved", 3), kind("louder", 2)], summary: String::new() },
    ]
}

fn conversation_with_every_kind_of_entry_and_card() -> Vec<ChatEntry> {
    with_the_busy_take_broken_down_as(rows_of_the_busy_take())
}

fn with_the_busy_take_broken_down_as(tracks: Vec<PastTrackChange>) -> Vec<ChatEntry> {
    vec![
        says(Speaker::User, "make it busier\nand a bit faster"),
        ChatEntry {
            proposal: Some(PastProposal::Accepted { variation: Some("Busy".to_string()), added: 12, undone: false, tracks }),
            settings: vec![
                PastSettingsChange { changes: vec!["Tempo 120 → 126 bpm".to_string()], undone: false },
                PastSettingsChange { changes: vec!["Length 4 → 8 bars".to_string()], undone: true },
            ],
            ..says(Speaker::Claude, "Here are two takes; “quoted” text survives.")
        },
        ChatEntry { proposal: Some(PastProposal::Discarded), ..says(Speaker::Claude, "Another go.") },
        ChatEntry {
            proposal: Some(PastProposal::Accepted { variation: None, added: 1, undone: true, tracks: Vec::new() }),
            ..says(Speaker::Claude, "One note.")
        },
        says(Speaker::Notice, "The reply was cut off before it finished."),
    ]
}

fn one_card_of(changes: usize) -> Vec<ChatEntry> {
    let card = PastSettingsChange { changes: vec![String::new(); changes], undone: false };
    vec![ChatEntry { settings: vec![card], ..says(Speaker::Claude, "") }]
}

fn lyrics(title: &str, chorus: &[&str]) -> Lyrics {
    let section = |name: &str, lines: &[&str]| LyricsSection { name: name.to_string(), lines: lines.iter().map(|line| line.to_string()).collect() };
    Lyrics { title: title.to_string(), sections: vec![section("Verse", &["Late train home", ""]), section("Chorus", chorus)] }
}

#[test]
fn a_save_that_fails_midway_leaves_the_last_one_whole_and_nothing_behind() {
    let folder = song_folder("fails-midway");
    let in_the_way = folder.join("project.json");
    fs::create_dir_all(&in_the_way).unwrap();
    fs::write(in_the_way.join("kept.txt"), "kept").unwrap();

    let error = disk::save(&folder, &busy_project()).unwrap_err();

    assert!(matches!(error, StorageError::NotWritten(_)), "{error:?}");
    assert!(error.to_string().starts_with("it could not be written: "), "{error}");
    assert_eq!(fs::read_to_string(in_the_way.join("kept.txt")).unwrap(), "kept");
    assert_eq!(file_names_in(&folder), ["project.json"]);
}

#[test]
fn a_project_is_saved_as_a_folder_and_opened_from_it() {
    let folder = scratch("round-trip").join("My Song.saw");
    let p = busy_project();
    disk::save(&folder, &p).unwrap();

    assert_eq!(fs::read_to_string(folder.join("project.json")).unwrap(), p.to_file_text());
    assert_eq!(disk::open(&folder).unwrap(), p);
    assert_eq!(storage::project_name(&folder), "My Song");
}

#[test]
fn saving_again_replaces_the_file_and_leaves_nothing_else_behind() {
    let folder = song_folder("in-place");
    disk::save(&folder, &busy_project()).unwrap();
    let kept_beside_the_project = folder.join("chat.json");
    fs::write(kept_beside_the_project, "kept").unwrap();
    let demo = Project::demo();
    disk::save(&folder, &demo).unwrap();

    assert_eq!(disk::open(&folder).unwrap(), demo);
    assert_eq!(file_names_in(&folder), ["chat.json", "project.json"]);
}

#[test]
fn a_missing_folder_cannot_be_opened() {
    let root = scratch("not-projects-missing");
    assert_eq!(disk::open(&root.join("Nowhere.saw")).unwrap_err(), StorageError::NotAProject);
}

#[test]
fn an_empty_folder_cannot_be_opened() {
    let root = scratch("not-projects-empty");
    let empty = root.join("Empty.saw");
    fs::create_dir_all(&empty).unwrap();
    assert_eq!(disk::open(&empty).unwrap_err(), StorageError::NotAProject);
}

#[test]
fn a_plain_file_named_like_a_project_cannot_be_opened() {
    let root = scratch("not-projects-file");
    fs::create_dir_all(&root).unwrap();
    let file = root.join("File.saw");
    fs::write(&file, "text").unwrap();
    assert_eq!(disk::open(&file).unwrap_err(), StorageError::NotAProject);
}

#[test]
fn a_project_file_that_is_a_folder_could_not_be_read() {
    let root = scratch("bad-files-odd");
    let odd = root.join("Odd.saw");
    fs::create_dir_all(odd.join("project.json")).unwrap();
    let error = disk::open(&odd).unwrap_err();
    assert!(matches!(error, StorageError::NotRead(_)), "{error:?}");
    assert!(error.to_string().starts_with("it could not be read: "), "{error}");
}

#[test]
fn a_save_that_cannot_be_written_says_so() {
    let root = scratch("unwritable");
    fs::create_dir_all(&root).unwrap();
    let plain_file_where_the_folder_should_go = root.join("Taken.saw");
    fs::write(&plain_file_where_the_folder_should_go, "a file, not a folder").unwrap();
    let error = disk::save(&plain_file_where_the_folder_should_go, &busy_project()).unwrap_err();
    assert!(matches!(error, StorageError::NotWritten(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "it could not be written: there is a file of that name, which is not a project folder"
    );
    assert_eq!(fs::read_to_string(&plain_file_where_the_folder_should_go).unwrap(), "a file, not a folder");
}

#[test]
fn the_last_project_is_remembered_until_forgotten_though_the_markers_folder_is_not_made_yet() {
    let marker = scratch("last-project").join("config").join("last-project.txt");
    assert_eq!(disk::last_project(&marker), None);

    let folder = PathBuf::from("/Users/someone/Music/SAW/My Song.saw");
    disk::remember_last(&marker, &folder);
    assert_eq!(disk::last_project(&marker), Some(folder));

    let another = PathBuf::from("/Volumes/Work/Other.saw");
    disk::remember_last(&marker, &another);
    assert_eq!(disk::last_project(&marker), Some(another));

    disk::forget_last(&marker);
    assert_eq!(disk::last_project(&marker), None);
}

#[test]
fn forgetting_the_last_project_twice_is_harmless() {
    let marker = scratch("last-project-forgotten-twice").join("config").join("last-project.txt");
    disk::remember_last(&marker, &PathBuf::from("/Volumes/Work/Other.saw"));
    disk::forget_last(&marker);

    disk::forget_last(&marker);
    assert_eq!(disk::last_project(&marker), None);
}

#[test]
fn an_empty_marker_names_no_project() {
    let marker = scratch("empty-marker").join("last-project.txt");
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    fs::write(&marker, "  \n").unwrap();
    assert_eq!(disk::last_project(&marker), None);
}

#[cfg(unix)]
const BOTH_FILES: [&str; 2] = ["project.json", "chat.json"];

#[cfg(unix)]
fn saved_with_an_empty_chat(test: &str) -> PathBuf {
    let folder = song_folder(test);
    disk::save(&folder, &busy_project()).unwrap();
    common::save_chat(&folder, &[], &[]).unwrap();
    folder
}

#[cfg(unix)]
fn link_beside_the_folder(folder: &Path, entry: &str, outside: &str) -> PathBuf {
    let target = folder.parent().unwrap().join(outside);
    std::os::unix::fs::symlink(Path::new("..").join(outside), folder.join(entry)).unwrap();
    target
}

#[cfg(unix)]
#[test]
fn a_save_writes_inside_the_folder_whatever_is_left_at_its_unfinished_name() {
    let folder = saved_with_an_empty_chat("unfinished-name-is-a-link");
    let kept = link_beside_the_folder(&folder, "project.json.saving", "kept.txt");
    fs::write(&kept, "left alone\n").unwrap();
    let never_made = link_beside_the_folder(&folder, "chat.json.saving", "never-made.txt");

    disk::save(&folder, &busy_project()).unwrap();
    common::save_chat(&folder, &[], &[]).unwrap();

    assert_eq!(fs::read_to_string(&kept).unwrap(), "left alone\n");
    assert!(!never_made.exists());
    for file in BOTH_FILES {
        assert!(fs::symlink_metadata(folder.join(file)).unwrap().file_type().is_file(), "{file}");
    }
    assert_eq!(disk::open(&folder).unwrap(), busy_project());
    assert_eq!(file_names_in(&folder), ["chat.json", "project.json"]);
}

#[cfg(unix)]
fn answered_without_waiting<T: Send + 'static>(pipe: &Path, read: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || send.send(read()));
    answer.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or_else(|_| {
        let _ = fs::OpenOptions::new().write(true).open(pipe);
        panic!("the read waited for something to write to {}", pipe.display())
    })
}

#[cfg(unix)]
fn make_pipe(at: &Path) {
    let _ = fs::remove_file(at);
    assert!(std::process::Command::new("mkfifo").arg(at).status().unwrap().success());
}

#[cfg(unix)]
#[test]
fn a_project_or_chat_file_that_is_a_pipe_is_refused_without_waiting() {
    let folder = song_folder("file-is-a-pipe");
    disk::save(&folder, &busy_project()).unwrap();
    let chat = folder.join("chat.json");
    make_pipe(&chat);
    let reading = folder.clone();
    let error = answered_without_waiting(&chat, move || common::open_chat_beside_no_drums(&reading)).unwrap_err();
    assert_eq!(error.to_string(), "it could not be read: the chat file is not an ordinary file");

    let project = folder.join("project.json");
    make_pipe(&project);
    let reading = folder.clone();
    let error = answered_without_waiting(&project, move || disk::open(&reading)).unwrap_err();
    assert_eq!(error.to_string(), "it could not be read: the project file is not an ordinary file");
}

#[cfg(unix)]
#[test]
fn a_project_or_chat_file_that_links_to_a_device_is_refused() {
    let folder = song_folder("file-links-to-a-device");
    fs::create_dir_all(&folder).unwrap();
    for file in BOTH_FILES {
        std::os::unix::fs::symlink("/dev/null", folder.join(file)).unwrap();
    }
    assert!(matches!(disk::open(&folder), Err(StorageError::NotRead(_))));
    assert!(matches!(common::open_chat_beside_no_drums(&folder), Err(StorageError::NotRead(_))));
}

#[cfg(unix)]
#[test]
fn a_project_or_chat_file_that_links_to_an_ordinary_file_in_its_folder_opens_as_before() {
    let folder = saved_with_an_empty_chat("file-links-to-a-file");
    fs::create_dir_all(folder.join("kept")).unwrap();
    for file in BOTH_FILES {
        fs::rename(folder.join(file), folder.join("kept").join(file)).unwrap();
        std::os::unix::fs::symlink(Path::new("kept").join(file), folder.join(file)).unwrap();
    }
    assert_eq!(disk::open(&folder).unwrap(), busy_project());
    assert_eq!(common::open_chat_beside_no_drums(&folder).unwrap().entries, []);
}

#[cfg(unix)]
#[test]
fn a_project_folder_reached_through_a_link_opens_as_before() {
    let folder = saved_with_an_empty_chat("folder-through-a-link");
    let linked = folder.parent().unwrap().join("Linked.saw");
    std::os::unix::fs::symlink("Song.saw", &linked).unwrap();
    assert_eq!(disk::open(&linked).unwrap(), busy_project());
    assert_eq!(common::open_chat_beside_no_drums(&linked).unwrap().entries, []);
}

#[cfg(unix)]
fn set_mode(folder: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
fn done_in_a_folder_that_can_be_written_but_not_opened<T>(folder: &Path, work: impl FnOnce() -> T) -> T {
    const WRITE_AND_SEARCH_BUT_NOT_READ: u32 = 0o300;
    const OWNER_MAY_DO_ANYTHING: u32 = 0o700;
    set_mode(folder, WRITE_AND_SEARCH_BUT_NOT_READ);
    let done = work();
    set_mode(folder, OWNER_MAY_DO_ANYTHING);
    done
}

#[cfg(unix)]
#[test]
fn a_save_that_cannot_sync_its_folder_after_moving_the_file_into_place_is_reported_as_not_written() {
    let folder = song_folder("folder-cannot-be-synced");
    disk::save(&folder, &Project::new(90.0, TimeSignature::new(3, 4))).unwrap();
    common::save_chat(&folder, &[], &[]).unwrap();
    let conversation = [says(storage::Speaker::User, "Synced?")];

    let [project_saved, chat_saved] = done_in_a_folder_that_can_be_written_but_not_opened(&folder, || {
        [disk::save(&folder, &busy_project()), common::save_chat(&folder, &conversation, &[])]
    });

    for saved in [project_saved, chat_saved] {
        let error = saved.unwrap_err();
        assert!(matches!(error, StorageError::NotWritten(_)), "{error:?}");
        assert!(error.to_string().starts_with("it could not be written: "), "{error}");
    }
    assert_eq!(disk::open(&folder).unwrap(), busy_project());
    assert_eq!(common::open_chat_beside_no_drums(&folder).unwrap().entries, conversation);
    assert_eq!(file_names_in(&folder), ["chat.json", "project.json"]);
}

#[cfg(unix)]
#[test]
fn a_project_or_chat_file_that_links_out_of_its_folder_is_not_read_and_a_save_keeps_none_of_it() {
    let root = scratch("links-out-of-the-folder");
    let other = root.join("Other.saw");
    let mut theirs = busy_project();
    theirs.apply(Command::AddTrack { name: "Private".to_string(), kind: TrackKind::Instrument(Sound::Synth) }).unwrap();
    disk::save(&other, &theirs).unwrap();
    let private = vec![says(storage::Speaker::User, "my own words")];
    common::save_chat(&other, &private, &[]).unwrap();
    let kept = (fs::read(other.join("project.json")).unwrap(), fs::read(other.join("chat.json")).unwrap());
    let shared = root.join("Shared.saw");
    fs::create_dir_all(&shared).unwrap();
    for file in BOTH_FILES {
        std::os::unix::fs::symlink(Path::new("..").join("Other.saw").join(file), shared.join(file)).unwrap();
    }

    assert_eq!(disk::open(&shared).unwrap_err().to_string(), "it could not be read: the project file lies outside the project folder");
    assert_eq!(common::open_chat_beside_no_drums(&shared).unwrap_err().to_string(), "it could not be read: the chat file lies outside the project folder");

    common::save_chat(&shared, &[], &[]).unwrap();
    disk::save(&shared, &busy_project()).unwrap();
    for file in BOTH_FILES {
        assert!(fs::symlink_metadata(shared.join(file)).unwrap().is_file());
        let text = fs::read_to_string(shared.join(file)).unwrap();
        assert!(!text.contains("Private") && !text.contains("my own words"), "{text}");
    }
    assert_eq!((fs::read(other.join("project.json")).unwrap(), fs::read(other.join("chat.json")).unwrap()), kept);
}

#[test]
fn a_project_or_chat_file_larger_than_saw_reads_is_refused_before_it_is_read() {
    let folder = song_folder("file-too-large");
    disk::save(&folder, &busy_project()).unwrap();
    let sparse = |file: &str, bytes: u64| fs::File::create(folder.join(file)).unwrap().set_len(bytes).unwrap();
    sparse("project.json", (64 << 20) + 1);
    sparse("chat.json", (64 << 20) + 1);
    assert_eq!(
        disk::open(&folder).unwrap_err().to_string(),
        "it could not be read: the project file is larger than the 64 MiB SAW reads"
    );
    assert_eq!(
        common::open_chat_beside_no_drums(&folder).unwrap_err().to_string(),
        "it could not be read: the chat file is larger than the 64 MiB SAW reads"
    );
}

#[test]
fn a_chat_too_large_to_read_again_is_not_saved_and_the_saved_one_is_kept() {
    let folder = song_folder("chat-too-large-to-save");
    common::save_chat(&folder, &[], &[]).unwrap();
    let kept = fs::read(folder.join("chat.json")).unwrap();
    let long = says(storage::Speaker::User, &"a".repeat(64 << 20));

    let error = common::save_chat(&folder, &[long], &[]).unwrap_err();

    assert!(matches!(error, StorageError::NotWritten(_)), "{error:?}");
    assert_eq!(fs::read(folder.join("chat.json")).unwrap(), kept);
    assert_eq!(file_names_in(&folder), ["chat.json"]);
}

#[test]
fn a_project_that_would_not_open_again_is_not_saved_and_the_saved_one_is_kept() {
    let folder = song_folder("would-not-open-again");
    disk::save(&folder, &busy_project()).unwrap();
    let kept = fs::read(folder.join("project.json")).unwrap();

    let error = disk::save(&folder, &a_project_with_a_note_too_long_to_open_again()).unwrap_err();

    assert_eq!(error.to_string(), REFUSED_AS_WOULD_NOT_OPEN_AGAIN);
    assert_eq!(fs::read(folder.join("project.json")).unwrap(), kept);
    assert_eq!(file_names_in(&folder), ["project.json"]);
}

fn plant_a_folder(at: &Path) {
    fs::create_dir_all(at).unwrap();
    fs::write(at.join("inside.txt"), "left alone\n").unwrap();
}

fn left_alone(at: &Path) -> bool {
    fs::read_to_string(at.join("inside.txt")).is_ok_and(|text| text == "left alone\n")
}

#[test]
fn a_save_steps_past_a_folder_at_its_unfinished_name_and_leaves_that_folder_alone() {
    let folder = song_folder("unfinished-name-is-a-folder");
    disk::save(&folder, &busy_project()).unwrap();
    let in_the_way = ["project.json.saving", "chat.json.saving"].map(|name| folder.join(name));
    in_the_way.iter().for_each(|at| plant_a_folder(at));
    let conversation = vec![says(storage::Speaker::User, "Kept?")];

    disk::save(&folder, &busy_project()).unwrap();
    common::save_chat(&folder, &conversation, &[]).unwrap();

    assert_eq!(disk::open(&folder).unwrap(), busy_project());
    assert_eq!(common::open_chat_beside_no_drums(&folder).unwrap().entries, conversation);
    assert!(in_the_way.iter().all(|at| left_alone(at)));
    assert_eq!(file_names_in(&folder), ["chat.json", "chat.json.saving", "project.json", "project.json.saving"]);
}

#[test]
fn a_save_onto_a_folder_at_the_files_own_name_is_refused_naming_the_folder_in_the_way() {
    let folder = song_folder("file-name-is-a-folder");
    disk::save(&folder, &busy_project()).unwrap();
    plant_a_folder(&folder.join("chat.json"));

    let error = common::save_chat(&folder, &[], &[]).unwrap_err();

    assert_eq!(
        error.to_string(),
        "it could not be written: a folder named chat.json is in the way in the project folder; move it and save again"
    );
    assert!(left_alone(&folder.join("chat.json")));
    assert_eq!(file_names_in(&folder), ["chat.json", "project.json"]);
}

#[test]
fn a_save_with_folders_at_every_unfinished_name_it_tries_is_refused_saying_so_and_keeps_the_file_it_had() {
    let folder = song_folder("every-unfinished-name-is-a-folder");
    disk::save(&folder, &busy_project()).unwrap();
    let in_the_way: Vec<PathBuf> = std::iter::once("project.json.saving".to_string())
        .chain((1..8).map(|n| format!("project.json.saving-{n}")))
        .map(|name| folder.join(name))
        .collect();
    in_the_way.iter().for_each(|at| plant_a_folder(at));

    let error = disk::save(&folder, &Project::new(90.0, TimeSignature::new(3, 4))).unwrap_err();

    assert_eq!(
        error.to_string(),
        "it could not be written: folders named project.json.saving and project.json.saving-1 to -7 are in the way in the project folder; move them and save again"
    );
    assert_eq!(disk::open(&folder).unwrap(), busy_project());
    assert!(in_the_way.iter().all(|at| left_alone(at)));
}

#[cfg(unix)]
fn folder_with_audio(test: &str) -> PathBuf {
    let folder = song_folder(test);
    fs::create_dir_all(folder.join("audio")).unwrap();
    fs::write(folder.join("audio").join("take.wav"), "a take").unwrap();
    folder
}

#[cfg(unix)]
#[test]
fn an_audio_file_that_is_a_pipe_or_links_to_one_is_refused_without_waiting() {
    let folder = folder_with_audio("audio-is-a-pipe");
    let pipe = folder.join("audio").join("pipe.wav");
    make_pipe(&pipe);
    std::os::unix::fs::symlink("pipe.wav", folder.join("audio").join("to-the-pipe.wav")).unwrap();

    for file in ["audio/pipe.wav", "audio/to-the-pipe.wav"] {
        let reading = folder.clone();
        let refused = answered_without_waiting(&pipe, move || disk::audio_file_to_read(&reading, file)).unwrap_err();
        assert_eq!(refused.to_string(), "the audio file is not an ordinary file", "{file}");
    }
}

#[cfg(unix)]
#[test]
fn an_audio_file_that_links_outside_the_project_folder_is_refused() {
    let folder = folder_with_audio("audio-links-outside");
    fs::write(folder.parent().unwrap().join("elsewhere.wav"), "not the project's").unwrap();
    std::os::unix::fs::symlink(Path::new("..").join("..").join("elsewhere.wav"), folder.join("audio").join("linked.wav")).unwrap();

    let refused = disk::audio_file_to_read(&folder, "audio/linked.wav").unwrap_err();

    assert_eq!(refused.to_string(), "the audio file lies outside the project folder");
}

#[cfg(unix)]
#[test]
fn an_audio_file_inside_the_folder_is_found_at_its_resolved_path_and_every_name_for_it_is_one_file() {
    let folder = folder_with_audio("audio-names-for-one-file");
    let audio = folder.join("audio");
    std::os::unix::fs::symlink("take.wav", audio.join("linked.wav")).unwrap();
    fs::hard_link(audio.join("take.wav"), audio.join("hard-linked.wav")).unwrap();
    fs::write(audio.join("other.wav"), "another take").unwrap();
    let take = disk::audio_file_to_read(&folder, "audio/take.wav").unwrap();

    assert_eq!(take.path, fs::canonicalize(audio.join("take.wav")).unwrap());
    assert_eq!(disk::audio_file_to_read(&folder, "audio/linked.wav").unwrap(), take);
    assert_eq!(disk::audio_file_to_read(&folder, "audio/hard-linked.wav").unwrap().identity, take.identity);
    assert_ne!(disk::audio_file_to_read(&folder, "audio/other.wav").unwrap().identity, take.identity);
}


#[test]
fn a_conversation_is_saved_beside_the_project_and_comes_back_exactly_leaving_the_project_alone() {
    let folder = song_folder("chat-round-trip");
    disk::save(&folder, &busy_project()).unwrap();
    common::save_chat(&folder, &conversation_with_every_kind_of_entry_and_card(), &[]).unwrap();

    assert_eq!(common::open_chat_beside_no_drums(&folder).unwrap().entries, conversation_with_every_kind_of_entry_and_card());
    assert_eq!(disk::open(&folder).unwrap(), busy_project());
}

#[test]
fn lyrics_cards_kept_in_a_version_3_chat_file_join_the_projects_lyrics_made_when_the_file_was_written_with_the_users_edit_as_a_version() {
    let folder = song_folder("chat-v3-lyrics");
    let claudes = lyrics("Night Line", &["Hold on"]);
    let yours = lyrics("Night Line", &["Hold on, “hold” on"]);
    let unedited = lyrics("Day Line", &["Let go"]);
    let card = |claudes: &Lyrics, yours: &Lyrics| json!({ "claudes": claudes, "yours": yours });
    let entries = json!([
        { "from": "user", "text": "words please" },
        { "from": "claude", "text": "Two goes.", "lyrics": [card(&claudes, &yours), card(&unedited, &unedited)] },
    ]);
    chat_file_written_as(&folder, &serde_json::to_string(&json!({ "format": "saw-chat", "version": 3, "entries": entries })).unwrap());

    let opened = common::open_chat_beside_no_drums(&folder).unwrap();

    assert_eq!(opened.entries[1].lyrics, [1, 2]);
    let made = opened.lyrics[0].made;
    let written = fs::metadata(folder.join("chat.json")).unwrap().modified().unwrap().duration_since(SystemTime::UNIX_EPOCH).unwrap();
    assert_eq!(u128::from(made), written.as_millis());
    assert_eq!(common::open_chat_beside_no_drums(&folder).unwrap().lyrics, opened.lyrics);
    let edit = LyricsVersion { saved: made, lyrics: yours.clone() };
    assert_eq!(
        opened.lyrics,
        [LyricsCard { id: 1, made, claudes, yours, versions: vec![edit] }, LyricsCard { id: 2, made, claudes: unedited.clone(), yours: unedited, versions: Vec::new() }]
    );
}

#[test]
fn a_project_with_no_chat_file_has_an_empty_conversation() {
    let folder = song_folder("chat-none");
    disk::save(&folder, &busy_project()).unwrap();
    assert_eq!(common::open_chat_beside_no_drums(&folder).unwrap().entries, Vec::new());
}

#[test]
fn saving_an_empty_conversation_empties_the_saved_one() {
    let folder = song_folder("chat-cleared");
    common::save_chat(&folder, &conversation_with_every_kind_of_entry_and_card(), &[]).unwrap();
    common::save_chat(&folder, &[], &[]).unwrap();
    assert_eq!(common::open_chat_beside_no_drums(&folder).unwrap().entries, Vec::new());
}

#[test]
fn a_chat_holding_more_than_saw_shows_is_not_saved_and_the_saved_one_is_kept() {
    let folder = song_folder("chat-too-many-to-save");
    common::save_chat(&folder, &conversation_with_every_kind_of_entry_and_card(), &[]).unwrap();
    let kept = fs::read(folder.join("chat.json")).unwrap();

    let error = common::save_chat(&folder, &one_card_of(storage::MAX_CHAT_ITEMS), &[]).unwrap_err();

    assert_eq!(error.to_string(), "it could not be written: the conversation holds more than the 50000 messages, cards, changes and notes SAW shows");
    assert_eq!(fs::read(folder.join("chat.json")).unwrap(), kept);
    assert_eq!(file_names_in(&folder), ["chat.json"]);
}

#[test]
fn a_chat_file_that_cannot_be_read_is_refused_as_unreadable() {
    let folder = song_folder("chat-unreadable");
    fs::create_dir_all(folder.join("chat.json")).unwrap();
    let error = common::open_chat_beside_no_drums(&folder).unwrap_err();
    assert!(matches!(error, StorageError::NotRead(_)), "{error:?}");
    assert!(error.to_string().starts_with("it could not be read: "), "{error}");
}

#[test]
fn a_chat_in_a_folder_that_is_a_file_cannot_be_read_unlike_its_project() {
    let root = scratch("chat-in-a-file");
    fs::create_dir_all(&root).unwrap();
    let file = root.join("File.saw");
    fs::write(&file, "text").unwrap();
    let error = common::open_chat_beside_no_drums(&file).unwrap_err();
    assert!(matches!(error, StorageError::NotRead(_)), "{error:?}");
    assert_eq!(disk::open(&file).unwrap_err(), StorageError::NotAProject);
}

#[cfg(target_os = "macos")]
#[test]
fn an_audio_file_named_in_another_letter_case_is_the_same_file() {
    let folder = folder_with_audio("audio-in-another-case");

    let as_named = disk::audio_file_to_read(&folder, "audio/take.wav").unwrap();

    assert_eq!(disk::audio_file_to_read(&folder, "audio/TAKE.wav").unwrap(), as_named);
}
