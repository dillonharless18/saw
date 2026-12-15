use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::helper_bundle::{HELPER_BUNDLE, HELPER_INFO, HELPER_PROGRAM, HelperPlace, SHIPPED_HELPERS, program_in, where_the_helper_is};

const RUNNER: &str = "./cargo-with-helpers.sh";
const BUNDLER: &str = "./bundle-plugin-helper.sh";
const BUNDLER_FROM_THE_APP_FOLDER: &str = "./src-tauri/bundle-plugin-helper.sh";
const A_SIGNING_IDENTITY: &str = "Developer ID Application: Someone (ABCDE12345)";
const HELPER_ENTITLEMENTS: &str = "helper/Entitlements.plist";
const LOADS_PLUGINS_OTHERS_SIGNED: &str = "com.apple.security.cs.disable-library-validation";

struct Shipped {
    helper: String,
    at: String,
    from: String,
}

fn shipped() -> [Shipped; 2] {
    [
        Shipped { helper: HELPER_PROGRAM.to_string(), at: format!("{SHIPPED_HELPERS}/{HELPER_BUNDLE}"), from: format!("../target/release/{HELPER_BUNDLE}") },
        Shipped { helper: saw_channel::HELPER.to_string(), at: format!("MacOS/{}", saw_channel::HELPER), from: format!("../target/release/{}", saw_channel::HELPER) },
    ]
}

fn package_folder() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn conf() -> Value {
    serde_json::from_str(&std::fs::read_to_string(package_folder().join("tauri.conf.json")).unwrap()).unwrap()
}

fn gaps(conf: &Value, shipped: &Shipped) -> Vec<String> {
    let Shipped { helper, at, from } = shipped;
    let mut gaps = Vec::new();
    if conf["build"]["runner"] != json!(RUNNER) {
        gaps.push(format!("tauri dev runs cargo itself, so {helper} is not built beside the dev app"));
    }
    if conf["bundle"]["macOS"]["files"][at] != json!(from) {
        gaps.push(format!("the bundle does not put {helper} in Contents/{at}"));
    }
    gaps
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("saw-helpers-ship-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

const LOG_ARGUMENTS_JOINED: &str = "echo \"$*\"";
const LOG_EACH_ARGUMENT_APART: &str = "printf '[%s]' \"$@\"; echo";

fn stand_in(folder: &Path, program: &str) -> PathBuf {
    stand_in_logging(folder, program, LOG_ARGUMENTS_JOINED)
}

fn stand_in_logging(folder: &Path, program: &str, how: &str) -> PathBuf {
    let log = folder.join(format!("{program}.log"));
    let stand_in = folder.join(program);
    std::fs::write(&stand_in, format!("#!/bin/sh\n{{ {how}; }} >> '{}'\n", log.display())).unwrap();
    std::fs::set_permissions(&stand_in, std::fs::Permissions::from_mode(0o755)).unwrap();
    log
}

fn called_with(arguments: &[&str]) -> String {
    arguments.iter().map(|argument| format!("[{argument}]")).collect()
}

fn with_stand_ins_first(folder: &Path) -> String {
    format!("{}:{}", folder.display(), std::env::var("PATH").unwrap_or_default())
}

fn lines_of(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log).unwrap_or_default().lines().map(str::to_owned).collect()
}

fn cargo_calls_when_the_runner_is_asked(args: &[&str], name: &str) -> Vec<String> {
    let folder = scratch(name);
    let log = stand_in(&folder, "cargo");
    let status = Command::new(package_folder().join(RUNNER)).args(args).env("PATH", with_stand_ins_first(&folder)).status().unwrap();
    assert!(status.success());
    lines_of(&log)
}

#[test]
fn every_helper_the_app_looks_for_is_built_beside_it_in_dev_and_shipped_in_the_bundle() {
    let conf = conf();
    let gaps: Vec<String> = shipped().iter().flat_map(|shipped| gaps(&conf, shipped)).collect();
    assert_eq!(gaps, Vec::<String>::new());
}

#[test]
fn a_config_that_leaves_a_helper_out_is_caught() {
    assert_eq!(
        gaps(&json!({ "build": {}, "bundle": {} }), &shipped()[0]),
        [
            "tauri dev runs cargo itself, so saw-plugin-helper is not built beside the dev app",
            "the bundle does not put saw-plugin-helper in Contents/Helpers/SAW Plugin Helper.app",
        ]
    );
}

#[test]
fn every_helper_is_a_program_of_this_package_so_building_its_programs_builds_the_helpers() {
    let bins = package_folder().join("src").join("bin");
    for Shipped { helper, .. } in shipped() {
        assert!(bins.join(format!("{helper}.rs")).is_file(), "{helper} is not a bin of the saw package");
    }
}

#[test]
fn before_tauri_dev_runs_the_app_the_runner_builds_all_its_programs_with_the_same_flags() {
    assert_eq!(
        cargo_calls_when_the_runner_is_asked(&["run", "--no-default-features", "--color", "always", "--", "--app-flag"], "dev"),
        [
            "build --bins --no-default-features --color always",
            "run --no-default-features --color always -- --app-flag",
        ]
    );
}

#[test]
fn any_other_cargo_command_passes_through_the_runner_unchanged() {
    assert_eq!(
        cargo_calls_when_the_runner_is_asked(&["build", "--bins", "--release"], "build"),
        ["build --bins --release"]
    );
}

#[test]
fn the_bundle_ships_only_the_helpers_the_app_looks_for() {
    let conf = conf();
    let mut in_the_bundle: Vec<&str> = conf["bundle"]["macOS"]["files"].as_object().unwrap().keys().map(String::as_str).collect();
    let mut looked_for: Vec<String> = shipped().into_iter().map(|shipped| shipped.at).collect();
    in_the_bundle.sort_unstable();
    looked_for.sort_unstable();
    assert_eq!(in_the_bundle, looked_for);
}

#[test]
fn the_shipped_app_looks_for_the_plugin_helper_inside_the_helper_app_the_bundle_ships() {
    let contents = Path::new("/Applications/SAW.app/Contents");
    assert_eq!(where_the_helper_is(&contents.join("MacOS/saw")), HelperPlace::Shipped(program_in(&contents.join(&shipped()[0].at))));
}

#[test]
fn before_tauri_bundles_the_app_the_plugin_helper_is_made_into_its_own_app() {
    assert_eq!(conf()["build"]["beforeBundleCommand"], json!(BUNDLER_FROM_THE_APP_FOLDER));
}

struct Bundled {
    release: PathBuf,
    bundle: PathBuf,
    codesign: Vec<String>,
}

fn bundled_for_release(name: &str, signing_identity: Option<&str>) -> Bundled {
    let folder = scratch(name);
    let release = folder.join("release");
    std::fs::create_dir_all(release.join(HELPER_BUNDLE).join("left from the last build")).unwrap();
    std::fs::write(release.join(HELPER_PROGRAM), "the release helper").unwrap();
    std::fs::write(release.join(saw_channel::HELPER), "the release mcp helper").unwrap();
    let codesign = stand_in_logging(&folder, "codesign", LOG_EACH_ARGUMENT_APART);
    let mut bundler = Command::new(package_folder().join(BUNDLER));
    bundler.arg(&release).env("PATH", with_stand_ins_first(&folder)).env_remove("APPLE_SIGNING_IDENTITY");
    if let Some(identity) = signing_identity {
        bundler.env("APPLE_SIGNING_IDENTITY", identity);
    }
    assert!(bundler.status().unwrap().success());
    Bundled { bundle: release.join(HELPER_BUNDLE), release, codesign: lines_of(&codesign) }
}

#[test]
fn the_release_plugin_helper_tauri_built_is_copied_into_a_fresh_app_with_the_helpers_info_plist() {
    let Bundled { bundle, .. } = bundled_for_release("release", None);

    assert_eq!(std::fs::read_to_string(program_in(&bundle)).unwrap(), "the release helper");
    assert_eq!(std::fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap(), HELPER_INFO);
    assert!(!bundle.join("left from the last build").exists());
}

fn helper_entitlements() -> PathBuf {
    package_folder().join(HELPER_ENTITLEMENTS)
}

#[test]
fn with_no_signing_identity_the_helper_app_is_signed_ad_hoc_with_its_entitlements_and_nothing_else_is_signed() {
    let Bundled { bundle, codesign, .. } = bundled_for_release("ad-hoc", None);
    let (entitlements, bundle) = (helper_entitlements().display().to_string(), bundle.display().to_string());
    assert_eq!(codesign, [called_with(&["--force", "--sign", "-", "--entitlements", &entitlements, &bundle])]);
}

#[test]
fn with_a_signing_identity_both_helpers_are_signed_for_notarization() {
    let Bundled { release, bundle, codesign } = bundled_for_release("identity", Some(A_SIGNING_IDENTITY));
    let (entitlements, bundle, mcp_helper) =
        (helper_entitlements().display().to_string(), bundle.display().to_string(), release.join(saw_channel::HELPER).display().to_string());
    let for_notarization = ["--force", "--sign", A_SIGNING_IDENTITY, "--options", "runtime", "--timestamp"];
    assert_eq!(
        codesign,
        [
            called_with(&[&for_notarization[..], &["--entitlements", &entitlements, &bundle]].concat()),
            called_with(&[&for_notarization[..], &[mcp_helper.as_str()]].concat()),
        ]
    );
}

#[test]
fn the_plugin_helper_is_entitled_only_to_load_plugins_their_makers_signed() {
    let as_json = Command::new("plutil").args(["-convert", "json", "-o", "-"]).arg(helper_entitlements()).output().unwrap();
    assert!(as_json.status.success());
    let entitlements: Value = serde_json::from_slice(&as_json.stdout).unwrap();
    assert_eq!(entitlements, json!({ LOADS_PLUGINS_OTHERS_SIGNED: true }));
}
