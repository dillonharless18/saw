use std::path::{Path, PathBuf};

pub const SOCKET: &str = "mcp.sock";
pub const HELPER: &str = "saw-mcp-helper";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Mac,
    Linux,
}

impl Os {
    #[cfg(target_os = "macos")]
    pub const THIS: Os = Os::Mac;
    #[cfg(not(target_os = "macos"))]
    pub const THIS: Os = Os::Linux;
}

pub fn saw_folder(os: Os, home: &Path, data_home: Option<&Path>, app_id: &str) -> PathBuf {
    match os {
        Os::Mac => home.join("Library").join("Application Support").join(app_id),
        Os::Linux => data_home.filter(|folder| folder.is_absolute()).map_or_else(|| home.join(".local").join("share"), Path::to_path_buf).join(app_id),
    }
}

pub fn socket_in(folder: &Path) -> PathBuf {
    folder.join(SOCKET)
}

pub fn link_in(folder: &Path) -> PathBuf {
    folder.join(HELPER)
}

pub fn home_folder(app_id: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    home.is_absolute().then(|| saw_folder(Os::THIS, &home, data_home.as_deref(), app_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_ID: &str = "com.saw.app";

    #[test]
    fn on_a_mac_saw_keeps_the_channel_in_its_application_support_folder() {
        let folder = saw_folder(Os::Mac, Path::new("/Users/ada"), Some(Path::new("/elsewhere")), APP_ID);

        assert_eq!(folder, PathBuf::from("/Users/ada/Library/Application Support/com.saw.app"));
        assert_eq!(socket_in(&folder), PathBuf::from("/Users/ada/Library/Application Support/com.saw.app/mcp.sock"));
        assert_eq!(link_in(&folder), PathBuf::from("/Users/ada/Library/Application Support/com.saw.app/saw-mcp-helper"));
    }

    #[test]
    fn on_linux_saw_keeps_it_in_the_data_folder_named_or_the_usual_one() {
        assert_eq!(saw_folder(Os::Linux, Path::new("/home/ada"), Some(Path::new("/data")), APP_ID), PathBuf::from("/data/com.saw.app"));
        assert_eq!(saw_folder(Os::Linux, Path::new("/home/ada"), None, APP_ID), PathBuf::from("/home/ada/.local/share/com.saw.app"));
        assert_eq!(saw_folder(Os::Linux, Path::new("/home/ada"), Some(Path::new("relative")), APP_ID), PathBuf::from("/home/ada/.local/share/com.saw.app"));
    }
}
