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
