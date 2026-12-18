use std::time::{Duration, Instant, SystemTime};

use saw_core::{Command, Project, Session};

use super::*;

const A_MOMENT: Duration = Duration::from_millis(500);

fn mark_of(session: &Session, conversation: u64) -> Mark {
    Mark { opened: 0, change: session.change_point(), conversation }
}

fn edited() -> Session {
    let mut session = Session::new(Project::demo());
    session.edit(vec![Command::SetTempo { bpm: 97.0 }]).unwrap();
    session
}

fn after(watch: Watch, steps: &[(Mark, bool, Instant)]) -> (Watch, Vec<Due>) {
    steps.iter().fold((watch, Vec::new()), |(watch, mut dues), &(mark, unsaved, now)| {
        let (next, due) = watched(watch, mark, unsaved, now);
        dues.push(due);
        (next, dues)
    })
}

#[test]
fn an_edit_left_alone_for_the_pause_is_copied_once() {
    let start = Instant::now();
    let mark = mark_of(&edited(), 0);

    let (_, dues) = after(
        Watch::default(),
        &[
            (mark, true, start),
            (mark, true, start + PAUSE_BEFORE_COPYING - A_MOMENT),
            (mark, true, start + PAUSE_BEFORE_COPYING),
            (mark, true, start + PAUSE_BEFORE_COPYING * 2),
        ],
    );

    assert_eq!(dues, [Due::Nothing, Due::Nothing, Due::Copy, Due::Nothing]);
}

#[test]
fn each_change_starts_the_pause_again() {
    let start = Instant::now();
    let first = mark_of(&edited(), 0);
    let said_more = mark_of(&edited(), 1);

    let (_, dues) = after(
        Watch::default(),
        &[
            (first, true, start),
            (said_more, true, start + PAUSE_BEFORE_COPYING - A_MOMENT),
            (said_more, true, start + PAUSE_BEFORE_COPYING),
            (said_more, true, start + PAUSE_BEFORE_COPYING * 2 - A_MOMENT),
        ],
    );

    assert_eq!(dues, [Due::Nothing, Due::Nothing, Due::Nothing, Due::Copy]);
}

#[test]
fn work_with_nothing_unsaved_is_never_copied_and_a_copy_made_before_is_let_go() {
    let start = Instant::now();
    let mark = mark_of(&Session::new(Project::demo()), 0);

    let (watch, dues) = after(Watch::default(), &[(mark, false, start), (mark, false, start + PAUSE_BEFORE_COPYING * 2)]);

    assert_eq!(dues, [Due::Nothing, Due::Forget]);
    assert_eq!(watch.copied, None);
}

#[test]
fn work_unsaved_again_after_its_copy_was_let_go_is_copied_again() {
    let start = Instant::now();
    let mark = mark_of(&edited(), 0);

    let (_, dues) = after(
        Watch::default(),
        &[
            (mark, true, start),
            (mark, true, start + PAUSE_BEFORE_COPYING),
            (mark, false, start + PAUSE_BEFORE_COPYING * 2),
            (mark, true, start + PAUSE_BEFORE_COPYING * 3),
        ],
    );

    assert_eq!(dues, [Due::Nothing, Due::Copy, Due::Forget, Due::Copy]);
}

#[test]
fn a_copy_newer_than_the_saved_song_is_offered_and_an_older_one_is_removed() {
    let saved = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    assert_eq!(offer(Some(saved + Duration::from_secs(5)), Some(saved)), Offer::Ask);
    assert_eq!(offer(Some(saved - Duration::from_secs(5)), Some(saved)), Offer::RemoveAsOlder);
    assert_eq!(offer(Some(saved), Some(saved)), Offer::RemoveAsOlder);
    assert_eq!(offer(None, Some(saved)), Offer::Nothing);
}

#[test]
fn a_never_saved_songs_copy_is_always_offered() {
    assert_eq!(offer(Some(SystemTime::now()), None), Offer::Ask);
    assert_eq!(offer(None, None), Offer::Nothing);
}

#[test]
fn the_question_names_the_song_and_says_what_each_answer_does() {
    let words = KeptFor::Song("dembow".to_string()).words();
    assert!(words.contains("\u{201c}dembow\u{201d}"), "{words}");
    assert!(words.contains("Use It opens the safety copy, marked unsaved"), "{words}");
    assert!(words.contains("Don\u{2019}t Use opens the song as you last saved it, and removes the safety copy"), "{words}");
    assert!(KeptFor::NeverSaved.words().contains("a song you had not saved yet"));
}
