use std::cell::RefCell;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub fn scratch(label: &str) -> PathBuf {
    #[expect(clippy::disallowed_methods, reason = "this is the one place a test's scratch path is made under the temp folder")]
    let path = std::env::temp_dir().join(format!("saw-test-{}-{:016x}-{label}", std::process::id(), this_tests_mark()));
    let left_by_an_earlier_run = remove_all(std::slice::from_ref(&path));
    assert!(left_by_an_earlier_run.is_empty(), "{path:?} is left from an earlier run and cannot be removed");
    ASKED_FOR_ON_THIS_THREAD.with(|asked| asked.borrow_mut().0.push(path.clone()));
    path
}

fn this_tests_mark() -> u64 {
    let mut hasher = DefaultHasher::new();
    std::thread::current().name().hash(&mut hasher);
    hasher.finish()
}

pub fn remove_all(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths.iter().filter(|path| !removed(path)).cloned().collect()
}

fn removed(path: &Path) -> bool {
    let attempt = match fs::symlink_metadata(path) {
        Ok(found) if found.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(missing) => Err(missing),
    };
    attempt.is_ok() || fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

struct AskedFor(Vec<PathBuf>);

impl Drop for AskedFor {
    fn drop(&mut self) {
        let left_behind = remove_all(&self.0);
        if !left_behind.is_empty() {
            eprintln!("the test ended and left these behind in the temp folder: {left_behind:?}");
            std::process::abort();
        }
    }
}

thread_local! {
    static ASKED_FOR_ON_THIS_THREAD: RefCell<AskedFor> = const { RefCell::new(AskedFor(Vec::new())) };
}
