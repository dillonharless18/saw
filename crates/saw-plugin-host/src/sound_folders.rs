use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const DEEPEST_FOLDER: usize = 8;

fn hidden(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|its| its.to_string_lossy().eq_ignore_ascii_case(extension))
}

fn relative(path: &Path, root: &Path) -> Option<String> {
    let parts: Vec<String> = path.strip_prefix(root).ok()?.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
    Some(parts.join("/"))
}

fn walked(folder: &Path, root: &Path, extension: &str, depth: usize, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let (path, Ok(kind)) = (entry.path(), entry.file_type()) else { continue };
        if hidden(&entry.file_name()) {
            continue;
        }
        if kind.is_dir() && depth < DEEPEST_FOLDER {
            walked(&path, root, extension, depth + 1, found);
        } else if kind.is_file() && has_extension(&path, extension) {
            found.extend(relative(&path, root));
        }
    }
}

pub fn listed_under(root: &Path, extension: &str) -> io::Result<Vec<String>> {
    fs::read_dir(root)?;
    let mut found = Vec::new();
    walked(root, root, extension, 1, &mut found);
    found.sort_unstable();
    Ok(found)
}

fn inside_a_root(path: &str) -> bool {
    !Path::new(path).is_absolute() && !path.split('/').any(|part| part == "..")
}

pub fn root_holding(candidates: &[PathBuf], path: &str) -> Option<PathBuf> {
    inside_a_root(path).then_some(())?;
    candidates.iter().find(|root| root.join(path).is_file()).cloned()
}

pub fn first_held(candidates: &[PathBuf], paths: &[String]) -> Option<(String, PathBuf)> {
    paths.iter().find_map(|path| Some((path.clone(), root_holding(candidates, path)?)))
}
