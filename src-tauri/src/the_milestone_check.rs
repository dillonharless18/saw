use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CHECK_BUILDER: &str = "build-saw-check.sh";
const RELEASE_BUILD: &str = "release-build.sh";
const RUNNER: &str = "run-saw-check.sh";
const A_SIGNING_IDENTITY: &str = "Developer ID Application: Someone (ABCDE12345)";
const COMMIT: &str = "4444444";

fn repo_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn executable(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn said(output: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

fn path_with(bin: &Path) -> String {
    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default())
}

fn stand_in_tauri(log: &Path) -> String {
    format!(
        r#"#!/bin/sh
echo "[$*] signing=[${{APPLE_SIGNING_IDENTITY-}}] commit=[$VITE_SAW_COMMIT]" >> '{}'
[ -z "$FAKE_BUILD_FAILS" ] || exit 1
[ -z "$FAKE_CHANGED_DURING_BUILD" ] || echo " M ui/App.tsx" > "$FAKE_CHANGED_DURING_BUILD"
app="target/release/bundle/macos/SAW Check.app"
mkdir -p "$app/Contents/MacOS"
plutil -create xml1 "$app/Contents/Info.plist"
plutil -insert CFBundleIdentifier -string "${{FAKE_IDENTIFIER:-com.saw.app.check}}" "$app/Contents/Info.plist"
"#,
        log.display()
    )
}

const STAND_IN_GIT: &str = r#"#!/bin/sh
case "$*" in
  *rev-parse*) echo "$FAKE_COMMIT" ;;
  *status*) printf '%s' "$FAKE_CHANGES"; [ -z "$FAKE_CHANGED_DURING_BUILD" ] || cat "$FAKE_CHANGED_DURING_BUILD" 2>/dev/null ;;
esac
"#;

struct CheckBuild {
    checkout: PathBuf,
    bin: PathBuf,
    builds: PathBuf,
}

fn check_build(name: &str) -> CheckBuild {
    let root = saw_test_folders::scratch(&format!("milestone-check-build-{name}"));
    let checkout = root.join("checkout");
    let builds = root.join("builds.log");
    for script in [CHECK_BUILDER, RELEASE_BUILD] {
        executable(&checkout.join("scripts").join(script), &std::fs::read_to_string(repo_folder().join("scripts").join(script)).unwrap());
    }
    executable(&checkout.join("node_modules/.bin/tauri"), &stand_in_tauri(&builds));
    executable(&root.join("bin/git"), STAND_IN_GIT);
    CheckBuild { checkout, bin: root.join("bin"), builds }
}

impl CheckBuild {
    fn run(&self, more: &[(&str, &str)]) -> Output {
        let mut command = Command::new(self.checkout.join("scripts").join(CHECK_BUILDER));
        command
            .env("PATH", path_with(&self.bin))
            .env("FAKE_COMMIT", COMMIT)
            .env("FAKE_CHANGES", "")
            .env("FAKE_BUILD_FAILS", "")
            .env("FAKE_CHANGED_DURING_BUILD", "")
            .env("APPLE_SIGNING_IDENTITY", A_SIGNING_IDENTITY);
        for (name, value) in more {
            command.env(name, value);
        }
        command.output().unwrap()
    }

    fn builds(&self) -> Vec<String> {
        std::fs::read_to_string(&self.builds).unwrap_or_default().lines().map(str::to_owned).collect()
    }

    fn built(&self) -> PathBuf {
        self.checkout.canonicalize().unwrap().join("target/release/bundle/macos/SAW Check.app")
    }
}

#[test]
fn saw_check_is_built_from_the_commit_under_its_own_config_with_no_signing_identity() {
    let place = check_build("builds");

    let output = place.run(&[]);

    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(place.builds(), [format!("[build --config src-tauri/tauri.check.conf.json --bundles app] signing=[] commit=[{COMMIT}]")]);
    assert_eq!(said(&output).trim(), format!("SAW Check built from commit {COMMIT}: {}", place.built().display()));
}

#[test]
fn saw_check_is_not_built_from_uncommitted_changes() {
    let place = check_build("changes");

    let output = place.run(&[("FAKE_CHANGES", " M ui/check/scripts.ts")]);

    assert!(!output.status.success());
    assert!(said(&output).contains("not committed"));
    assert!(place.builds().is_empty());
}

#[test]
fn a_failed_check_build_leaves_no_saw_check_behind_from_an_earlier_commit() {
    let place = check_build("failed");
    assert!(place.run(&[]).status.success());

    let output = place.run(&[("FAKE_BUILD_FAILS", "yes")]);

    assert!(!output.status.success());
    assert!(said(&output).contains("the build failed"));
    assert!(!place.built().exists());
}

#[test]
fn a_build_under_another_identifier_is_not_called_saw_check() {
    let place = check_build("identifier");

    let output = place.run(&[("FAKE_IDENTIFIER", "com.saw.app")]);

    assert!(!output.status.success());
    assert!(said(&output).contains("is not com.saw.app.check"));
}

const STAND_IN_OPEN: &str = r#"#!/bin/sh
[ "$1 $2 $4" = "-g -n --args" ] || exit 9
app="$3"
shift 4
"$app/Contents/MacOS/saw" "$@" </dev/null >/dev/null 2>&1 &
"#;

fn stand_in_saw_check() -> String {
    format!(
        r#"#!/bin/sh
folder="$2"
mkdir -p "$folder/pictures" "$folder/exports/smoke"
echo picture > "$folder/pictures/launch.png"
echo sound > "$folder/exports/smoke/Master.wav"
echo song > "$folder/songs/made-by-the-run.saw"
sleep 1
printf '{{ "script": "smoke", "passed": %s, "builtFrom": "{COMMIT}", "steps": [] }}' "$(cat "$(dirname "$0")/passes")" > "$folder/report.json"
"#
    )
}

struct Run {
    app: PathBuf,
    bin: PathBuf,
    folder: PathBuf,
}

fn run_place(name: &str, passes: bool) -> Run {
    let root = saw_test_folders::scratch(&format!("milestone-check-run-{name}"));
    let app = root.join("SAW Check.app");
    executable(&app.join("Contents/MacOS/saw"), &stand_in_saw_check());
    std::fs::write(app.join("Contents/MacOS/passes"), if passes { "true" } else { "false" }).unwrap();
    executable(&root.join("bin/open"), STAND_IN_OPEN);
    Run { app, bin: root.join("bin"), folder: root.join("run") }
}

impl Run {
    fn run(&self) -> Output {
        Command::new(repo_folder().join("scripts").join(RUNNER)).arg(&self.app).arg(&self.folder).arg("smoke").arg("30").env("PATH", path_with(&self.bin)).output().unwrap()
    }

    fn kept(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }
}

#[test]
fn a_passed_run_clears_its_songs_and_exports_and_keeps_the_report_and_pictures() {
    let run = run_place("passed", true);

    let output = run.run();

    assert!(output.status.success(), "{}", said(&output));
    assert_eq!(run.kept(), ["pictures", "report.json"]);
    assert!(run.folder.join("pictures/launch.png").exists());
}

#[test]
fn a_failed_run_keeps_everything_and_says_where() {
    let run = run_place("failed", false);

    let output = run.run();

    assert_eq!(output.status.code(), Some(1), "{}", said(&output));
    assert_eq!(run.kept(), ["exports", "pictures", "report.json", "songs"]);
    assert!(run.folder.join("songs/made-by-the-run.saw").exists());
    assert!(said(&output).contains(&run.folder.canonicalize().unwrap().join("report.json").display().to_string()), "{}", said(&output));
}

#[test]
fn a_checkout_that_changes_during_the_build_leaves_no_saw_check() {
    let place = check_build("changed-during");
    let changed = place.checkout.parent().unwrap().join("changed");

    let output = place.run(&[("FAKE_CHANGED_DURING_BUILD", changed.to_str().unwrap())]);

    assert!(!output.status.success());
    assert!(said(&output).contains("changed while it ran"), "{}", said(&output));
    assert!(!place.built().exists());
}
