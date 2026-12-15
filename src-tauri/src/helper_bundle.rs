use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const HELPER_PROGRAM: &str = "saw-plugin-helper";
pub(crate) const HELPER_BUNDLE: &str = "SAW Plugin Helper.app";
pub(crate) const HELPER_INFO: &str = include_str!("../helper/Info.plist");
pub(crate) const SHIPPED_HELPERS: &str = "Helpers";
const BUNDLES: &str = "helper-bundles";
static BUILDS_IN_THIS_PROCESS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, PartialEq)]
pub(crate) enum HelperPlace {
    Shipped(PathBuf),
    ToBundle(PathBuf),
}

pub(crate) fn program_in(bundle: &Path) -> PathBuf {
    bundle.join("Contents").join("MacOS").join(HELPER_PROGRAM)
}

fn contents_of_the_app_around(program: &Path) -> Option<&Path> {
    let macos = program.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && app.extension()? == "app").then_some(contents)
}

pub(crate) fn where_the_helper_is(app_program: &Path) -> HelperPlace {
    match contents_of_the_app_around(app_program) {
        Some(contents) => HelperPlace::Shipped(program_in(&contents.join(SHIPPED_HELPERS).join(HELPER_BUNDLE))),
        None => HelperPlace::ToBundle(app_program.with_file_name(HELPER_PROGRAM)),
    }
}

fn key_of(length: u64, modified: SystemTime, info: &str) -> String {
    let mut hasher = DefaultHasher::new();
    length.hash(&mut hasher);
    modified.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos().hash(&mut hasher);
    info.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn file_name_of(bare: &Path) -> String {
    bare.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

fn keyed_name(stem: &str, key: &str) -> String {
    format!("{stem}-{key}")
}

fn is_a_key(text: &str) -> bool {
    text.len() == 16 && text.chars().all(|character| character.is_ascii_hexdigit())
}

fn stale<'a>(names: impl IntoIterator<Item = &'a str>, stem: &str, kept: &str) -> Vec<&'a str> {
    names.into_iter().filter(|name| *name != kept && name.strip_prefix(stem).and_then(|rest| rest.strip_prefix('-')).is_some_and(is_a_key)).collect()
}

fn build_bundle(bare: &Path, bundle: &Path) -> io::Result<()> {
    let program = program_in(bundle);
    std::fs::create_dir_all(program.parent().expect("a program in a bundle has a folder"))?;
    std::fs::copy(bare, &program)?;
    std::fs::write(bundle.join("Contents").join("Info.plist"), HELPER_INFO)
}

fn remove_stale(bundles: &Path, stem: &str, kept: &str) {
    let Ok(entries) = std::fs::read_dir(bundles) else { return };
    let names: Vec<String> = entries.filter_map(|entry| entry.ok()).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    for name in stale(names.iter().map(String::as_str), stem, kept) {
        let _ = std::fs::remove_dir_all(bundles.join(name));
    }
}

struct Bundle {
    bundles: PathBuf,
    name: String,
    keyed: String,
}

fn bundle_of(bare: &Path) -> io::Result<Bundle> {
    let found = std::fs::metadata(bare)?;
    let name = file_name_of(bare);
    let keyed = keyed_name(&name, &key_of(found.len(), found.modified()?, HELPER_INFO));
    Ok(Bundle { bundles: bare.with_file_name(BUNDLES), name, keyed })
}

fn built(bare: &Path, bundle: &Bundle) -> io::Result<PathBuf> {
    let keyed = bundle.bundles.join(&bundle.keyed);
    let program = program_in(&keyed.join(HELPER_BUNDLE));
    if program.is_file() {
        return Ok(program);
    }
    let build = BUILDS_IN_THIS_PROCESS.fetch_add(1, Ordering::Relaxed);
    let building = bundle.bundles.join(format!(".{}-{}-{build}", bundle.keyed, std::process::id()));
    let made = build_bundle(bare, &building.join(HELPER_BUNDLE)).and_then(|()| std::fs::rename(&building, &keyed));
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&building);
    }
    match made {
        Err(error) if !program.is_file() => Err(error),
        _ => Ok(program),
    }
}

pub fn bundled(bare: &Path) -> io::Result<PathBuf> {
    built(bare, &bundle_of(bare)?)
}

pub fn bundled_in_place_of_older_bundles(bare: &Path) -> io::Result<PathBuf> {
    let bundle = bundle_of(bare)?;
    let program = built(bare, &bundle)?;
    remove_stale(&bundle.bundles, &bundle.name, &bundle.keyed);
    Ok(program)
}

fn the_plugin_helper(bundling: fn(&Path) -> io::Result<PathBuf>) -> PathBuf {
    let Ok(exe) = std::env::current_exe() else { return PathBuf::from(HELPER_PROGRAM) };
    match where_the_helper_is(&exe) {
        HelperPlace::Shipped(program) => program,
        HelperPlace::ToBundle(bare) => bundling(&bare).unwrap_or(bare),
    }
}

pub(crate) fn the_plugin_helper_at_launch() -> PathBuf {
    the_plugin_helper(bundled_in_place_of_older_bundles)
}

pub(crate) fn the_plugin_helper_now() -> PathBuf {
    the_plugin_helper(bundled)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-helper-bundle-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn in_the_shipped_app_the_helper_is_its_own_app_in_the_apps_helpers() {
        assert_eq!(
            where_the_helper_is(Path::new("/Applications/SAW.app/Contents/MacOS/saw")),
            HelperPlace::Shipped(PathBuf::from("/Applications/SAW.app/Contents/Helpers/SAW Plugin Helper.app/Contents/MacOS/saw-plugin-helper"))
        );
    }

    #[test]
    fn in_dev_the_helper_built_beside_the_app_is_to_be_bundled() {
        assert_eq!(where_the_helper_is(Path::new("/code/saw/target/debug/saw")), HelperPlace::ToBundle(PathBuf::from("/code/saw/target/debug/saw-plugin-helper")));
    }

    #[test]
    fn a_program_merely_in_a_folder_named_macos_is_not_taken_for_a_shipped_app() {
        assert_eq!(where_the_helper_is(Path::new("/code/Contents/MacOS/saw")), HelperPlace::ToBundle(PathBuf::from("/code/Contents/MacOS/saw-plugin-helper")));
    }

    #[test]
    fn a_rebuilt_helper_or_a_changed_info_plist_gets_a_new_bundle() {
        let built = UNIX_EPOCH + Duration::from_secs(1_000);
        let key = key_of(10, built, HELPER_INFO);
        assert_eq!(key, key_of(10, built, HELPER_INFO));
        assert_ne!(key, key_of(11, built, HELPER_INFO));
        assert_ne!(key, key_of(10, built + Duration::from_nanos(1), HELPER_INFO));
        assert_ne!(key, key_of(10, built, "another"));
    }

    #[test]
    fn only_the_older_bundles_of_the_same_helper_are_stale() {
        let names = ["saw-plugin-helper-0000000000000001", "saw-plugin-helper-0000000000000002", "saw-fake-plugin-helper-0000000000000001", ".saw-plugin-helper-0000000000000001-7-8"];
        assert_eq!(stale(names, "saw-plugin-helper", "saw-plugin-helper-0000000000000002"), ["saw-plugin-helper-0000000000000001"]);
    }

    #[test]
    fn the_bare_helper_is_copied_into_an_app_bundle_with_the_helpers_info_plist() {
        let folder = scratch("copied");
        let bare = folder.join("saw-fake-plugin-helper");
        std::fs::write(&bare, "the program").unwrap();

        let program = bundled(&bare).unwrap();

        let bundle = program.parent().unwrap().parent().unwrap().parent().unwrap();
        assert_eq!(bundle.file_name().unwrap(), HELPER_BUNDLE);
        assert_eq!(program, program_in(bundle));
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "the program");
        assert!(!std::fs::symlink_metadata(&program).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap(), HELPER_INFO);
    }

    #[test]
    fn the_same_helper_is_bundled_once_and_a_rebuilt_one_gets_a_bundle_of_its_own() {
        let folder = scratch("rebuilt");
        let bare = folder.join("saw-plugin-helper");
        std::fs::write(&bare, "first").unwrap();
        let first = bundled(&bare).unwrap();
        assert_eq!(bundled(&bare).unwrap(), first);

        std::fs::write(&bare, "second build").unwrap();
        let second = bundled(&bare).unwrap();

        assert_ne!(second, first);
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "second build");
        assert!(first.is_file());
    }

    #[test]
    fn bundling_at_launch_removes_the_older_bundles_of_the_same_helper_only() {
        let folder = scratch("at-launch");
        let bare = folder.join("saw-plugin-helper");
        let other = folder.join("saw-fake-plugin-helper");
        std::fs::write(&bare, "first").unwrap();
        std::fs::write(&other, "another helper").unwrap();
        let first = bundled(&bare).unwrap();
        let others = bundled(&other).unwrap();

        std::fs::write(&bare, "second build").unwrap();
        let second = bundled_in_place_of_older_bundles(&bare).unwrap();

        assert!(second.is_file());
        assert!(!first.exists());
        assert!(others.is_file());
    }

    #[test]
    fn many_threads_bundling_the_same_helper_at_once_all_get_the_one_bundle() {
        let folder = scratch("at-once");
        let bare = folder.join("saw-plugin-helper");
        std::fs::write(&bare, "the program").unwrap();

        let bundling: Vec<_> = (0..16).map(|_| {
            let bare = bare.clone();
            std::thread::spawn(move || bundled(&bare).unwrap())
        }).collect();
        let programs: Vec<PathBuf> = bundling.into_iter().map(|thread| thread.join().unwrap()).collect();

        assert!(programs.iter().all(|program| *program == programs[0] && program.is_file()));
        assert_eq!(std::fs::read_dir(folder.join(BUNDLES)).unwrap().count(), 1);
    }
}
