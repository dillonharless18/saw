use std::path::{Path, PathBuf};

use super::opened_choosing;
use super::safety_copies::{Working, a_saved_song};
use crate::let_go::{LetGo, let_go_by_the_page};
use crate::quit::unsaved_work_never_let_go;

const TEMPO_LET_GO: f64 = 97.0;
const TEMPO_IN_THE_SAFETY_COPY: f64 = 140.0;
const TEMPO_AFTER_DONT_SAVE: f64 = 133.0;

fn an_edited_song(test: &str) -> Working {
    let song = a_saved_song(test);
    song.edit(TEMPO_LET_GO);
    song
}

fn another_song_with_a_safety_copy(test: &str) -> PathBuf {
    let other = a_saved_song(test);
    other.edit(TEMPO_IN_THE_SAFETY_COPY);
    other.pause();
    other.folder.clone()
}

#[derive(Debug, PartialEq)]
struct QuitAsks {
    while_the_song_left_is_held: bool,
    once_the_song_opened_is_held: bool,
    after_the_open: bool,
}

struct Open<'a> {
    user_chose_dont_save: bool,
    another: &'a Path,
    use_its_safety_copy: bool,
}

fn quit_asks_through(song: &Working, open: Open, before_the_swap: impl FnOnce(&Working)) -> QuitAsks {
    let let_go = LetGo::default();
    let asks = || unsaved_work_never_let_go(&song.state, &let_go);
    let noted = let_go_by_the_page(&song.state, open.user_chose_dont_save);
    let mut while_the_song_left_is_held = None;
    let offered_its_safety_copy = |_: &_| {
        before_the_swap(song);
        while_the_song_left_is_held = Some(asks());
        open.use_its_safety_copy
    };
    let once_the_song_opened_is_held = let_go.while_opening(noted, || {
        opened_choosing(&song.state, open.another, |e| e.to_string(), offered_its_safety_copy, |_| {}).unwrap();
        asks()
    });
    QuitAsks {
        while_the_song_left_is_held: while_the_song_left_is_held.expect("the safety copy is offered while the song left is still held"),
        once_the_song_opened_is_held,
        after_the_open: asks(),
    }
}

#[test]
fn a_quit_while_a_song_let_go_with_dont_save_is_still_held_asks_nothing_and_nor_does_the_song_opened_as_saved() {
    let song = an_edited_song("let-go");
    let another = another_song_with_a_safety_copy("let-go-another");

    let asks = quit_asks_through(&song, Open { user_chose_dont_save: true, another: &another, use_its_safety_copy: false }, |_| {});

    assert_eq!(asks, QuitAsks { while_the_song_left_is_held: false, once_the_song_opened_is_held: false, after_the_open: false });
}

#[test]
fn a_song_brought_back_from_its_safety_copy_is_asked_about_while_it_opens_and_after() {
    let song = an_edited_song("brought-back");
    let another = another_song_with_a_safety_copy("brought-back-another");

    let asks = quit_asks_through(&song, Open { user_chose_dont_save: true, another: &another, use_its_safety_copy: true }, |_| {});

    assert_eq!(asks, QuitAsks { while_the_song_left_is_held: false, once_the_song_opened_is_held: true, after_the_open: true });
}

#[test]
fn a_song_brought_back_is_asked_about_though_the_song_let_go_was_brought_back_and_untouched_too() {
    let song = a_saved_song("both-brought-back");
    let first = another_song_with_a_safety_copy("both-brought-back-first");
    let second = another_song_with_a_safety_copy("both-brought-back-second");
    quit_asks_through(&song, Open { user_chose_dont_save: false, another: &first, use_its_safety_copy: true }, |_| {});

    let asks = quit_asks_through(&song, Open { user_chose_dont_save: true, another: &second, use_its_safety_copy: true }, |_| {});

    assert_eq!(asks, QuitAsks { while_the_song_left_is_held: false, once_the_song_opened_is_held: true, after_the_open: true });
}

#[test]
fn a_change_made_after_dont_save_is_asked_about_while_the_song_left_is_still_held() {
    let song = an_edited_song("changed-after");
    let another = another_song_with_a_safety_copy("changed-after-another");

    let asks = quit_asks_through(&song, Open { user_chose_dont_save: true, another: &another, use_its_safety_copy: false }, |song| song.edit(TEMPO_AFTER_DONT_SAVE));

    assert_eq!(asks, QuitAsks { while_the_song_left_is_held: true, once_the_song_opened_is_held: false, after_the_open: false });
}

#[test]
fn unsaved_work_the_page_never_asked_about_is_asked_about_while_the_song_left_is_still_held() {
    let song = an_edited_song("never-asked");
    let another = another_song_with_a_safety_copy("never-asked-another");

    let asks = quit_asks_through(&song, Open { user_chose_dont_save: false, another: &another, use_its_safety_copy: false }, |_| {});

    assert_eq!(asks, QuitAsks { while_the_song_left_is_held: true, once_the_song_opened_is_held: false, after_the_open: false });
}

#[test]
fn a_song_let_go_is_asked_about_again_once_its_open_has_failed() {
    let song = an_edited_song("open-failed");
    let not_a_song = song.folder.with_file_name("Not a song");
    let let_go = LetGo::default();
    let noted = let_go_by_the_page(&song.state, true);

    let opened = let_go.while_opening(noted, || opened_choosing(&song.state, &not_a_song, |e| e.to_string(), |_| false, |_| {}).map(|_| ()));

    assert!(opened.is_err());
    assert!(unsaved_work_never_let_go(&song.state, &let_go));
}
