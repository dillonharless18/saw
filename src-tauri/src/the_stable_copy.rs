use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const BUILDER: &str = "build-stable-saw.sh";
const RELEASE_BUILD: &str = "release-build.sh";
const WRAPPER: &str = "tauri.sh";
const DEV_CONFIG: &str = "src-tauri/tauri.dev.conf.json";
const A_SIGNING_IDENTITY: &str = "Developer ID Application: Someone (ABCDE12345)";
const FIRST: &str = "1111111";
const NEXT: &str = "2222222";
const THIRD: &str = "3333333";

fn repo_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn executable(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn stand_in_tauri(log: &Path, saw_source: &Path) -> String {
    format!(
        r#"#!/bin/sh
echo "[$*] signing=[${{APPLE_SIGNING_IDENTITY-}}] commit=[$VITE_SAW_COMMIT]" >> '{}'
[ -z "$FAKE_BUILD_FAILS" ] || exit 1
[ -z "$FAKE_CHANGED_DURING_BUILD" ] || echo " M ui/App.tsx" > "$FAKE_CHANGED_DURING_BUILD"
app=target/release/bundle/macos/SAW.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
plutil -create xml1 "$app/Contents/Info.plist"
plutil -insert CFBundleIdentifier -string "${{FAKE_IDENTIFIER:-com.saw.app}}" "$app/Contents/Info.plist"
plutil -insert CFBundleExecutable -string saw "$app/Contents/Info.plist"
cc -o "$app/Contents/MacOS/saw" '{}' || exit 1
echo "$VITE_SAW_COMMIT" > "$app/Contents/Resources/commit"
"#,
        log.display(),
        saw_source.display()
    )
}

const STAND_IN_SAW_QUITS_AT_THE_END_OF_ITS_INPUT: &str = r#"#include <unistd.h>
int main(void) {
    char read_into[64];
    while (read(0, read_into, sizeof read_into) > 0) {}
    return 0;
}
"#;

const STAND_IN_GIT: &str = r#"#!/bin/sh
case "$*" in
  *rev-parse*) echo "$FAKE_COMMIT" ;;
  *status*) printf '%s' "$FAKE_CHANGES"; [ -z "$FAKE_CHANGED_DURING_BUILD" ] || cat "$FAKE_CHANGED_DURING_BUILD" 2>/dev/null ;;
esac
"#;

struct Place {
    root_name: String,
    checkout: PathBuf,
    bin: PathBuf,
    destination: PathBuf,
    builds: PathBuf,
}

fn place(name: &str) -> Place {
    let root = saw_test_folders::scratch(&format!("stable-copy-{name}"));
    let checkout = root.join("checkout");
    let builds = root.join("builds.log");
    let saw_source = root.join("saw.c");
    for script in [BUILDER, RELEASE_BUILD] {
        executable(&checkout.join("scripts").join(script), &std::fs::read_to_string(repo_folder().join("scripts").join(script)).unwrap());
    }
    executable(&checkout.join("node_modules/.bin/tauri"), &stand_in_tauri(&builds, &saw_source));
    executable(&root.join("bin/git"), STAND_IN_GIT);
    std::fs::write(&saw_source, STAND_IN_SAW_QUITS_AT_THE_END_OF_ITS_INPUT).unwrap();
    let destination = root.join("Applications");
    std::fs::create_dir_all(&destination).unwrap();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    Place { root_name, checkout, bin: root.join("bin"), destination: destination.canonicalize().unwrap(), builds }
}

impl Place {
    fn installed(&self) -> PathBuf {
        self.destination.join("SAW.app")
    }

    fn run(&self, commit: &str, more: &[(&str, &str)]) -> Output {
        self.run_with(&[self.destination.as_os_str()], commit, more)
    }

    fn run_with(&self, args: &[&std::ffi::OsStr], commit: &str, more: &[(&str, &str)]) -> Output {
        let path = format!("{}:{}", self.bin.display(), std::env::var("PATH").unwrap_or_default());
        let mut command = Command::new(self.checkout.join("scripts").join(BUILDER));
        command
            .args(args)
            .env("PATH", path)
            .env("FAKE_COMMIT", commit)
            .env("FAKE_CHANGES", "")
            .env("FAKE_BUILD_FAILS", "")
            .env("FAKE_CHANGED_DURING_BUILD", "")
            .env("APPLE_SIGNING_IDENTITY", A_SIGNING_IDENTITY)
            .env("SAW_STABLE_POLL_SECONDS", "0.1")
            .env("SAW_STABLE_GIVE_UP_AFTER_SECONDS", "30");
        for (name, value) in more {
            command.env(name, value);
        }
        command.output().unwrap()
    }

    fn waiter_lock(&self) -> PathBuf {
        self.destination.join(".saw-stable/waiter")
    }

    fn a_script_of_its_own_runs(&self) -> bool {
        let Ok(listed) = Command::new("ps").args(["-axww", "-o", "command="]).output() else {
            return true;
        };
        String::from_utf8_lossy(&listed.stdout).lines().any(|command| command.contains(BUILDER) && command.contains(&self.root_name))
    }

    fn installed_commit(&self) -> Option<String> {
        std::fs::read_to_string(self.installed().join("Contents/Resources/commit")).ok().map(|text| text.trim().to_string())
    }

    fn installed_inode(&self) -> u64 {
        std::fs::metadata(self.installed()).unwrap().ino()
    }

    fn builds(&self) -> Vec<String> {
        std::fs::read_to_string(&self.builds).unwrap_or_default().lines().map(str::to_owned).collect()
    }

    fn installed_from(&self, commit: &str) {
        assert!(self.run(commit, &[]).status.success());
        assert_eq!(self.installed_commit().as_deref(), Some(commit));
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let ended = soon(|| !self.a_script_of_its_own_runs());
        assert!(ended || std::thread::panicking(), "a waiting install of {} still runs, so its folder cannot be removed yet", self.root_name);
    }
}

fn said(output: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

struct Running(Child);

impl Running {
    fn from(app: &Path) -> Running {
        Running(Command::new(app.join("Contents/MacOS/saw")).stdin(Stdio::piped()).spawn().unwrap())
    }

    fn still_running(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }

    fn end_its_input(&mut self) {
        drop(self.0.stdin.take());
    }

    fn quit(&mut self) {
        self.end_its_input();
        let started = Instant::now();
        while self.still_running() {
            assert!(started.elapsed() < Duration::from_secs(15), "the stand-in SAW did not quit at the end of its input: is macOS holding its launch?");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.end_its_input();
    }
}

fn soon(what: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(15) {
        if what() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

#[test]
fn it_installs_the_release_app_built_from_the_commit_with_no_signing_identity() {
    let place = place("installs");

    let output = place.run(FIRST, &[]);

    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(place.installed_commit().as_deref(), Some(FIRST));
    assert_eq!(place.builds(), [format!("[build --bundles app] signing=[] commit=[{FIRST}]")]);
}

#[test]
fn run_twice_on_one_commit_it_builds_once_and_leaves_the_same_app() {
    let place = place("twice");
    place.installed_from(FIRST);
    let inode = place.installed_inode();

    let again = place.run(FIRST, &[]);

    assert!(again.status.success(), "{}", said(&again));
    assert_eq!((place.builds().len(), place.installed_inode(), place.installed_commit().as_deref()), (1, inode, Some(FIRST)));
    assert!(said(&again).contains("already built from commit"));
}

#[test]
fn a_newer_commit_replaces_the_copy_it_installed() {
    let place = place("newer");
    place.installed_from(FIRST);

    let output = place.run(NEXT, &[]);

    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(place.installed_commit().as_deref(), Some(NEXT));
}

#[test]
fn a_failed_build_leaves_the_installed_copy_as_it_was() {
    let place = place("failed");
    place.installed_from(FIRST);
    let inode = place.installed_inode();

    let output = place.run(NEXT, &[("FAKE_BUILD_FAILS", "yes")]);

    assert!(!output.status.success());
    assert!(said(&output).contains("left as it was"));
    assert_eq!((place.installed_inode(), place.installed_commit().as_deref()), (inode, Some(FIRST)));
    assert!(!place.destination.join(".saw-stable/incoming").exists());
}

#[test]
fn a_saw_app_it_did_not_put_there_is_refused_before_anything_is_built() {
    let place = place("not-ours");
    let theirs = place.installed().join("Contents");
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("theirs"), "keep me").unwrap();

    let output = place.run(FIRST, &[]);

    assert!(!output.status.success());
    assert!(said(&output).contains("was not put there by this script"));
    assert!(place.builds().is_empty());
    assert_eq!(std::fs::read_to_string(theirs.join("theirs")).unwrap(), "keep me");
}

#[test]
fn a_copy_put_back_by_hand_is_not_overwritten() {
    let place = place("by-hand");
    place.installed_from(FIRST);
    let by_hand = place.destination.join("elsewhere.app");
    assert!(Command::new("ditto").arg(place.installed()).arg(&by_hand).status().unwrap().success());
    std::fs::remove_dir_all(place.installed()).unwrap();
    std::fs::rename(&by_hand, place.installed()).unwrap();

    let output = place.run(NEXT, &[]);

    assert!(!output.status.success());
    assert!(said(&output).contains("was not put there by this script"));
    assert_eq!(place.installed_commit().as_deref(), Some(FIRST));
}

#[test]
fn a_build_under_another_identifier_is_not_installed() {
    let place = place("dev-identifier");

    let output = place.run(FIRST, &[("FAKE_IDENTIFIER", "com.saw.app.dev")]);

    assert!(!output.status.success());
    assert!(!place.installed().exists());
}

#[test]
fn a_checkout_with_uncommitted_changes_is_not_built() {
    let place = place("changes");

    let output = place.run(FIRST, &[("FAKE_CHANGES", " M src-tauri/src/lib.rs")]);

    assert!(!output.status.success());
    assert!(said(&output).contains("not committed"));
    assert!(place.builds().is_empty());
}

#[test]
fn a_destination_that_is_not_an_absolute_path_is_refused() {
    let output = Command::new(repo_folder().join("scripts").join(BUILDER)).arg("Applications").output().unwrap();

    assert!(!output.status.success());
    assert!(said(&output).contains("absolute path"));
}

#[test]
fn while_the_stable_copy_runs_nothing_is_replaced_and_the_new_build_goes_in_once_it_quits() {
    let place = place("running");
    place.installed_from(FIRST);
    let inode = place.installed_inode();
    let mut saw = Running::from(&place.installed());

    let output = place.run(NEXT, &[]);

    assert!(output.status.success(), "{}", said(&output));
    assert!(said(&output).contains("SAW is open, so nothing was replaced"));
    assert!(saw.still_running());
    assert_eq!((place.installed_inode(), place.installed_commit().as_deref()), (inode, Some(FIRST)));

    saw.quit();

    assert!(soon(|| place.installed_commit().as_deref() == Some(NEXT)), "the waiting build did not go in after SAW quit");
    assert!(soon(|| !place.waiter_lock().exists()), "the waiter did not end");
}

#[test]
fn a_run_while_a_build_waits_swaps_it_in_first_once_saw_has_quit() {
    let place = place("waiting");
    place.installed_from(FIRST);
    let mut saw = Running::from(&place.installed());
    assert!(place.run(NEXT, &[("SAW_STABLE_GIVE_UP_AFTER_SECONDS", "1")]).status.success());
    assert!(soon(|| !place.waiter_lock().exists()));
    saw.quit();

    let output = place.run(NEXT, &[]);

    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(place.installed_commit().as_deref(), Some(NEXT));
    assert_eq!(place.builds().len(), 2);
}

#[test]
fn a_copy_put_there_by_hand_while_a_build_waits_is_not_swapped_out() {
    let place = place("by-hand-while-waiting");
    place.installed_from(FIRST);
    let mut saw = Running::from(&place.installed());
    assert!(place.run(NEXT, &[]).status.success());
    assert!(soon(|| place.waiter_lock().exists()), "no waiter started");
    std::fs::remove_dir_all(place.installed()).unwrap();
    let theirs = place.installed().join("Contents");
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("theirs"), "keep me").unwrap();

    saw.quit();

    assert!(soon(|| !place.waiter_lock().exists()), "the waiter did not end");
    assert_eq!(std::fs::read_to_string(theirs.join("theirs")).unwrap(), "keep me");
    assert!(place.destination.join(".saw-stable/incoming/SAW.app").exists());
}

#[test]
fn a_saw_still_running_from_the_copy_it_replaced_is_neither_deleted_nor_swapped_under() {
    let place = place("previous-running");
    place.installed_from(FIRST);
    place.installed_from(NEXT);
    let previous = place.destination.join(".saw-stable/previous/SAW.app");
    let mut saw = Running::from(&previous);

    let output = place.run(THIRD, &[]);

    assert!(output.status.success(), "{}", said(&output));
    assert!(said(&output).contains("SAW is open, so nothing was replaced"));
    assert!(saw.still_running() && previous.join("Contents/MacOS/saw").exists());
    assert_eq!(place.installed_commit().as_deref(), Some(NEXT));

    saw.quit();

    assert!(soon(|| place.installed_commit().as_deref() == Some(THIRD)), "the waiting build did not go in after SAW quit");
}

fn tauri_called_by_the_wrapper_with(args: &[&str], name: &str) -> String {
    let bin = saw_test_folders::scratch(&format!("stable-copy-wrapper-{name}"));
    let log = bin.join("tauri.log");
    executable(&bin.join("tauri"), &format!("#!/bin/sh\nprintf '[%s]' \"$@\" >> '{}'\n", log.display()));
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
    let status = Command::new(repo_folder().join("scripts").join(WRAPPER)).args(args).env("PATH", path).status().unwrap();
    assert!(status.success());
    std::fs::read_to_string(log).unwrap()
}

#[test]
fn npm_run_tauri_dev_runs_the_dev_copy_under_its_own_config() {
    let config = repo_folder().canonicalize().unwrap().join(DEV_CONFIG);

    assert_eq!(tauri_called_by_the_wrapper_with(&["dev", "--no-watch"], "dev"), format!("[dev][--config][{}][--no-watch]", config.display()));
}

#[test]
fn every_other_tauri_command_is_passed_through_untouched() {
    assert_eq!(tauri_called_by_the_wrapper_with(&["build", "--bundles", "app"], "build"), "[build][--bundles][app]");
}

#[test]
fn npm_runs_tauri_through_the_wrapper() {
    let package: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(repo_folder().join("package.json")).unwrap()).unwrap();

    assert_eq!(package["scripts"]["tauri"], serde_json::json!(format!("./scripts/{WRAPPER}")));
}

fn check_folder(place: &Place, name: &str, report: &str) -> PathBuf {
    let folder = place.destination.parent().unwrap().join(format!("check-{name}"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("report.json"), report).unwrap();
    folder
}

fn passed_report(commit: &str) -> String {
    passed_report_of("smoke", commit)
}

fn passed_report_of(script: &str, commit: &str) -> String {
    format!(r#"{{ "script": "{script}", "passed": true, "builtFrom": "{commit}", "steps": [] }}"#)
}

fn failed_report(commit: &str) -> String {
    format!(r#"{{ "script": "smoke", "passed": false, "builtFrom": "{commit}", "steps": [] }}"#)
}

impl Place {
    fn held(&self) -> PathBuf {
        self.destination.join(".saw-stable/held/SAW.app")
    }

    fn held_commit(&self) -> Option<String> {
        std::fs::read_to_string(self.held().join("Contents/Resources/commit")).ok().map(|text| text.trim().to_string())
    }

    fn waiting_commit(&self) -> Option<String> {
        std::fs::read_to_string(self.destination.join(".saw-stable/incoming/SAW.app/Contents/Resources/commit")).ok().map(|text| text.trim().to_string())
    }

    fn hold(&self, commit: &str) -> Output {
        self.run_with(&["--hold".as_ref(), self.destination.as_os_str()], commit, &[])
    }

    fn held_from(&self, commit: &str) {
        let output = self.hold(commit);
        assert!(output.status.success(), "{}", said(&output));
        assert_eq!(self.held_commit().as_deref(), Some(commit));
    }

    fn passed(&self, check: &Path) -> Output {
        self.run_with(&["--passed".as_ref(), check.as_os_str(), self.destination.as_os_str()], "0000000", &[])
    }
}

#[test]
fn a_held_build_waits_beside_the_installed_copy_without_going_in() {
    let place = place("hold");
    place.installed_from(FIRST);
    let inode = place.installed_inode();

    let output = place.hold(NEXT);

    assert!(output.status.success(), "{}", said(&output));
    assert!(said(&output).contains(&format!("held in {}", place.destination.join(".saw-stable/held").display())), "{}", said(&output));
    assert_eq!((place.installed_inode(), place.installed_commit().as_deref(), place.held_commit().as_deref()), (inode, Some(FIRST), Some(NEXT)));
    assert_eq!(place.builds().last().map(String::as_str), Some(format!("[build --bundles app] signing=[] commit=[{NEXT}]").as_str()));
}

#[test]
fn holding_one_commit_twice_builds_it_once() {
    let place = place("hold-twice");
    place.held_from(NEXT);

    let again = place.hold(NEXT);

    assert!(again.status.success(), "{}", said(&again));
    assert!(said(&again).contains("already held"), "{}", said(&again));
    assert_eq!(place.builds().len(), 1);
}

#[test]
fn a_checkout_with_uncommitted_changes_is_not_held() {
    let place = place("hold-changes");

    let output = place.run_with(&["--hold".as_ref(), place.destination.as_os_str()], FIRST, &[("FAKE_CHANGES", " M src-tauri/src/lib.rs")]);

    assert!(!output.status.success());
    assert!(said(&output).contains("not committed"));
    assert!(place.builds().is_empty() && !place.held().exists());
}

#[test]
fn a_passed_check_of_the_held_commit_swaps_it_in() {
    let place = place("passed");
    place.installed_from(FIRST);
    place.held_from(NEXT);
    let check = check_folder(&place, "passed", &passed_report(NEXT));

    let output = place.passed(&check);

    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(place.installed_commit().as_deref(), Some(NEXT));
    assert!(!place.held().exists());
    assert_eq!(place.builds().len(), 2);
}

#[test]
fn a_failed_check_leaves_the_installed_copy_and_a_build_waiting_for_saw_to_quit_as_they_were() {
    let place = place("failed-check");
    place.installed_from(FIRST);
    let inode = place.installed_inode();
    let mut saw = Running::from(&place.installed());
    assert!(place.run(NEXT, &[]).status.success());
    place.held_from(THIRD);
    let check = check_folder(&place, "failed", &failed_report(THIRD));

    let output = place.passed(&check);

    assert!(!output.status.success());
    assert!(said(&output).contains("did not pass"), "{}", said(&output));
    assert_eq!((place.installed_inode(), place.installed_commit().as_deref()), (inode, Some(FIRST)));
    assert_eq!((place.waiting_commit().as_deref(), place.held_commit().as_deref()), (Some(NEXT), Some(THIRD)));

    saw.quit();

    assert!(soon(|| place.installed_commit().as_deref() == Some(NEXT)), "the build that was already waiting did not go in after SAW quit");
    assert_eq!(place.held_commit().as_deref(), Some(THIRD));
}

#[test]
fn a_pass_for_another_commit_does_not_let_the_held_build_in() {
    let place = place("other-commit");
    place.installed_from(FIRST);
    place.held_from(NEXT);
    let check = check_folder(&place, "other", &passed_report(THIRD));

    let output = place.passed(&check);

    assert!(!output.status.success());
    assert!(said(&output).contains(&format!("of commit {THIRD}, not {NEXT}")), "{}", said(&output));
    assert_eq!((place.installed_commit().as_deref(), place.held_commit().as_deref()), (Some(FIRST), Some(NEXT)));
}

#[test]
fn a_report_that_does_not_say_which_commit_it_checked_lets_nothing_in() {
    let place = place("no-commit");
    place.installed_from(FIRST);
    place.held_from(NEXT);
    let check = check_folder(&place, "no-commit", r#"{ "script": "smoke", "passed": true, "steps": [] }"#);

    let output = place.passed(&check);

    assert!(!output.status.success());
    assert_eq!((place.installed_commit().as_deref(), place.held_commit().as_deref()), (Some(FIRST), Some(NEXT)));
}

#[test]
fn a_folder_with_no_report_lets_nothing_in() {
    let place = place("no-report");
    place.installed_from(FIRST);
    place.held_from(NEXT);
    let check = check_folder(&place, "no-report", "");
    std::fs::remove_file(check.join("report.json")).unwrap();

    let output = place.passed(&check);

    assert!(!output.status.success());
    assert!(said(&output).contains("did not pass"), "{}", said(&output));
    assert_eq!((place.installed_commit().as_deref(), place.held_commit().as_deref()), (Some(FIRST), Some(NEXT)));
}

#[test]
fn a_pass_with_nothing_held_is_refused() {
    let place = place("nothing-held");
    place.installed_from(FIRST);
    let check = check_folder(&place, "nothing-held", &passed_report(NEXT));

    let output = place.passed(&check);

    assert!(!output.status.success());
    assert!(said(&output).contains("no build is held"), "{}", said(&output));
    assert_eq!(place.installed_commit().as_deref(), Some(FIRST));
}

#[test]
fn a_held_build_replaced_by_hand_is_not_let_in() {
    let place = place("held-by-hand");
    place.installed_from(FIRST);
    place.held_from(NEXT);
    let by_hand = place.destination.join("elsewhere.app");
    assert!(Command::new("ditto").arg(place.held()).arg(&by_hand).status().unwrap().success());
    std::fs::remove_dir_all(place.held()).unwrap();
    std::fs::rename(&by_hand, place.held()).unwrap();
    let check = check_folder(&place, "by-hand", &passed_report(NEXT));

    let output = place.passed(&check);

    assert!(!output.status.success());
    assert!(said(&output).contains("was not put there by this script"), "{}", said(&output));
    assert_eq!(place.installed_commit().as_deref(), Some(FIRST));
}

#[test]
fn a_passed_check_while_saw_is_open_puts_the_build_in_once_it_quits() {
    let place = place("passed-open");
    place.installed_from(FIRST);
    let mut saw = Running::from(&place.installed());
    place.held_from(NEXT);
    let check = check_folder(&place, "passed-open", &passed_report(NEXT));

    let output = place.passed(&check);

    assert!(output.status.success(), "{}", said(&output));
    assert!(said(&output).contains("SAW is open, so nothing was replaced"), "{}", said(&output));
    assert_eq!(place.installed_commit().as_deref(), Some(FIRST));

    saw.quit();

    assert!(soon(|| place.installed_commit().as_deref() == Some(NEXT)), "the passed build did not go in after SAW quit");
    assert!(soon(|| !place.waiter_lock().exists()), "the waiter did not end");
}

#[test]
fn a_checkout_that_changes_during_the_build_holds_nothing() {
    let place = place("hold-changed-during");
    let changed = place.destination.parent().unwrap().join("changed");

    let output = place.run_with(&["--hold".as_ref(), place.destination.as_os_str()], NEXT, &[("FAKE_CHANGED_DURING_BUILD", changed.to_str().unwrap())]);

    assert!(!output.status.success());
    assert!(said(&output).contains("changed while it ran"), "{}", said(&output));
    assert!(!place.held().exists());
}

#[test]
fn a_pass_of_another_script_than_smoke_lets_nothing_in() {
    let place = place("other-script");
    place.installed_from(FIRST);
    place.held_from(NEXT);
    let check = check_folder(&place, "other-script", &passed_report_of("launch", NEXT));

    let output = place.passed(&check);

    assert!(!output.status.success());
    assert!(said(&output).contains("did not play the smoke script"), "{}", said(&output));
    assert_eq!((place.installed_commit().as_deref(), place.held_commit().as_deref()), (Some(FIRST), Some(NEXT)));
}

#[test]
fn a_run_the_runner_found_hung_lets_nothing_in_even_if_its_report_says_passed() {
    let place = place("hung");
    place.installed_from(FIRST);
    place.held_from(NEXT);
    let check = check_folder(&place, "hung", &passed_report(NEXT));
    std::fs::write(check.join("hung.json"), "{}").unwrap();

    let output = place.passed(&check);

    assert!(!output.status.success());
    assert!(said(&output).contains("did not pass"), "{}", said(&output));
    assert_eq!((place.installed_commit().as_deref(), place.held_commit().as_deref()), (Some(FIRST), Some(NEXT)));
}

#[test]
fn a_newer_pass_takes_the_place_of_a_build_still_waiting_for_saw_to_quit() {
    let place = place("newer-pass");
    place.installed_from(FIRST);
    let mut saw = Running::from(&place.installed());
    assert!(place.run(NEXT, &[]).status.success());
    place.held_from(THIRD);
    let check = check_folder(&place, "newer-pass", &passed_report(THIRD));

    let output = place.passed(&check);

    assert!(output.status.success(), "{}", said(&output));
    assert_eq!((place.installed_commit().as_deref(), place.waiting_commit().as_deref()), (Some(FIRST), Some(THIRD)));

    saw.quit();

    assert!(soon(|| place.installed_commit().as_deref() == Some(THIRD)), "the newer passed build did not go in after SAW quit");
}
