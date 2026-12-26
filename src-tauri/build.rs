#[path = "src/this_copy/identity.rs"]
mod identity;

const HELPER_INFO: &str = "helper/Info.plist";
const PLUGIN_HELPERS: [&str; 2] = ["saw-plugin-helper", "saw-fake-plugin-helper"];
const CONFIG: &str = "tauri.conf.json";
const CONFIG_GIVEN_TO_THE_TAURI_CLI: &str = "TAURI_CONFIG";

fn this_copy() -> identity::Identity {
    let conf = serde_json::from_str(&std::fs::read_to_string(CONFIG).expect("tauri.conf.json is readable")).expect("tauri.conf.json is JSON");
    let patch = std::env::var(CONFIG_GIVEN_TO_THE_TAURI_CLI).ok().map(|given| serde_json::from_str(&given).expect("the config given to the Tauri CLI is JSON"));
    identity::identity_of(&conf, patch.as_ref())
}

fn main() {
    println!("cargo:rerun-if-changed={HELPER_INFO}");
    println!("cargo:rerun-if-changed={CONFIG}");
    println!("cargo:rerun-if-env-changed={CONFIG_GIVEN_TO_THE_TAURI_CLI}");
    let copy = this_copy();
    if let Err(refusal) = identity::built_as_its_identity_says(&copy, std::env::var_os("CARGO_FEATURE_CHECK_COPY").is_some()) {
        panic!("{refusal}");
    }
    let identity::Identity { app_id, product } = copy;
    println!("cargo:rustc-env=SAW_APP_ID={app_id}");
    println!("cargo:rustc-env=SAW_PRODUCT_NAME={product}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let info = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(HELPER_INFO);
        for helper in PLUGIN_HELPERS {
            println!("cargo:rustc-link-arg-bin={helper}=-Wl,-sectcreate,__TEXT,__info_plist,{}", info.display());
        }
    }
    tauri_build::build()
}
