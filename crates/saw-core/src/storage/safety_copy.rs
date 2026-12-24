use std::collections::HashSet;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::{
    CHAT_FILE_LIMIT, ChatEntry, ChatSummary, FileKind, FileLimit, LyricsCard, MIB, OpenedFile, PROJECT_FILE_LIMIT, SavedChat, StorageError, as_text,
    chat_from_saved_bytes, chat_text_to_save, damaged, file_text, opened_from_saved_bytes, parse_file, project_text_to_save,
};
use crate::{Project, SetAside, TrackId};

pub const SAFETY_COPY_FOLDER: &str = "Autosave";

pub const SAFETY_COPY_FILE: &str = "safety-copy.json";

const SAFETY_COPY_KIND: FileKind = FileKind {
    called: "safety copy",
    format: "saw-safety-copy",
    newest_version: 1,
    older_versions_pad_maps: &[],
    largest_bytes: 2 * (PROJECT_FILE_LIMIT.largest_bytes + CHAT_FILE_LIMIT.largest_bytes) + MIB,
    refusal_when_not_this_format: || damaged("the safety copy is not one SAW wrote"),
};

pub const SAFETY_COPY_FILE_LIMIT: FileLimit = SAFETY_COPY_KIND.limit();

#[derive(Serialize, Deserialize)]
struct SafetyCopyFile {
    format: String,
    version: u64,
    project: String,
    chat: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyCopy {
    pub opened: OpenedFile,
    pub chat: SavedChat,
}

pub struct ConversationKept<'a> {
    pub entries: &'a [ChatEntry],
    pub lyrics: &'a [LyricsCard],
    pub summary: Option<&'a ChatSummary>,
    pub set_aside: &'a [SetAside],
}

pub fn safety_copy_text(project: &Project, conversation: ConversationKept) -> Result<String, StorageError> {
    let ConversationKept { entries, lyrics, summary, set_aside } = conversation;
    let file = SafetyCopyFile {
        format: SAFETY_COPY_KIND.format.to_string(),
        version: SAFETY_COPY_KIND.newest_version,
        project: project_text_to_save(project)?,
        chat: chat_text_to_save(entries, lyrics, summary, set_aside)?,
    };
    Ok(file_text(&file, &SAFETY_COPY_KIND))
}

pub fn safety_copy_from_saved_bytes(bytes: Vec<u8>, last_written: SystemTime) -> Result<SafetyCopy, StorageError> {
    let file: SafetyCopyFile = parse_file(&as_text(bytes, &SAFETY_COPY_KIND)?, &SAFETY_COPY_KIND)?;
    let opened = opened_from_saved_bytes(file.project.into_bytes())?;
    let kit_tracks: HashSet<TrackId> = opened.project.kit_tracks();
    let chat = chat_from_saved_bytes(file.chat.into_bytes(), last_written, &kit_tracks)?;
    Ok(SafetyCopy { opened, chat })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Speaker;
    use crate::{Command, Session};

    const NO_CONVERSATION: ConversationKept<'static> = ConversationKept { entries: &[], lyrics: &[], summary: None, set_aside: &[] };

    fn edited_demo() -> Project {
        let mut session = Session::new(Project::demo());
        session.edit(vec![Command::SetTempo { bpm: 93.0 }]).unwrap();
        session.project().clone()
    }

    #[test]
    fn the_music_and_the_conversation_come_back_together_as_they_were_kept() {
        let project = edited_demo();
        let entries = [ChatEntry::said(Speaker::User, "make it slower")];
        let kept = ConversationKept { entries: &entries, ..NO_CONVERSATION };

        let text = safety_copy_text(&project, kept).unwrap();
        let back = safety_copy_from_saved_bytes(text.into_bytes(), SystemTime::now()).unwrap();

        assert_eq!(back.opened.project, project);
        assert_eq!(back.chat.entries, entries);
    }

    #[test]
    fn a_safety_copy_with_nothing_said_brings_back_an_empty_conversation() {
        let text = safety_copy_text(&Project::demo(), NO_CONVERSATION).unwrap();
        let back = safety_copy_from_saved_bytes(text.into_bytes(), SystemTime::now()).unwrap();
        assert_eq!(back.chat, SavedChat::default());
    }

    #[test]
    fn a_project_file_is_not_taken_for_a_safety_copy() {
        let project_text = project_text_to_save(&Project::demo()).unwrap();
        assert!(matches!(safety_copy_from_saved_bytes(project_text.into_bytes(), SystemTime::now()), Err(StorageError::Damaged(_))));
    }

    #[test]
    fn a_safety_copy_cut_short_is_refused_as_damaged() {
        let text = safety_copy_text(&Project::demo(), NO_CONVERSATION).unwrap();
        let cut = text.as_bytes()[..text.len() / 2].to_vec();
        assert!(matches!(safety_copy_from_saved_bytes(cut, SystemTime::now()), Err(StorageError::Damaged(_))));
    }

    #[test]
    fn a_safety_copy_holds_a_largest_project_and_a_largest_conversation() {
        const { assert!(SAFETY_COPY_FILE_LIMIT.largest_bytes > PROJECT_FILE_LIMIT.largest_bytes + CHAT_FILE_LIMIT.largest_bytes) };
    }
}
