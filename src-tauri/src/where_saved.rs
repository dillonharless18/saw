use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum WhereSaved {
    #[default]
    NotYet,
    In(PathBuf),
}

impl WhereSaved {
    pub(crate) fn folder(&self) -> Option<&Path> {
        match self {
            WhereSaved::NotYet => None,
            WhereSaved::In(folder) => Some(folder),
        }
    }
}

impl From<Option<PathBuf>> for WhereSaved {
    fn from(folder: Option<PathBuf>) -> Self {
        folder.map_or(WhereSaved::NotYet, WhereSaved::In)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_never_saved_has_no_folder() {
        assert_eq!(WhereSaved::default(), WhereSaved::NotYet);
        assert_eq!(WhereSaved::from(None).folder(), None);
    }

    #[test]
    fn a_saved_project_has_the_folder_it_was_saved_in() {
        let folder = PathBuf::from("/Music/SAW/Song.saw");
        assert_eq!(WhereSaved::from(Some(folder.clone())).folder(), Some(folder.as_path()));
    }
}
