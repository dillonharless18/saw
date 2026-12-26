use std::path::{Path, PathBuf};

use saw_channel::{Os, link_in, saw_folder, socket_in};
use serde_json::Value;

use super::identity::{CHECK_COPY, Identity, built_as_its_identity_says, identity_of};
use super::{APP_ID, PRODUCT};
use crate::settings::{SettingChange, change_settings_in, settings_file_in, settings_in};

const STABLE: &str = "com.saw.app";
const DEV: &str = "com.saw.app.dev";

fn config(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(name)).unwrap()).unwrap()
}

fn stable() -> Identity {
    identity_of(&config("tauri.conf.json"), None)
}

fn dev() -> Identity {
    identity_of(&config("tauri.conf.json"), Some(&config("tauri.dev.conf.json")))
}

fn check() -> Identity {
    identity_of(&config("tauri.conf.json"), Some(&config("tauri.check.conf.json")))
}

fn identity(app_id: &str, product: &str) -> Identity {
    Identity { app_id: app_id.to_string(), product: product.to_string() }
}

fn application_support_of(home: &Path, app_id: &str) -> PathBuf {
    saw_folder(Os::Mac, home, None, app_id)
}

#[test]
fn the_stable_copy_is_saw_under_the_identifier_the_users_settings_already_live_in() {
    assert_eq!(stable(), identity(STABLE, "SAW"));
}

#[test]
fn the_dev_copy_is_saw_dev_under_its_own_identifier() {
    assert_eq!(dev(), identity(DEV, "SAW Dev"));
}

#[test]
fn the_dev_config_changes_nothing_but_the_name_and_the_identifier() {
    let keys: Vec<String> = config("tauri.dev.conf.json").as_object().unwrap().keys().filter(|key| *key != "$schema").cloned().collect();

    assert_eq!(keys, ["identifier", "productName"]);
}

#[test]
fn a_build_given_no_other_config_is_the_stable_copy() {
    assert_eq!(identity(APP_ID, PRODUCT), stable());
}

#[test]
fn a_patch_that_names_neither_keeps_the_configs_own() {
    assert_eq!(identity_of(&config("tauri.conf.json"), Some(&serde_json::json!({ "version": "9.9.9" }))), stable());
}

#[test]
fn the_two_copies_reach_ai_apps_through_their_own_socket_and_helper() {
    let home = Path::new("/Users/ada");
    let (stable, dev) = (application_support_of(home, STABLE), application_support_of(home, DEV));

    assert_eq!(socket_in(&dev), PathBuf::from("/Users/ada/Library/Application Support/com.saw.app.dev/mcp.sock"));
    assert_ne!(socket_in(&stable), socket_in(&dev));
    assert_ne!(link_in(&stable), link_in(&dev));
    assert!(!dev.starts_with(&stable) && !stable.starts_with(&dev));
}

#[test]
fn a_setting_changed_in_one_copy_is_not_seen_in_the_other() {
    let home = saw_test_folders::scratch("two-copies-settings");
    let file_of = |app_id: &str| settings_file_in(&application_support_of(&home, app_id));
    std::fs::create_dir_all(file_of(STABLE).parent().unwrap()).unwrap();
    std::fs::create_dir_all(file_of(DEV).parent().unwrap()).unwrap();

    change_settings_in(&file_of(STABLE), SettingChange::LetAiAppsConnect(true)).unwrap();
    change_settings_in(&file_of(DEV), SettingChange::AskBeforeDiscardingAProposal(false)).unwrap();

    let (in_stable, in_dev) = (settings_in(&file_of(STABLE)), settings_in(&file_of(DEV)));
    assert_eq!((in_stable.let_ai_apps_connect, in_stable.ask_before_discarding_a_proposal), (true, true));
    assert_eq!((in_dev.let_ai_apps_connect, in_dev.ask_before_discarding_a_proposal), (false, false));
}

#[test]
fn the_check_copy_is_saw_check_under_its_own_identifier() {
    assert_eq!(check(), identity(CHECK_COPY, "SAW Check"));
    assert!(!application_support_of(Path::new("/Users/ada"), CHECK_COPY).starts_with(application_support_of(Path::new("/Users/ada"), STABLE)));
}

#[test]
fn the_check_copy_is_built_with_its_feature_and_the_pages_check_mode() {
    let build = &config("tauri.check.conf.json")["build"];

    assert_eq!(build["features"], serde_json::json!(["check-copy"]));
    assert_eq!(build["beforeBuildCommand"], "npm run build -- --mode check");
}

#[test]
fn only_the_check_copy_is_built_with_the_check_feature() {
    assert_eq!(built_as_its_identity_says(&check(), true), Ok(()));
    assert_eq!(built_as_its_identity_says(&stable(), false), Ok(()));
    assert_eq!(built_as_its_identity_says(&dev(), false), Ok(()));
    assert!(built_as_its_identity_says(&check(), false).unwrap_err().contains("only with the check-copy feature"));
    assert!(built_as_its_identity_says(&stable(), true).unwrap_err().contains("not into com.saw.app"));
    assert!(built_as_its_identity_says(&dev(), true).unwrap_err().contains("not into com.saw.app.dev"));
}

#[test]
fn the_check_window_is_saws_window_kept_out_of_the_way() {
    let main = config("tauri.conf.json")["app"]["windows"][0].as_object().unwrap().clone();
    let mut kept_back = config("tauri.check.conf.json")["app"]["windows"][0].as_object().unwrap().clone();

    for (key, value) in [("focus", false), ("alwaysOnBottom", true), ("incognito", true)] {
        assert_eq!(kept_back.remove(key), Some(Value::Bool(value)), "{key}");
    }
    assert_eq!(kept_back.remove("title"), Some(Value::from("SAW Check")));
    let mut main_untitled = main;
    main_untitled.remove("title");
    assert_eq!(kept_back, main_untitled);
}

#[test]
fn no_copy_claims_saws_files_or_links_with_macos() {
    let conf = config("tauri.conf.json");
    let info_plist = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Info.plist")).unwrap();

    for patch in ["tauri.dev.conf.json", "tauri.check.conf.json"].map(config) {
        assert!(patch["bundle"].is_null() && patch["plugins"].is_null(), "{patch}");
    }
    assert!(conf["bundle"]["fileAssociations"].is_null());
    assert!(conf["plugins"]["deep-link"].is_null());
    for claim in ["CFBundleDocumentTypes", "CFBundleURLTypes", "UTExportedTypeDeclarations"] {
        assert!(!info_plist.contains(claim), "{claim}");
    }
}
