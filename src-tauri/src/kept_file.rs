use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::Path;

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
