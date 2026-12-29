use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub(crate) fn text_within(file: &Path, most_bytes: u64, what: &str) -> std::io::Result<String> {
    if fs::metadata(file)?.len() > most_bytes {
        return Err(std::io::Error::new(ErrorKind::InvalidData, format!("it is larger than {what} can be")));
    }
    fs::read_to_string(file)
}

pub(crate) fn text_written(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("json.new");
    let _ = fs::remove_file(&beside);
    let mut written = File::create_new(&beside)?;
    written.write_all(text.as_bytes())?;
    written.sync_all()?;
    if fs::read_to_string(&beside)? != text {
        let _ = fs::remove_file(&beside);
        return Err(std::io::Error::other("it did not read back as written"));
    }
    fs::rename(&beside, file)
}

const MOST_SET_ASIDE_IN_A_DAY: u32 = 99;

pub(crate) fn why_not_changed(error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "the disk is full".to_string(),
        ErrorKind::PermissionDenied => "SAW is not allowed to change the file or its folder".to_string(),
        ErrorKind::ReadOnlyFilesystem => "the disk cannot be written to".to_string(),
        _ => format!("the file could not be changed ({error})"),
    }
}

fn damaged_names<'a>(file: &'a Path, name: &'a str, date: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
    let numbered = (2..=MOST_SET_ASIDE_IN_A_DAY).map(|nth| format!("-{nth}"));
    std::iter::once(String::new()).chain(numbered).map(move |nth| file.with_file_name(format!("{name}.damaged-{date}{nth}.json")))
}

fn free_name(file: &Path, name: &str, called: &str, date: &str) -> Result<PathBuf, String> {
    damaged_names(file, name, date)
        .find_map(|aside| match aside.symlink_metadata() {
            Ok(_) => None,
            Err(error) if error.kind() == ErrorKind::NotFound => Some(Ok(aside)),
            Err(error) => Some(Err(why_not_changed(&error))),
        })
        .unwrap_or_else(|| Err(format!("{MOST_SET_ASIDE_IN_A_DAY} damaged {called} were already set aside today")))
}

pub(crate) fn set_aside(file: &Path, name: &str, called: &str, date: &str) -> Result<PathBuf, String> {
    let aside = free_name(file, name, called, date)?;
    fs::rename(file, &aside).map_err(|error| why_not_changed(&error))?;
    Ok(aside)
}
