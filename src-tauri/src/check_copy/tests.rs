use std::path::{Path, PathBuf};

use super::*;

fn args(given: &[&str]) -> Vec<String> {
    std::iter::once("SAW Check").chain(given.iter().copied()).map(String::from).collect()
}

fn every_path_a_folder(_: &Path) -> bool {
    true
}

fn given(folder: &str) -> CheckFolder {
    check_folder_given(&args(&["--check-folder", folder]), every_path_a_folder).unwrap()
}

#[test]
fn the_check_copy_refuses_to_start_with_no_folder_given_rather_than_use_the_users_music() {
    assert_eq!(check_folder_given(&args(&[]), every_path_a_folder), Err(NO_FOLDER.to_string()));
    assert_eq!(check_folder_given(&args(&["--check-folder"]), every_path_a_folder), Err(NO_FOLDER.to_string()));
}

#[test]
fn a_folder_given_must_be_absolute_and_exist() {
    assert_eq!(check_folder_given(&args(&["--check-folder", "scratch/check"]), every_path_a_folder), Err(NO_FOLDER.to_string()));
    assert_eq!(check_folder_given(&args(&["--check-folder", "/no/such/folder"]), |_| false), Err(NO_FOLDER.to_string()));
}

#[test]
fn songs_and_pictures_go_inside_the_folder_given() {
    let folder = given("/scratch/check");

    assert_eq!(folder.songs(), PathBuf::from("/scratch/check/songs"));
    assert_eq!(folder.pictures(), PathBuf::from("/scratch/check/pictures"));
    assert_eq!(folder.app_data(), PathBuf::from("/scratch/check/app-data"));
}

#[test]
fn a_picture_is_kept_by_its_plain_name_among_the_pictures() {
    let folder = given("/scratch/check");

    assert_eq!(picture_file(&folder, "launch-dark_1"), Ok(PathBuf::from("/scratch/check/pictures/launch-dark_1.png")));
    for name in ["", "../escape", "a/b", "dot.png", "~"] {
        assert!(picture_file(&folder, name).is_err(), "{name}");
    }
}

fn lines_gated_off_in_the_check_copy(source: &str, wanted: &str) -> (usize, usize) {
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    let uses: Vec<usize> = (1..lines.len()).filter(|&at| lines[at].contains(wanted)).collect();
    let gated = uses.iter().filter(|&&at| lines[at - 1] == "#[cfg(not(feature = \"check-copy\"))]").count();
    (uses.len(), gated)
}

#[test]
fn the_check_copy_compiles_no_sound_output_keychain_or_music_folder() {
    let lib = include_str!("../lib.rs");
    let files = include_str!("../files.rs");

    for (source, wanted) in [(lib, "start_default_output"), (lib, "mod keychain;"), (lib, "keychain::"), (files, "fn projects_folder(")] {
        let (uses, gated) = lines_gated_off_in_the_check_copy(source, wanted);
        assert!(uses > 0, "{wanted} is not found");
        assert_eq!(gated, uses, "every {wanted} is left out of the check copy");
    }
}

#[test]
fn the_check_copy_reopens_no_song_at_launch() {
    let files = include_str!("../files.rs");

    assert!(files.contains("const REOPENS_AT_LAUNCH: bool = !cfg!(feature = \"check-copy\");"));
    assert_eq!(files.matches("reopen_once(&state.reopen_forgone, REOPENS_AT_LAUNCH, ").count(), 1, "the launch reopen asks REOPENS_AT_LAUNCH");
}

#[test]
fn the_users_saw_keeps_its_app_data_in_its_apps_own_folder_as_before() {
    let files = include_str!("../files.rs");

    assert!(files.contains("#[cfg(not(feature = \"check-copy\"))]\npub(crate) fn config_folder(app: &AppHandle) -> Option<PathBuf> {\n    app.path().app_config_dir().ok()\n}"));
}

#[test]
fn the_check_copy_keeps_its_app_data_in_the_run_folder_and_never_in_its_apps_own() {
    let files = include_str!("../files.rs");
    let shell = include_str!("shell.rs");

    assert!(files.contains("#[cfg(feature = \"check-copy\")]\npub(crate) use crate::check_copy::app_data_folder as config_folder;"));
    assert!(shell.contains("pub(crate) fn app_data_folder(app: &AppHandle) -> Option<PathBuf> {\n    app.try_state::<CheckFolder>().map(|folder| folder.app_data())\n}"));
    assert!(!shell.contains("app_config_dir"), "no way back to the app's own folder");
}

#[test]
fn the_script_played_is_the_one_named_at_launch_or_the_smoke_script() {
    assert_eq!(script_given(&args(&["--check-folder", "/scratch", "--check-script", "fails-on-purpose"])), "fails-on-purpose");
    assert_eq!(script_given(&args(&["--check-folder", "/scratch"])), "smoke");
    assert_eq!(script_given(&args(&["--check-script"])), "smoke");
}

#[test]
fn songs_exports_and_the_report_stay_inside_the_folder_given() {
    let folder = given("/scratch/check");

    assert_eq!(song_folder(&folder, "smoke-filter"), Ok(PathBuf::from("/scratch/check/songs/smoke-filter.saw")));
    assert_eq!(export_folder(&folder, "filter-on"), Ok(PathBuf::from("/scratch/check/exports/filter-on")));
    assert_eq!(folder.report(), PathBuf::from("/scratch/check/report.json"));
    for name in ["", "../escape", "a/b", "~", ".."] {
        assert!(song_folder(&folder, name).is_err(), "{name}");
        assert!(export_folder(&folder, name).is_err(), "{name}");
    }
}

#[test]
fn the_songs_listed_are_the_project_folders_by_name() {
    let entries = ["old-version-2.saw", "notes.txt", "a.saw", ".DS_Store"].map(String::from).to_vec();

    assert_eq!(songs_named(entries), vec!["a".to_string(), "old-version-2".to_string()]);
}

fn stereo(left: f32, right: f32) -> saw_engine::Stereo {
    saw_engine::Stereo { left, right }
}

#[test]
fn silence_measures_as_nothing() {
    let measured = measure("silent.wav", &[stereo(0.0, 0.0); 100]);

    assert_eq!(measured, Measured { file: "silent.wav".to_string(), peak: 0.0, left: 0.0, right: 0.0, brightness: 0.0 });
}

#[test]
fn a_sound_on_the_left_alone_measures_loud_left_and_silent_right() {
    let frames: Vec<_> = (0..1000).map(|at| stereo(if at % 2 == 0 { 0.5 } else { -0.5 }, 0.0)).collect();

    let measured = measure("left.wav", &frames);

    assert!((measured.left - 0.5).abs() < 1e-6);
    assert_eq!(measured.right, 0.0);
    assert!((measured.peak - 0.5).abs() < 1e-6);
}

#[test]
fn a_rough_sound_measures_brighter_than_a_smooth_one() {
    let smooth: Vec<_> = (0..4800).map(|at| (at as f32 * 0.01).sin()).map(|s| stereo(s, s)).collect();
    let rough: Vec<_> = (0..4800).map(|at| (at as f32 * 1.0).sin()).map(|s| stereo(s, s)).collect();

    assert!(measure("smooth.wav", &smooth).brightness < measure("rough.wav", &rough).brightness / 10.0);
}

#[test]
fn every_check_command_is_given_to_the_page_only_in_the_check_copy() {
    let lib = include_str!("../lib.rs");
    let lines: Vec<&str> = lib.lines().map(str::trim).collect();
    let commands: Vec<usize> = (1..lines.len()).filter(|&at| lines[at].starts_with("check_copy::check_")).collect();

    assert!(commands.len() >= 8, "the check commands are found");
    for at in commands {
        assert_eq!(lines[at - 1], "#[cfg(feature = \"check-copy\")]", "{}", lines[at]);
    }
}

fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

#[test]
fn a_picture_s_size_is_read_from_its_png_header() {
    assert_eq!(png_size(&png_header(2400, 1536)), Some(PictureSize { width: 2400, height: 1536 }));
}

#[test]
fn a_picture_that_is_not_a_whole_png_header_has_no_size() {
    let header = png_header(2400, 1536);
    let mut not_png = header.clone();
    not_png[1] = b'J';
    let mut no_ihdr = header.clone();
    no_ihdr[12] = b'X';

    assert_eq!(png_size(&header[..23]), None);
    assert_eq!(png_size(&not_png), None);
    assert_eq!(png_size(&no_ihdr), None);
    assert_eq!(png_size(&[]), None);
}

#[test]
fn what_the_requests_run_keeps_stays_inside_the_folder_given_by_plain_name() {
    let folder = given("/scratch/check");

    assert_eq!(kept_file(&folder, "abc123_claude-haiku-5-5_low_08"), Ok(PathBuf::from("/scratch/check/kept/abc123_claude-haiku-5-5_low_08.json")));
    assert_eq!(plan_file(&folder, "requests-plan"), Ok(PathBuf::from("/scratch/check/requests-plan.json")));
    assert_eq!(page_file(&folder, "report"), Ok(PathBuf::from("/scratch/check/report.html")));
    assert_eq!(folder.key_pipe(), PathBuf::from("/scratch/check/key"));
    for name in ["", "../escape", "a/b", "dot.json", "~"] {
        assert!(kept_file(&folder, name).is_err(), "{name}");
        assert!(plan_file(&folder, name).is_err(), "{name}");
        assert!(page_file(&folder, name).is_err(), "{name}");
    }
}

#[test]
fn the_key_is_read_from_its_pipe_without_the_line_end_the_shell_adds() {
    assert_eq!(key_read_from("sk-ant-made-up\n".as_bytes()), Ok(Some("sk-ant-made-up".to_string())));
    assert_eq!(key_read_from("  sk-ant-made-up  ".as_bytes()), Ok(Some("sk-ant-made-up".to_string())));
}

#[test]
fn an_empty_pipe_gives_no_key_and_the_scripted_claude_answers() {
    assert_eq!(key_read_from("".as_bytes()), Ok(None));
    assert_eq!(key_read_from("\n".as_bytes()), Ok(None));
}

#[test]
fn the_key_is_held_in_memory_and_no_check_command_writes_it() {
    let shell = include_str!("shell.rs");
    let check_key = &shell[shell.find("pub(crate) fn check_key(").unwrap()..shell.find("pub(crate) fn check_read(").unwrap()];

    for writing in ["write", "print", "dbg!", "log::", "fs::copy", "File::create"] {
        assert!(!check_key.contains(writing), "{writing} in {check_key}");
    }
}
