use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;

use saw_test_folders::{remove_all, scratch};

fn asked_for_on_a_thread_that(work: impl FnOnce(&Path) + Send + 'static, label: &'static str) -> PathBuf {
    let (sender, receiver) = std::sync::mpsc::channel();
    let _the_thread_may_panic = thread::spawn(move || {
        let folder = scratch(label);
        sender.send(folder.clone()).unwrap();
        work(&folder);
    })
    .join();
    receiver.recv().unwrap()
}

fn filled(folder: &Path) {
    fs::create_dir_all(folder.join("inner")).unwrap();
    fs::write(folder.join("inner").join("Song.saw"), b"notes").unwrap();
}

#[test]
#[expect(clippy::disallowed_methods, reason = "the test checks the scratch path against the temp folder itself")]
fn a_scratch_path_is_under_the_temp_folder_named_saw_and_not_made_yet() {
    let folder = scratch("named");
    assert!(folder.starts_with(std::env::temp_dir()), "{folder:?}");
    assert!(folder.file_name().unwrap().to_string_lossy().starts_with("saw-test-"), "{folder:?}");
    assert!(!folder.exists());
}

#[test]
fn a_scratch_path_asked_for_again_is_the_same_path_cleared() {
    let earlier = scratch("cleared");
    fs::create_dir_all(earlier.join("left")).unwrap();
    let again = scratch("cleared");
    assert_eq!(again, earlier);
    assert!(!again.exists());
}

#[test]
fn two_tests_asking_for_the_same_label_get_paths_of_their_own() {
    let other_test = thread::Builder::new().name("another::test".to_string()).spawn(|| scratch("shared")).unwrap().join().unwrap();
    assert_ne!(scratch("shared"), other_test);
}

#[test]
fn a_folder_made_at_a_scratch_path_is_gone_with_everything_in_it_once_the_test_ends() {
    let folder = asked_for_on_a_thread_that(filled, "passes");
    assert!(!folder.exists(), "{folder:?} is still there");
}

#[test]
fn a_folder_made_at_a_scratch_path_is_gone_even_when_the_test_panics() {
    let folder = asked_for_on_a_thread_that(
        |folder| {
            filled(folder);
            panic!("the test fails");
        },
        "panics",
    );
    assert!(!folder.exists(), "{folder:?} is still there");
}

#[test]
fn a_file_written_at_a_scratch_path_is_gone_once_the_test_ends() {
    let file = asked_for_on_a_thread_that(|file| fs::write(file, b"log").unwrap(), "a-file");
    assert!(!file.exists(), "{file:?} is still there");
}

#[test]
fn a_path_that_cannot_be_removed_is_named_as_left_behind() {
    let folder = scratch("locked");
    let stuck = folder.join("stuck");
    fs::create_dir_all(stuck.join("inside")).unwrap();
    fs::set_permissions(&stuck, fs::Permissions::from_mode(0o500)).unwrap();
    let left = remove_all(&[stuck.join("inside"), folder.join("never-made")]);
    fs::set_permissions(&stuck, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(left, vec![stuck.join("inside")]);
}

const LEAVE_ONE_BEHIND: &str = "SAW_TEST_FOLDERS_LEAVE_ONE_BEHIND";

#[test]
fn leaves_a_path_it_cannot_remove_when_asked_to() {
    if std::env::var_os(LEAVE_ONE_BEHIND).is_none() {
        return;
    }
    let folder = scratch("stuck");
    fs::create_dir_all(folder.join("inner")).unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
}

fn opened_up(folder: &Path) {
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            opened_up(&path);
        }
    }
}

#[test]
fn a_test_that_leaves_a_path_behind_fails_naming_it() {
    let its_temp_folder = scratch("for-a-test-that-leaves-one-behind");
    fs::create_dir_all(&its_temp_folder).unwrap();
    let run = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "scratch::leaves_a_path_it_cannot_remove_when_asked_to", "--test-threads=1"])
        .env(LEAVE_ONE_BEHIND, "yes")
        .env("TMPDIR", &its_temp_folder)
        .output()
        .unwrap();
    opened_up(&its_temp_folder);
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{said}");
    assert!(said.contains("left these behind") && said.contains("-stuck"), "{said}");
}
