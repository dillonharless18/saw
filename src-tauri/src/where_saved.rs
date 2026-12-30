use std::path::{Path, PathBuf};

use saw_core::Session;
use saw_core::storage::{ChatEntry, LyricsCard};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum WhereSaved {
    #[default]
    NotYet,
    NotYetWithAConversationWaiting,
    In(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ConversationWaits {
    ForFirstSave,
    ForMusicSave,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ChatHolds {
    Nothing,
    Something,
}

impl ChatHolds {
    pub(crate) fn of(entries: &[ChatEntry], lyrics: &[LyricsCard]) -> Self {
        if entries.is_empty() && lyrics.is_empty() { ChatHolds::Nothing } else { ChatHolds::Something }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Music {
    Saved,
    Unsaved,
}

impl Music {
    pub(crate) fn of(session: &Session) -> Self {
        if session.has_unsaved_changes() { Music::Unsaved } else { Music::Saved }
    }
}

impl WhereSaved {
    pub(crate) fn folder(&self) -> Option<&Path> {
        match self {
            WhereSaved::NotYet | WhereSaved::NotYetWithAConversationWaiting => None,
            WhereSaved::In(folder) => Some(folder),
        }
    }

    pub(crate) fn conversation_goes(&self, music: Music) -> Result<&Path, ConversationWaits> {
        match (self.folder(), music) {
            (None, _) => Err(ConversationWaits::ForFirstSave),
            (Some(_), Music::Unsaved) => Err(ConversationWaits::ForMusicSave),
            (Some(folder), Music::Saved) => Ok(folder),
        }
    }

    pub(crate) fn conversation_waiting(&self) -> bool {
        matches!(self, WhereSaved::NotYetWithAConversationWaiting)
    }

    pub(crate) fn with_conversation_sent(self, holds: ChatHolds) -> Self {
        match self {
            WhereSaved::In(folder) => WhereSaved::In(folder),
            _ if holds == ChatHolds::Nothing => WhereSaved::NotYet,
            _ => WhereSaved::NotYetWithAConversationWaiting,
        }
    }

    pub(crate) fn with_conversation_read(self) -> Self {
        match self {
            WhereSaved::NotYetWithAConversationWaiting => WhereSaved::NotYet,
            other => other,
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
    use saw_core::storage::{Lyrics, Speaker};
    use saw_core::{Command, Project};

    const CLEARED: ChatHolds = ChatHolds::Nothing;

    fn a_question() -> ChatHolds {
        ChatHolds::of(&[ChatEntry::said(Speaker::User, "what is here?")], &[])
    }

    fn lyrics_kept_after_clear_chat() -> ChatHolds {
        let words = Lyrics { title: "Night Line".to_string(), sections: Vec::new() };
        ChatHolds::of(&[], &[LyricsCard { id: 1, made: 0, claudes: Some(words.clone()), yours: words, versions: Vec::new() }])
    }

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
        let waiting = WhereSaved::NotYet.with_conversation_sent(a_question());
        assert!(waiting.conversation_waiting());
        assert!(waiting.with_conversation_sent(a_question()).conversation_waiting());
        assert!(!WhereSaved::NotYet.conversation_waiting());
    }

    #[test]
    fn an_empty_conversation_sent_after_clear_chat_no_longer_waits() {
        assert_eq!(WhereSaved::NotYetWithAConversationWaiting.with_conversation_sent(CLEARED), WhereSaved::NotYet);
        assert_eq!(ChatHolds::of(&[], &[]), CLEARED);
    }

    #[test]
    fn lyrics_kept_after_clear_chat_still_wait_for_the_first_save() {
        assert!(WhereSaved::NotYet.with_conversation_sent(lyrics_kept_after_clear_chat()).conversation_waiting());
    }

    #[test]
    fn a_conversation_sent_to_a_saved_project_is_written_there_and_does_not_wait() {
        assert_eq!(WhereSaved::In(song()).with_conversation_sent(a_question()), WhereSaved::In(song()));
        assert!(!WhereSaved::In(song()).conversation_waiting());
    }

    #[test]
    fn the_conversation_is_written_only_in_a_saved_project_whose_music_matches_the_file() {
        for never_saved in [WhereSaved::NotYet, WhereSaved::NotYetWithAConversationWaiting] {
            for music in [Music::Saved, Music::Unsaved] {
                assert_eq!(never_saved.conversation_goes(music), Err(ConversationWaits::ForFirstSave));
            }
        }
        assert_eq!(WhereSaved::In(song()).conversation_goes(Music::Unsaved), Err(ConversationWaits::ForMusicSave));
        assert_eq!(WhereSaved::In(song()).conversation_goes(Music::Saved), Ok(song().as_path()));
    }

    #[test]
    fn the_music_is_unsaved_exactly_while_the_session_has_unsaved_changes() {
        let mut session = Session::new(Project::demo());
        assert_eq!(Music::of(&session), Music::Saved);
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        assert_eq!(Music::of(&session), Music::Unsaved);
    }

    #[test]
    fn a_page_that_reads_the_conversation_holds_none_of_its_own_so_none_waits() {
        assert_eq!(WhereSaved::NotYetWithAConversationWaiting.with_conversation_read(), WhereSaved::NotYet);
        assert_eq!(WhereSaved::NotYet.with_conversation_read(), WhereSaved::NotYet);
        assert_eq!(WhereSaved::In(song()).with_conversation_read(), WhereSaved::In(song()));
    }

    #[test]
    fn new_open_and_a_save_leave_no_conversation_waiting() {
        let new = WhereSaved::from(None);
        let opened = WhereSaved::from(Some(song()));
        let saved = WhereSaved::In(song());
        assert!([new, opened, saved].iter().all(|state| !state.conversation_waiting()));
    }
}
