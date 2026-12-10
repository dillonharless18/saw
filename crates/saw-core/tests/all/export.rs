use std::fs;
use std::path::PathBuf;

use saw_core::export::{ReverbStemToWrite, SilentTracks, StemToWrite, export_midi, export_of, midi_file_name, stem_file_name};
use saw_core::storage::StorageError;
use saw_core::{Automated, Command, CurveEdit, Project, Sound, TimeSignature, TrackId, TrackKind, TrackSetting, midi_file};

fn scratch(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-export-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder.join("Song Export")
}

fn names_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn an_export_writes_the_projects_midi_file_named_after_it_into_a_folder_it_makes() {
    let folder = scratch("written");
    let project = Project::demo();

    let written = export_midi(&folder, &project, "Song").unwrap();

    assert_eq!(written, folder.join("Song.mid"));
    assert_eq!(fs::read(&written).unwrap(), midi_file(&project, "Song"));
    assert_eq!(names_in(&folder), ["Song.mid"]);
}

#[test]
fn an_export_again_replaces_its_file_and_leaves_everything_else_in_the_folder_alone() {
    let folder = scratch("again");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Song.mid"), b"an older export").unwrap();
    fs::write(folder.join("notes.txt"), b"mine").unwrap();
    let project = Project::demo();

    export_midi(&folder, &project, "Song").unwrap();

    assert_eq!(fs::read(folder.join("Song.mid")).unwrap(), midi_file(&project, "Song"));
    assert_eq!(fs::read(folder.join("notes.txt")).unwrap(), b"mine");
    assert_eq!(names_in(&folder), ["Song.mid", "notes.txt"]);
}

#[test]
fn a_name_a_file_cannot_hold_is_made_safe_and_an_empty_one_is_untitled() {
    assert_eq!(midi_file_name("Song"), "Song.mid");
    assert_eq!(midi_file_name("Untitled"), "Untitled.mid");
    assert_eq!(midi_file_name("A/B: C\\D"), "A-B- C-D.mid");
    assert_eq!(midi_file_name("tab\there"), "tab-here.mid");
    assert_eq!(midi_file_name("..hidden"), "hidden.mid");
    assert_eq!(midi_file_name("  "), "Untitled.mid");
    assert_eq!(midi_file_name("..."), "Untitled.mid");
}

#[test]
fn a_project_whose_name_a_file_cannot_hold_is_exported_under_the_safe_name_with_its_own_name_inside() {
    let folder = scratch("safe-name");
    let project = Project::demo();

    let written = export_midi(&folder, &project, "Side A: Intro").unwrap();

    assert_eq!(written, folder.join("Side A- Intro.mid"));
    assert_eq!(fs::read(&written).unwrap(), midi_file(&project, "Side A: Intro"));
}

#[test]
fn an_export_into_a_place_taken_by_a_file_says_why_and_writes_nothing() {
    let folder = scratch("taken");
    fs::create_dir_all(folder.parent().unwrap()).unwrap();
    fs::write(&folder, b"a file").unwrap();

    let refused = export_midi(&folder, &Project::demo(), "Song");

    assert_eq!(
        refused,
        Err(StorageError::NotWritten("there is a file of that name, which is not a folder".to_string()))
    );
    assert_eq!(fs::read(&folder).unwrap(), b"a file");
}

#[test]
fn a_folder_in_the_way_of_the_midi_file_is_named_in_the_exports_own_words() {
    let folder = scratch("folder-in-the-way");
    fs::create_dir_all(folder.join("Song.mid")).unwrap();

    let refused = export_midi(&folder, &Project::demo(), "Song");

    assert_eq!(
        refused,
        Err(StorageError::NotWritten(
            "a folder named Song.mid is in the way in the export folder; move it and export again".to_string()
        ))
    );
}

#[test]
fn a_stem_is_named_with_its_tracks_number_in_two_digits_and_its_name_made_safe() {
    assert_eq!(stem_file_name(1, "Bass"), "01 Bass.wav");
    assert_eq!(stem_file_name(12, "Keys"), "12 Keys.wav");
    assert_eq!(stem_file_name(123, "Lead"), "123 Lead.wav");
    assert_eq!(stem_file_name(3, "Verse: Pad/2"), "03 Verse- Pad-2.wav");
    assert_eq!(stem_file_name(4, " "), "04 Untitled.wav");
}

#[test]
fn every_track_instrument_or_audio_has_a_stem_numbered_by_its_place_in_the_track_list() {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let synth = project.add_track_playing("Keys", Sound::Synth);
    let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
    let bass = project.add_track_playing("Bass", Sound::Bass);
    let drums = project.add_track_playing("Kit", Sound::DrumKit);

    assert_eq!(
        export_of(&project, SilentTracks::Include).stems,
        [
            StemToWrite { track: synth, file_name: "01 Keys.wav".to_string() },
            StemToWrite { track: vox, file_name: "02 Vox.wav".to_string() },
            StemToWrite { track: bass, file_name: "03 Bass.wav".to_string() },
            StemToWrite { track: drums, file_name: "04 Kit.wav".to_string() },
        ]
    );
}

fn keys_vox_and_kit() -> Project {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    project.add_track_playing("Keys", Sound::Synth);
    project.add_track_of_kind("Vox", TrackKind::Audio);
    project.add_track_playing("Kit", Sound::DrumKit);
    project
}

#[test]
fn with_no_send_turned_up_there_is_no_reverb_stem() {
    assert_eq!(export_of(&keys_vox_and_kit(), SilentTracks::Include).reverb, None);
}

#[test]
fn with_a_send_turned_up_and_silent_tracks_included_the_reverb_stem_is_numbered_after_the_tracks_stems_and_fed_by_every_track_muted_or_not() {
    let mut project = keys_vox_and_kit();
    let every_track: Vec<_> = project.tracks().iter().map(|track| track.id).collect();
    project.apply(Command::SetTrackSend { track: every_track[1], send: 1 }).unwrap();
    project.set_track_setting(every_track[0], TrackSetting::Muted(true)).unwrap();
    project.set_track_setting(every_track[2], TrackSetting::Soloed(true)).unwrap();

    assert_eq!(export_of(&project, SilentTracks::Include).reverb, Some(ReverbStemToWrite { sending: every_track, file_name: "04 Reverb.wav".to_string() }));
}

fn keys_vox_bass_kit() -> (Project, [TrackId; 4]) {
    let mut project = Project::new(120.0, TimeSignature::new(4, 4));
    let keys = project.add_track_playing("Keys", Sound::Synth);
    let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
    let bass = project.add_track_playing("Bass", Sound::Bass);
    let kit = project.add_track_playing("Kit", Sound::DrumKit);
    (project, [keys, vox, bass, kit])
}

fn set(project: &mut Project, track: TrackId, setting: TrackSetting) {
    project.apply(Command::SetTrackSetting { track, setting }).unwrap();
}

fn stem_names(project: &Project, silent: SilentTracks) -> Vec<String> {
    export_of(project, silent).stems.into_iter().map(|stem| stem.file_name).collect()
}

fn track_names(project: &Project) -> Vec<&str> {
    project.tracks().iter().map(|track| track.name.as_str()).collect()
}

#[test]
fn a_muted_track_left_out_has_no_stem_and_the_stems_left_keep_their_track_list_numbers() {
    let (mut project, [_, vox, ..]) = keys_vox_bass_kit();
    set(&mut project, vox, TrackSetting::Muted(true));

    assert_eq!(stem_names(&project, SilentTracks::LeaveOut), ["01 Keys.wav", "03 Bass.wav", "04 Kit.wav"]);
    assert_eq!(track_names(&export_of(&project, SilentTracks::LeaveOut).project), ["Keys", "Bass", "Kit"]);
}

#[test]
fn tracks_silenced_by_another_tracks_solo_are_left_out_and_a_muted_soloed_one_too() {
    let (mut project, [keys, _, bass, _]) = keys_vox_bass_kit();
    set(&mut project, bass, TrackSetting::Soloed(true));
    set(&mut project, keys, TrackSetting::Soloed(true));
    set(&mut project, keys, TrackSetting::Muted(true));

    assert_eq!(project.silent_tracks().len(), 3);
    assert_eq!(stem_names(&project, SilentTracks::LeaveOut), ["03 Bass.wav"]);
    assert_eq!(track_names(&export_of(&project, SilentTracks::LeaveOut).project), ["Bass"]);
}

#[test]
fn with_silent_tracks_included_every_track_is_exported_as_before() {
    let (mut project, [keys, _, bass, _]) = keys_vox_bass_kit();
    set(&mut project, keys, TrackSetting::Muted(true));
    set(&mut project, bass, TrackSetting::Soloed(true));

    assert_eq!(stem_names(&project, SilentTracks::Include), ["01 Keys.wav", "02 Vox.wav", "03 Bass.wav", "04 Kit.wav"]);
    assert_eq!(export_of(&project, SilentTracks::Include).project, project);
}

#[test]
fn with_no_silent_track_leaving_them_out_leaves_out_nothing() {
    let (project, _) = keys_vox_bass_kit();

    assert!(project.silent_tracks().is_empty());
    assert_eq!(export_of(&project, SilentTracks::LeaveOut).project, project);
    assert_eq!(export_of(&project, SilentTracks::LeaveOut), export_of(&project, SilentTracks::Include));
}

#[test]
fn a_track_left_out_does_not_feed_the_reverb_stem_which_keeps_its_number_after_the_whole_track_list() {
    let (mut project, [keys, vox, bass, kit]) = keys_vox_bass_kit();
    project.apply(Command::SetTrackSend { track: keys, send: 1 }).unwrap();
    project.apply(Command::SetTrackSend { track: vox, send: 1 }).unwrap();
    set(&mut project, vox, TrackSetting::Muted(true));

    let reverb = export_of(&project, SilentTracks::LeaveOut).reverb;

    assert_eq!(reverb, Some(ReverbStemToWrite { sending: vec![keys, bass, kit], file_name: "05 Reverb.wav".to_string() }));
}

#[test]
fn with_the_only_send_up_on_a_track_left_out_there_is_no_reverb_stem() {
    let (mut project, [_, vox, ..]) = keys_vox_bass_kit();
    project.apply(Command::SetTrackSend { track: vox, send: 1 }).unwrap();
    set(&mut project, vox, TrackSetting::Muted(true));

    assert_eq!(export_of(&project, SilentTracks::LeaveOut).reverb, None);
    assert!(export_of(&project, SilentTracks::Include).reverb.is_some());
}

fn send_curve(project: &mut Project, track: TrackId, points: &[(u64, f32)]) {
    for &(tick, value) in points {
        project.apply(Command::EditCurve { of: Automated::ReverbSend(track), edit: CurveEdit::Add { tick, value } }).unwrap();
    }
}

#[test]
fn a_send_curve_that_turns_the_send_up_somewhere_gives_a_reverb_stem_though_the_slider_is_down() {
    let mut project = keys_vox_and_kit();
    let every_track: Vec<_> = project.tracks().iter().map(|track| track.id).collect();
    send_curve(&mut project, every_track[1], &[(0, 0.0), (3_840, 40.0)]);

    assert_eq!(export_of(&project, SilentTracks::Include).reverb, Some(ReverbStemToWrite { sending: every_track, file_name: "04 Reverb.wav".to_string() }));
}

#[test]
fn a_send_curve_held_at_nothing_gives_no_reverb_stem_though_the_slider_is_up() {
    let mut project = keys_vox_and_kit();
    let vox = project.tracks()[1].id;
    project.apply(Command::SetTrackSend { track: vox, send: 60 }).unwrap();
    send_curve(&mut project, vox, &[(0, 0.0), (3_840, 0.0)]);

    assert_eq!(export_of(&project, SilentTracks::Include).reverb, None);
}
