use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::saved_lenses::{Cause, MOST_SAVED_LENSES, SavedLens, SavedLenses, damaged_name_at, saved_file_in, saved_text};

fn scratch_file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-saved-lenses-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    saved_file_in(&folder.join("not yet made"))
}

fn kept_in(file: &Path) -> SavedLenses {
    let saved = SavedLenses::default();
    saved.kept_in(file.to_path_buf());
    saved
}

fn lens(name: &str, parts: &[&str]) -> SavedLens {
    SavedLens { name: name.to_string(), parts: parts.iter().map(|part| part.to_string()).collect() }
}

fn jazz_metal() -> SavedLens {
    lens("Jazz-metal", &["jazz.harmony", "metal.groove"])
}

fn written(file: &PathBuf, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

#[test]
fn none_are_saved_before_the_first_is_kept() {
    let read = kept_in(&scratch_file("none")).read();

    assert_eq!(read.lenses, []);
    assert_eq!(read.trouble, None);
}

#[test]
fn kept_lenses_are_read_back_in_their_order() {
    let file = scratch_file("kept");
    let saved = kept_in(&file);
    let lenses = vec![jazz_metal(), lens("Trap ballad", &["hip-hop.groove", "pop.melody"])];

    saved.keep(&lenses).unwrap();

    assert_eq!(kept_in(&file).read().lenses, lenses);
}

#[test]
fn a_damaged_list_says_so_and_is_never_written_over() {
    let file = scratch_file("damaged");
    written(&file, "{ not json");
    let saved = kept_in(&file);

    let trouble = saved.read().trouble.unwrap();
    assert_eq!(trouble.cause, Cause::Damaged);
    assert!(trouble.said.contains("not a saved lens file SAW can read"), "{}", trouble.said);
    assert!(trouble.said.contains(&file.display().to_string()), "{}", trouble.said);

    let refused = saved.keep(&[jazz_metal()]).unwrap_err();
    assert!(refused.contains("cannot read your saved lenses"), "{refused}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "{ not json");
}

#[test]
fn a_list_with_a_saved_lens_saw_cannot_keep_is_damaged() {
    let file = scratch_file("bad-lens");
    written(&file, &saved_text(&[lens("Two harmonies", &["jazz.harmony", "rock.harmony"])]));

    let trouble = kept_in(&file).read().trouble.unwrap();

    assert_eq!(trouble.cause, Cause::Damaged);
    assert!(trouble.said.contains("one part of each kind"), "{}", trouble.said);
}

#[test]
fn starting_a_new_list_keeps_the_damaged_one_under_a_new_name_and_reads_empty() {
    let file = scratch_file("start-new");
    written(&file, "{ not json");
    let saved = kept_in(&file);

    saved.start_new_at(1_797_516_202).unwrap();

    assert_eq!(fs::read_to_string(damaged_name_at(&file, 1_797_516_202)).unwrap(), "{ not json");
    assert!(damaged_name_at(&file, 1_797_516_202).ends_with("saved-lenses.damaged-1797516202.json"));
    let read = saved.read();
    assert_eq!((read.lenses, read.trouble), (vec![], None));
    saved.keep(&[jazz_metal()]).unwrap();
    assert_eq!(saved.read().lenses, [jazz_metal()]);
}

#[test]
fn a_newer_saws_list_says_so_and_is_neither_written_over_nor_set_aside() {
    let file = scratch_file("newer");
    let newer = r#"{ "format": "saw-saved-lenses", "version": 2, "lenses": [] }"#;
    written(&file, newer);
    let saved = kept_in(&file);

    let trouble = saved.read().trouble.unwrap();
    assert_eq!(trouble.cause, Cause::Newer);
    assert!(trouble.said.contains("a newer SAW wrote it"), "{}", trouble.said);

    assert!(saved.keep(&[jazz_metal()]).is_err());
    assert!(saved.start_new_at(1).unwrap_err().contains("a newer SAW wrote it"));
    assert_eq!(fs::read_to_string(&file).unwrap(), newer);
    assert!(!damaged_name_at(&file, 1).exists());
}

#[test]
fn starting_a_new_list_with_nothing_wrong_changes_nothing() {
    let file = scratch_file("healthy");
    let saved = kept_in(&file);
    saved.keep(&[jazz_metal()]).unwrap();

    saved.start_new_at(5).unwrap();

    assert_eq!(saved.read().lenses, [jazz_metal()]);
}

#[test]
fn two_lenses_of_one_name_in_any_case_or_a_bad_shape_are_refused() {
    let saved = kept_in(&scratch_file("refused"));

    let refused = saved.keep(&[jazz_metal(), lens(" jazz-METAL", &["rock.groove"])]).unwrap_err();
    assert!(refused.contains("two saved lenses are named"), "{refused}");

    let refused = saved.keep(&[lens("Nothing", &[])]).unwrap_err();
    assert!(refused.contains("1 to 7 parts"), "{refused}");

    let too_many = (0..=MOST_SAVED_LENSES).map(|at| lens(&format!("Lens {at}"), &["jazz.harmony"])).collect::<Vec<_>>();
    assert!(saved.keep(&too_many).unwrap_err().contains("up to 100"));
    assert_eq!(saved.read().lenses, []);
}

#[test]
fn a_file_that_cannot_be_read_says_so_and_is_left_as_it_is() {
    let file = scratch_file("a-folder");
    fs::create_dir_all(&file).unwrap();

    let trouble = kept_in(&file).read().trouble.unwrap();

    assert_eq!(trouble.cause, Cause::Unreadable);
    assert!(kept_in(&file).start_new_at(1).is_err());
    assert!(file.is_dir());
}

#[test]
fn a_list_that_cannot_be_written_names_the_file() {
    let file = scratch_file("read-only");
    let folder = file.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();

    let refused = kept_in(&file).keep(&[jazz_metal()]);

    fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
    let refused = refused.unwrap_err();
    assert!(refused.contains("could not keep your saved lenses in"), "{refused}");
    assert!(refused.contains(&file.display().to_string()), "{refused}");
}

#[test]
fn with_no_folder_it_says_so() {
    let saved = SavedLenses::default();

    let trouble = saved.read().trouble.unwrap();

    assert_eq!(trouble.cause, Cause::NoFolder);
    assert!(saved.keep(&[jazz_metal()]).unwrap_err().contains("cannot find its own folder"));
}
