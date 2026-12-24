use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use saw_core::{Project, TimeSignature};

use super::quit_while_a_project_opens::{TEMPO_IN_THE_SAFETY_COPY, TEMPO_LET_GO, an_edited_song, another_song_with_a_safety_copy};
use super::safety_copies::{Working, a_saved_song};
use super::{known_folder, opened_choosing};
use crate::let_go::{LetGo, NotLeft};
use crate::made_new;

const TEMPO_AS_SAVED: f64 = 120.0;

const A_LATE_CHANGE: f64 = 1.0;

fn a_late_change_to(song: &Working) {
    song.edit(song.tempo() + A_LATE_CHANGE);
}

#[derive(Clone, Copy, PartialEq)]
enum SongLeftChanges {
    Never,
    WhileTheFolderPanelIsUp,
    AsItIsSettled,
    JustBeforeTheSwap,
}

#[derive(Debug, PartialEq)]
struct Stands {
    tempo: f64,
    folder: Option<PathBuf>,
    sessions_swapped_in: u64,
}

fn stands(song: &Working) -> Stands {
    Stands {
        tempo: song.tempo(),
        folder: known_folder(&song.state).unwrap(),
        sessions_swapped_in: song.state.opened.load(Ordering::SeqCst),
    }
}

fn the_song_left_with(song: &Working, tempo: f64) -> Stands {
    Stands { tempo, folder: Some(song.folder.clone()), sessions_swapped_in: 0 }
}

fn the_other_song(another: &Path, sessions_swapped_in: u64) -> Stands {
    Stands { tempo: TEMPO_AS_SAVED, folder: Some(another.to_path_buf()), sessions_swapped_in }
}

fn opened_through(song: &Working, let_go: &LetGo, unsaved_let_go: bool, choose: impl FnOnce() -> Option<PathBuf>, changes: SongLeftChanges) -> Option<Result<(), NotLeft>> {
    let change_if = |when| {
        if changes == when {
            a_late_change_to(song);
        }
    };
    let folder_panel = || {
        change_if(SongLeftChanges::WhileTheFolderPanelIsUp);
        choose()
    };
    let settle = || {
        change_if(SongLeftChanges::AsItIsSettled);
        Ok(())
    };
    let its_safety_copy_is_turned_down = |_: &_| {
        change_if(SongLeftChanges::JustBeforeTheSwap);
        false
    };
    let chosen_then_opened = let_go.through_an_open(&song.state, unsaved_let_go, folder_panel, settle, |folder, let_go_by_the_page| {
        opened_choosing(&song.state, folder, |e| e.to_string(), its_safety_copy_is_turned_down, |standing| let_go_by_the_page.or_ask_first(standing), |_| {}).map(|_| ())
    });
    chosen_then_opened.map(|(_, opened)| opened)
}

fn open_another(song: &Working, let_go: &LetGo, unsaved_let_go: bool, another: &Path, changes: SongLeftChanges) -> Result<(), NotLeft> {
    opened_through(song, let_go, unsaved_let_go, || Some(another.to_path_buf()), changes).expect("a folder was chosen")
}

#[test]
fn a_saved_song_changed_while_the_folder_panel_is_up_is_asked_about_and_stands_as_it_was() {
    let song = a_saved_song("panel-change");
    let another = another_song_with_a_safety_copy("panel-change-another");
    let let_go = LetGo::default();

    let opened = open_another(&song, &let_go, false, &another, SongLeftChanges::WhileTheFolderPanelIsUp);

    assert_eq!(opened, Err(NotLeft::AskFirst));
    assert_eq!(stands(&song), the_song_left_with(&song, TEMPO_AS_SAVED + A_LATE_CHANGE));
    assert!(song.unsaved());
}

#[test]
fn a_change_made_after_dont_save_is_asked_about_though_the_work_before_it_was_let_go() {
    let song = an_edited_song("after-dont-save");
    let another = another_song_with_a_safety_copy("after-dont-save-another");

    let opened = open_another(&song, &LetGo::default(), true, &another, SongLeftChanges::WhileTheFolderPanelIsUp);

    assert_eq!(opened, Err(NotLeft::AskFirst));
    assert_eq!(stands(&song), the_song_left_with(&song, TEMPO_LET_GO + A_LATE_CHANGE));
}

#[test]
fn a_change_that_settling_brings_in_is_asked_about() {
    let song = a_saved_song("settled-in");
    let another = another_song_with_a_safety_copy("settled-in-another");

    let opened = open_another(&song, &LetGo::default(), false, &another, SongLeftChanges::AsItIsSettled);

    assert_eq!(opened, Err(NotLeft::AskFirst));
    assert_eq!(stands(&song), the_song_left_with(&song, TEMPO_AS_SAVED + A_LATE_CHANGE));
}

#[test]
fn a_change_made_once_the_other_song_is_read_is_asked_about_at_the_swap() {
    let song = an_edited_song("at-the-swap");
    let another = another_song_with_a_safety_copy("at-the-swap-another");

    let opened = open_another(&song, &LetGo::default(), true, &another, SongLeftChanges::JustBeforeTheSwap);

    assert_eq!(opened, Err(NotLeft::AskFirst));
    assert_eq!(stands(&song), the_song_left_with(&song, TEMPO_LET_GO + A_LATE_CHANGE));
    assert!(song.unsaved());
}

#[test]
fn a_swap_that_asks_first_has_not_given_up_the_reopen_at_launch_and_the_safety_copy_is_written_again() {
    let song = an_edited_song("refused-swap");
    let another = another_song_with_a_safety_copy("refused-swap-another");
    song.pause();

    let opened = open_another(&song, &LetGo::default(), true, &another, SongLeftChanges::JustBeforeTheSwap);
    song.pause();

    assert_eq!(opened, Err(NotLeft::AskFirst));
    assert!(!song.state.reopen_forgone.load(Ordering::SeqCst));
    let copy = song.copy_at(&song.folder).expect("the safety copy of the song still open");
    assert_eq!(copy.opened.project.tempo_bpm(), TEMPO_LET_GO + A_LATE_CHANGE);
}

#[test]
fn unsaved_work_the_page_never_asked_about_is_asked_about() {
    let song = an_edited_song("never-asked-first");
    let another = another_song_with_a_safety_copy("never-asked-first-another");

    let opened = open_another(&song, &LetGo::default(), false, &another, SongLeftChanges::Never);

    assert_eq!(opened, Err(NotLeft::AskFirst));
    assert_eq!(stands(&song), the_song_left_with(&song, TEMPO_LET_GO));
}

#[test]
fn a_song_let_go_with_dont_save_and_untouched_since_is_left_without_asking_again() {
    let song = an_edited_song("let-go-untouched");
    let another = another_song_with_a_safety_copy("let-go-untouched-another");

    let opened = open_another(&song, &LetGo::default(), true, &another, SongLeftChanges::Never);

    assert_eq!(opened, Ok(()));
    assert_eq!(stands(&song), the_other_song(&another, 1));
}

#[test]
fn a_song_with_nothing_unsaved_is_left_without_asking() {
    let song = a_saved_song("nothing-unsaved");
    let another = another_song_with_a_safety_copy("nothing-unsaved-another");

    let opened = open_another(&song, &LetGo::default(), false, &another, SongLeftChanges::Never);

    assert_eq!(opened, Ok(()));
    assert_eq!(stands(&song), the_other_song(&another, 1));
}

#[test]
fn the_folder_asked_about_is_opened_with_no_folder_panel_once_the_work_is_let_go() {
    let song = a_saved_song("folder-kept");
    let another = another_song_with_a_safety_copy("folder-kept-another");
    let let_go = LetGo::default();
    let asked_first = open_another(&song, &let_go, false, &another, SongLeftChanges::WhileTheFolderPanelIsUp);

    let opened = opened_through(&song, &let_go, true, || let_go.take_the_folder_asked_about(), SongLeftChanges::Never);

    assert_eq!(asked_first, Err(NotLeft::AskFirst));
    assert_eq!(opened, Some(Ok(())));
    assert_eq!(stands(&song), the_other_song(&another, 1));
    assert_eq!(let_go.take_the_folder_asked_about(), None);
}

#[test]
fn a_folder_is_asked_about_only_when_its_open_asked_first() {
    let song = an_edited_song("folder-not-kept");
    let another = another_song_with_a_safety_copy("folder-not-kept-another");
    let let_go = LetGo::default();

    let opened = open_another(&song, &let_go, true, &another, SongLeftChanges::Never);

    assert_eq!(opened, Ok(()));
    assert_eq!(let_go.take_the_folder_asked_about(), None);
}

#[test]
fn an_open_asked_about_again_is_asked_about_again_and_keeps_its_folder() {
    let song = a_saved_song("asked-twice");
    let another = another_song_with_a_safety_copy("asked-twice-another");
    let let_go = LetGo::default();
    open_another(&song, &let_go, false, &another, SongLeftChanges::WhileTheFolderPanelIsUp).unwrap_err();

    let opened = opened_through(&song, &let_go, true, || let_go.take_the_folder_asked_about(), SongLeftChanges::JustBeforeTheSwap);

    assert_eq!(opened, Some(Err(NotLeft::AskFirst)));
    assert_eq!(let_go.take_the_folder_asked_about(), Some(another));
}

fn in_three_four() -> Project {
    Project::empty(TimeSignature::new(3, 4))
}

fn made_new_through(song: &Working, let_go: &LetGo, changes: SongLeftChanges) -> Result<(), NotLeft> {
    let settle = || {
        if changes == SongLeftChanges::AsItIsSettled {
            a_late_change_to(song);
        }
        Ok(())
    };
    let_go.through_a_new(&song.state, settle, |let_go_by_the_page| {
        if changes == SongLeftChanges::JustBeforeTheSwap {
            a_late_change_to(song);
        }
        made_new(&song.state, in_three_four(), |standing| let_go_by_the_page.or_ask_first(standing)).map(|_| ())
    })
}

fn a_new_song() -> Stands {
    Stands { tempo: TEMPO_AS_SAVED, folder: None, sessions_swapped_in: 1 }
}

#[test]
fn a_change_made_while_the_new_dialog_is_up_is_asked_about_and_the_song_stands() {
    let song = an_edited_song("new-dialog-change");
    let let_go = LetGo::default();
    let_go.note_before_the_new_dialog(&song.state, true);
    song.edit(TEMPO_IN_THE_SAFETY_COPY);

    let made = made_new_through(&song, &let_go, SongLeftChanges::Never);

    assert_eq!(made, Err(NotLeft::AskFirst));
    assert_eq!(stands(&song), the_song_left_with(&song, TEMPO_IN_THE_SAFETY_COPY));
    assert!(song.unsaved());
}

#[test]
fn a_saved_song_changed_while_the_new_dialog_is_up_is_asked_about() {
    let song = a_saved_song("new-saved-change");
    let let_go = LetGo::default();
    let_go.note_before_the_new_dialog(&song.state, false);

    let made = made_new_through(&song, &let_go, SongLeftChanges::AsItIsSettled);

    assert_eq!(made, Err(NotLeft::AskFirst));
    assert_eq!(stands(&song), the_song_left_with(&song, TEMPO_AS_SAVED + A_LATE_CHANGE));
}

#[test]
fn a_change_made_just_before_the_new_song_is_swapped_in_is_asked_about_at_the_swap() {
    let song = an_edited_song("new-at-the-swap");
    let let_go = LetGo::default();
    let_go.note_before_the_new_dialog(&song.state, true);

    let made = made_new_through(&song, &let_go, SongLeftChanges::JustBeforeTheSwap);

    assert_eq!(made, Err(NotLeft::AskFirst));
    assert_eq!(stands(&song), the_song_left_with(&song, TEMPO_LET_GO + A_LATE_CHANGE));
}

#[test]
fn a_song_let_go_before_the_new_dialog_and_untouched_since_is_replaced_without_asking_again() {
    let song = an_edited_song("new-let-go");
    let let_go = LetGo::default();
    let_go.note_before_the_new_dialog(&song.state, true);

    let made = made_new_through(&song, &let_go, SongLeftChanges::Never);

    assert_eq!(made, Ok(()));
    assert_eq!(stands(&song), a_new_song());
}

#[test]
fn a_saved_song_is_replaced_by_a_new_one_without_asking() {
    let song = a_saved_song("new-nothing-unsaved");
    let let_go = LetGo::default();
    let_go.note_before_the_new_dialog(&song.state, false);

    assert_eq!(made_new_through(&song, &let_go, SongLeftChanges::Never), Ok(()));
    assert_eq!(stands(&song), a_new_song());
}

#[test]
fn work_let_go_before_an_earlier_new_dialog_is_asked_about_when_the_page_next_lets_nothing_go() {
    let song = an_edited_song("new-stale");
    let let_go = LetGo::default();
    let_go.note_before_the_new_dialog(&song.state, true);
    let_go.note_before_the_new_dialog(&song.state, false);

    assert_eq!(made_new_through(&song, &let_go, SongLeftChanges::Never), Err(NotLeft::AskFirst));
}

#[test]
fn a_new_song_asked_about_is_made_once_the_work_is_let_go() {
    let song = a_saved_song("new-asked-then-let-go");
    let let_go = LetGo::default();
    let_go.note_before_the_new_dialog(&song.state, false);
    let asked_first = made_new_through(&song, &let_go, SongLeftChanges::AsItIsSettled);
    let_go.note_before_the_new_dialog(&song.state, true);

    let made = made_new_through(&song, &let_go, SongLeftChanges::Never);

    assert_eq!(asked_first, Err(NotLeft::AskFirst));
    assert_eq!(made, Ok(()));
    assert_eq!(stands(&song), a_new_song());
}
