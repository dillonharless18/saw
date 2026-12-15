use std::path::{Path, PathBuf};

pub(crate) const HELPER_PROGRAM: &str = "saw-plugin-helper";

fn plugin_helper_beside(app_program: &Path) -> PathBuf {
    app_program.with_file_name(HELPER_PROGRAM)
}

pub(crate) fn the_plugin_helper() -> PathBuf {
    std::env::current_exe().map(|exe| plugin_helper_beside(&exe)).unwrap_or_else(|_| PathBuf::from(HELPER_PROGRAM))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plugin_helper_is_found_beside_the_app() {
        assert_eq!(plugin_helper_beside(Path::new("/Applications/SAW.app/Contents/MacOS/saw")), Path::new("/Applications/SAW.app/Contents/MacOS/saw-plugin-helper"));
    }
}
