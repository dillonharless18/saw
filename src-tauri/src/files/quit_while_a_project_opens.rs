use std::path::{Path, PathBuf};

use super::opened_choosing;
use super::safety_copies::{Working, a_saved_song};
use crate::let_go::{LetGo, NotLeft};
use crate::quit::unsaved_work_never_let_go;

pub(super) const TEMPO_LET_GO: f64 = 97.0;
pub(super) const TEMPO_IN_THE_SAFETY_COPY: f64 = 140.0;
pub(super) const TEMPO_AFTER_DONT_SAVE: f64 = 133.0;

pub(super) fn an_edited_song(test: &str) -> Working {
    let song = a_saved_song(test);
    song.edit(TEMPO_LET_GO);
    song
}

pub(super) fn another_song_with_a_safety_copy(test: &str) -> PathBuf {
    let other = a_saved_song(test);
    other.edit(TEMPO_IN_THE_SAFETY_COPY);
    other.pause();
    other.folder.clone()
}

fn settled_already() -> Result<(), String> {
    Ok(())
}

#[derive(Debug, PartialEq)]
struct QuitAsks {
    while_the_folder_panel_is_up: bool,
    as_the_song_left_is_settled: bool,
    while_the_other_songs_safety_copy_is_offered: Option<bool>,
    once_the_song_opened_is_held: Option<bool>,
    after_the_open: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum SongLeftChanges {
    Never,
    WhileTheFolderPanelIsUp,
    OnceTheFolderIsChosen,
}

struct Open<'a> {
    unsaved_let_go: bool,
    another: &'a Path,
    use_its_safety_copy: bool,
    song_left_changes: SongLeftChanges,
}

fn quit_asks_through(song: &Working, open: Open) -> QuitAsks {
    let let_go = LetGo::default();
    let asks = || unsaved_work_never_let_go(&song.state, &let_go);
    let change_if = |when| {
        if open.song_left_changes == when {
            song.edit(TEMPO_AFTER_DONT_SAVE);
        }
    };
    let mut while_the_folder_panel_is_up = None;
    let mut as_the_song_left_is_settled = None;
    let mut while_the_other_songs_safety_copy_is_offered = None;
    let folder_panel = || {
        change_if(SongLeftChanges::WhileTheFolderPanelIsUp);
        while_the_folder_panel_is_up = Some(asks());
        Some(open.another.to_path_buf())
    };
    let settle = || {
        as_the_song_left_is_settled = Some(asks());
        Ok(())
    };
    let offered_its_safety_copy = |_: &_| {
        change_if(SongLeftChanges::OnceTheFolderIsChosen);
        while_the_other_songs_safety_copy_is_offered = Some(asks());
        open.use_its_safety_copy
    };
    let chosen_then_opened = let_go.through_an_open(&song.state, open.unsaved_let_go, folder_panel, settle, |folder, let_go_by_the_page| {
        opened_choosing(&song.state, folder, |e| e.to_string(), offered_its_safety_copy, |standing| let_go_by_the_page.or_ask_first(standing), |_| {})?;
        Ok(asks())
    });
    let (_, once_the_song_opened_is_held) = chosen_then_opened.expect("a folder was chosen");
    QuitAsks {
        while_the_folder_panel_is_up: while_the_folder_panel_is_up.expect("the folder panel came up"),
        as_the_song_left_is_settled: as_the_song_left_is_settled.expect("the song left is settled once a folder is chosen"),
        while_the_other_songs_safety_copy_is_offered,
        once_the_song_opened_is_held: once_the_song_opened_is_held.ok(),
        after_the_open: asks(),
    }
}

#[test]
fn a_quit_while_a_song_let_go_with_dont_save_is_still_held_asks_nothing_and_nor_does_the_song_opened_as_saved() {
    let song = an_edited_song("let-go");
    let another = another_song_with_a_safety_copy("let-go-another");

    let asks = quit_asks_through(&song, Open { unsaved_let_go: true, another: &another, use_its_safety_copy: false, song_left_changes: SongLeftChanges::Never });

    assert_eq!(
        asks,
        QuitAsks {
            while_the_folder_panel_is_up: true,
            as_the_song_left_is_settled: false,
            while_the_other_songs_safety_copy_is_offered: Some(false),
            once_the_song_opened_is_held: Some(false),
            after_the_open: false,
        }
    );
}

#[test]
fn a_song_brought_back_from_its_safety_copy_is_asked_about_while_it_opens_and_after() {
    let song = an_edited_song("brought-back");
    let another = another_song_with_a_safety_copy("brought-back-another");

    let asks = quit_asks_through(&song, Open { unsaved_let_go: true, another: &another, use_its_safety_copy: true, song_left_changes: SongLeftChanges::Never });

    assert_eq!(
        asks,
        QuitAsks {
            while_the_folder_panel_is_up: true,
            as_the_song_left_is_settled: false,
            while_the_other_songs_safety_copy_is_offered: Some(false),
            once_the_song_opened_is_held: Some(true),
            after_the_open: true,
        }
    );
}

#[test]
fn a_song_brought_back_is_asked_about_though_the_song_let_go_was_brought_back_and_untouched_too() {
    let song = a_saved_song("both-brought-back");
    let first = another_song_with_a_safety_copy("both-brought-back-first");
    let second = another_song_with_a_safety_copy("both-brought-back-second");
    quit_asks_through(&song, Open { unsaved_let_go: false, another: &first, use_its_safety_copy: true, song_left_changes: SongLeftChanges::Never });

    let asks = quit_asks_through(&song, Open { unsaved_let_go: true, another: &second, use_its_safety_copy: true, song_left_changes: SongLeftChanges::Never });

    assert_eq!(
        asks,
        QuitAsks {
            while_the_folder_panel_is_up: true,
            as_the_song_left_is_settled: false,
            while_the_other_songs_safety_copy_is_offered: Some(false),
            once_the_song_opened_is_held: Some(true),
            after_the_open: true,
        }
    );
}

#[test]
fn a_change_made_while_the_folder_panel_is_up_is_asked_about_while_the_song_left_is_held_and_after_its_open_asks_first() {
    let song = an_edited_song("changed-in-the-panel");
    let another = another_song_with_a_safety_copy("changed-in-the-panel-another");

    let asks = quit_asks_through(
        &song,
        Open { unsaved_let_go: true, another: &another, use_its_safety_copy: false, song_left_changes: SongLeftChanges::WhileTheFolderPanelIsUp },
    );

    assert_eq!(
        asks,
        QuitAsks {
            while_the_folder_panel_is_up: true,
            as_the_song_left_is_settled: true,
            while_the_other_songs_safety_copy_is_offered: None,
            once_the_song_opened_is_held: None,
            after_the_open: true,
        }
    );
}

#[test]
fn a_change_made_once_the_folder_is_chosen_is_asked_about_while_the_song_left_is_held_and_after_its_open_asks_first() {
    let song = an_edited_song("changed-after");
    let another = another_song_with_a_safety_copy("changed-after-another");

    let asks = quit_asks_through(
        &song,
        Open { unsaved_let_go: true, another: &another, use_its_safety_copy: false, song_left_changes: SongLeftChanges::OnceTheFolderIsChosen },
    );

    assert_eq!(
        asks,
        QuitAsks {
            while_the_folder_panel_is_up: true,
            as_the_song_left_is_settled: false,
            while_the_other_songs_safety_copy_is_offered: Some(true),
            once_the_song_opened_is_held: None,
            after_the_open: true,
        }
    );
}

#[test]
fn unsaved_work_the_page_never_asked_about_is_asked_about_while_the_song_left_is_held_and_after_its_open_asks_first() {
    let song = an_edited_song("never-asked");
    let another = another_song_with_a_safety_copy("never-asked-another");

    let asks = quit_asks_through(&song, Open { unsaved_let_go: false, another: &another, use_its_safety_copy: false, song_left_changes: SongLeftChanges::Never });

    assert_eq!(
        asks,
        QuitAsks {
            while_the_folder_panel_is_up: true,
            as_the_song_left_is_settled: true,
            while_the_other_songs_safety_copy_is_offered: None,
            once_the_song_opened_is_held: None,
            after_the_open: true,
        }
    );
}

#[test]
fn a_song_let_go_is_asked_about_again_once_its_open_has_failed() {
    let song = an_edited_song("open-failed");
    let not_a_song = song.folder.with_file_name("Not a song");
    let let_go = LetGo::default();

    let chosen_then_opened = let_go.through_an_open(
        &song.state,
        true,
        || Some(not_a_song.clone()),
        settled_already,
        |folder, let_go_by_the_page| opened_choosing(&song.state, folder, |e| e.to_string(), |_| false, |standing| let_go_by_the_page.or_ask_first(standing), |_| {}).map(|_| ()),
    );

    let (folder, opened) = chosen_then_opened.expect("a folder was chosen");
    assert_eq!(folder, not_a_song);
    assert!(matches!(opened, Err(NotLeft::Because(_))));
    assert!(unsaved_work_never_let_go(&song.state, &let_go));
}

#[test]
fn a_song_let_go_is_asked_about_again_once_the_folder_panel_is_cancelled() {
    let song = an_edited_song("panel-cancelled");
    let let_go = LetGo::default();
    let mut opens = 0;

    let chosen_then_opened = let_go.through_an_open(&song.state, true, || None, settled_already, |_, _| {
        opens += 1;
        Ok(())
    });

    assert_eq!(chosen_then_opened, None);
    assert_eq!(opens, 0);
    assert!(unsaved_work_never_let_go(&song.state, &let_go));
}
