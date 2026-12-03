use std::io;
use std::path::{Path, PathBuf};

use crate::place::HELPER;

pub fn helper_beside(app: &Path) -> Option<PathBuf> {
    app.parent().map(|folder| folder.join(HELPER))
}

fn points_at(link: &Path, helper: &Path) -> bool {
    std::fs::read_link(link).is_ok_and(|target| target == helper)
}

pub fn refresh_link(link: &Path, helper: &Path) -> io::Result<()> {
    if points_at(link, helper) {
        return Ok(());
    }
    let folder = link.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the helper's link has no folder"))?;
    std::fs::create_dir_all(folder)?;
    let fresh = folder.join(format!(".{HELPER}.{}", std::process::id()));
    let _ = std::fs::remove_file(&fresh);
    std::os::unix::fs::symlink(helper, &fresh)?;
    std::fs::rename(&fresh, link)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("saw-link-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_helper_sits_beside_the_app_in_the_bundle() {
        assert_eq!(
            helper_beside(Path::new("/Applications/SAW.app/Contents/MacOS/saw")),
            Some(PathBuf::from("/Applications/SAW.app/Contents/MacOS/saw-mcp-helper"))
        );
    }

    #[test]
    fn the_link_is_made_and_follows_the_app_when_it_moves() {
        let folder = scratch("moves");
        let link = folder.join("support").join(HELPER);
        let first = folder.join("Applications").join(HELPER);
        let moved = folder.join("Moved").join(HELPER);

        refresh_link(&link, &first).unwrap();
        let made = std::fs::read_link(&link).unwrap();
        refresh_link(&link, &moved).unwrap();
        let followed = std::fs::read_link(&link).unwrap();
        refresh_link(&link, &moved).unwrap();

        assert_eq!((made, followed), (first, moved.clone()));
        assert_eq!(std::fs::read_link(&link).unwrap(), moved);
        assert_eq!(std::fs::read_dir(folder.join("support")).unwrap().count(), 1, "no leftover link");
    }

    #[test]
    fn a_file_where_the_link_goes_is_replaced_by_the_link() {
        let folder = scratch("replaced");
        let link = folder.join(HELPER);
        std::fs::write(&link, "old").unwrap();

        refresh_link(&link, Path::new("/Applications/SAW.app/Contents/MacOS/saw-mcp-helper")).unwrap();

        assert_eq!(std::fs::read_link(&link).unwrap(), PathBuf::from("/Applications/SAW.app/Contents/MacOS/saw-mcp-helper"));
    }
}
