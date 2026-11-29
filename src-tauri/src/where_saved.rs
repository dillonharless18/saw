use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum WhereSaved {
    #[default]
    NotYet,
    NotYetWithAConversationWaiting,
    In(PathBuf),
}

impl WhereSaved {
    pub(crate) fn folder(&self) -> Option<&Path> {
        match self {
            WhereSaved::NotYet | WhereSaved::NotYetWithAConversationWaiting => None,
            WhereSaved::In(folder) => Some(folder),
        }
    }

    pub(crate) fn conversation_waiting(&self) -> bool {
        matches!(self, WhereSaved::NotYetWithAConversationWaiting)
    }

    pub(crate) fn with_conversation_sent(self, has_entries: bool) -> Self {
        match self {
            WhereSaved::In(folder) => WhereSaved::In(folder),
            _ if has_entries => WhereSaved::NotYetWithAConversationWaiting,
            _ => WhereSaved::NotYet,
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

    fn song() -> PathBuf {
        PathBuf::from("/Music/SAW/Song.saw")
    }

    #[test]
    fn a_project_never_saved_has_no_folder() {
        assert_eq!(WhereSaved::default(), WhereSaved::NotYet);
        assert_eq!(WhereSaved::from(None).folder(), None);
        assert_eq!(WhereSaved::NotYetWithAConversationWaiting.folder(), None);
    }

    #[test]
    fn a_saved_project_has_the_folder_it_was_saved_in() {
        assert_eq!(WhereSaved::from(Some(song())).folder(), Some(song().as_path()));
    }

    #[test]
    fn a_conversation_sent_with_no_folder_to_go_to_waits_for_the_first_save() {
        let waiting = WhereSaved::NotYet.with_conversation_sent(true);
        assert!(waiting.conversation_waiting());
        assert!(waiting.with_conversation_sent(true).conversation_waiting());
        assert!(!WhereSaved::NotYet.conversation_waiting());
    }

    #[test]
    fn an_empty_conversation_sent_after_clear_chat_no_longer_waits() {
        assert_eq!(WhereSaved::NotYetWithAConversationWaiting.with_conversation_sent(false), WhereSaved::NotYet);
    }

    #[test]
    fn a_conversation_sent_to_a_saved_project_is_written_there_and_does_not_wait() {
        assert_eq!(WhereSaved::In(song()).with_conversation_sent(true), WhereSaved::In(song()));
        assert!(!WhereSaved::In(song()).conversation_waiting());
    }

    #[test]
    fn new_open_and_a_save_leave_no_conversation_waiting() {
        let new = WhereSaved::from(None);
        let opened = WhereSaved::from(Some(song()));
        let saved = WhereSaved::In(song());
        assert!([new, opened, saved].iter().all(|state| !state.conversation_waiting()));
    }
}
