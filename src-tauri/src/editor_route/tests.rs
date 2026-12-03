use std::thread;

use saw_core::tool_input::{Fields, set_view};
use saw_core::{ClipId, NoteId, NoteRef};
use serde_json::json;

use super::*;

const NO_TIME: Duration = Duration::from_millis(20);

fn grid_of_an_eighth() -> ViewAsked {
    set_view(Fields::of(&json!({ "grid": "1/8" })), "").expect("a view change")
}

fn shown(done: &[&str]) -> EditorAnswer {
    EditorAnswer::Shown { done: done.iter().map(|line| line.to_string()).collect() }
}

#[test]
fn the_pages_answer_reaches_the_one_who_asked() {
    let route = Arc::new(EditorRoute::default());
    let answering = Arc::clone(&route);

    let answered = route.asked(
        EditorAsk::Show { change: grid_of_an_eighth() },
        move |asked| {
            let id = asked.id;
            thread::spawn(move || answering.answer(id, shown(&["The Grid is 1/8"])));
            Ok(())
        },
        LONGEST_WAIT,
    );

    assert_eq!(shown_of(answered.unwrap()), Ok(vec!["The Grid is 1/8".to_string()]));
    assert!(route.waiting().is_empty());
}

#[test]
fn with_no_answer_in_time_the_app_is_told_and_nothing_is_left_waiting() {
    let route = EditorRoute::default();

    let answered = route.asked(EditorAsk::Seen, |_| Ok(()), NO_TIME);

    assert_eq!(answered.err().as_deref(), Some(NO_ANSWER));
    assert!(route.waiting().is_empty());
}

#[test]
fn an_answer_no_one_waits_for_is_let_go() {
    let route = EditorRoute::default();

    route.answer(7, shown(&[]));

    assert!(route.waiting().is_empty());
}

#[test]
fn an_ask_the_page_cannot_hear_is_answered_at_once() {
    let route = EditorRoute::default();

    let answered = route.asked(EditorAsk::Seen, |_| Err(NO_ANSWER.to_string()), LONGEST_WAIT);

    assert_eq!(answered.err().as_deref(), Some(NO_ANSWER));
    assert!(route.waiting().is_empty());
}

#[test]
fn the_page_hears_each_ask_by_its_number_and_type() {
    let asked = EditorAsked { id: 3, ask: EditorAsk::Show { change: grid_of_an_eighth() } };

    let heard = serde_json::to_value(&asked).unwrap();

    assert_eq!(heard["id"], json!(3));
    assert_eq!(heard["ask"]["type"], json!("show"));
    assert_eq!(heard["ask"]["change"], serde_json::to_value(grid_of_an_eighth()).unwrap());
    assert_eq!(serde_json::to_value(EditorAsk::Seen).unwrap(), json!({ "type": "seen" }));
}

#[test]
fn what_the_page_sees_reads_as_the_selection_the_track_and_the_ticks_in_view() {
    let said = json!({ "type": "seen", "selected": { "notes": [{ "clipId": 1, "noteId": 2 }] }, "showing": 3, "inView": { "startTick": 0, "endTick": 7680 } });
    let clip = json!({ "type": "seen", "selected": { "clip": 4 }, "showing": null, "inView": null });

    let seen = seen_of(serde_json::from_value(said).unwrap());
    let seen_a_clip = seen_of(serde_json::from_value(clip).unwrap());

    assert_eq!(
        seen,
        Ok(Seen { selected: Selected::Notes(vec![NoteRef { clip: ClipId(1), note: NoteId(2) }]), showing: Some(TrackId(3)), in_view: Some(0..7680) })
    );
    assert_eq!(seen_a_clip, Ok(Seen { selected: Selected::Clip(ClipId(4)), showing: None, in_view: None }));
}

#[test]
fn a_refusal_from_the_page_is_passed_on_in_its_words() {
    let refused = || EditorAnswer::Refused { words: "nothing was changed: there is no track named \"Bass\".".to_string() };

    assert_eq!(seen_of(refused()).unwrap_err(), "nothing was changed: there is no track named \"Bass\".");
    assert_eq!(shown_of(refused()).unwrap_err(), "nothing was changed: there is no track named \"Bass\".");
    assert_eq!(shown_of(serde_json::from_value(json!({ "type": "seen", "selected": { "notes": [] }, "showing": null, "inView": null })).unwrap()).unwrap_err(), NOT_WHAT_WAS_ASKED);
}
