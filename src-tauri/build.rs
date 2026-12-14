const HELPER_INFO: &str = "helper/Info.plist";
const PLUGIN_HELPERS: [&str; 2] = ["saw-plugin-helper", "saw-fake-plugin-helper"];

fn main() {
    println!("cargo:rerun-if-changed={HELPER_INFO}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let info = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(HELPER_INFO);
        for helper in PLUGIN_HELPERS {
            println!("cargo:rustc-link-arg-bin={helper}=-Wl,-sectcreate,__TEXT,__info_plist,{}", info.display());
        }
    }
    tauri_build::build()
}
