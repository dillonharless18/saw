use std::thread;

use saw_core::tool_input::{Fields, ViewChangeAsked, set_notes_behind, set_view};
use saw_core::{ClipId, NoteId, NoteRef};
use serde_json::json;

use super::*;

const NO_TIME: Duration = Duration::from_millis(20);

fn grid_of_an_eighth() -> ViewChangeAsked {
    ViewChangeAsked::View(set_view(Fields::of(&json!({ "grid": "1/8" })), "").expect("a view change"))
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
fn an_apps_notes_behind_reaches_the_page_as_the_assistants_does() {
    for asked in [json!({ "all": false }), json!({ "track": "Bass", "on_others": true, "others_here": false })] {
        let change = ViewChangeAsked::NotesBehind(set_notes_behind(Fields::of(&asked), "").unwrap());
        let assistants = crate::tools::tool_request("set_notes_behind".to_string(), asked, String::new()).unwrap();

        let heard = serde_json::to_value(EditorAsked { id: 1, ask: EditorAsk::Show { change } }).unwrap();

        assert_eq!(heard["ask"], json!({ "type": "show", "change": assistants }));
    }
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

#[test]
fn an_outside_apps_work_reaches_the_page_with_the_project_as_it_is_now() {
    let mut session = saw_core::Session::new(saw_core::Project::new(120.0, saw_core::TimeSignature::new(4, 4)));
    let work = OutsideWork {
        app: "Cursor".to_string(),
        proposal: Some(2),
        brought_back_from: Some(1),
        settings: vec![SteppedChange { step: 4, changes: vec!["Tempo 120 → 90 bpm".to_string()] }],
        mixed: vec!["Muted \"Synth\"".to_string()],
    };
    session.set_project(saw_core::ProjectSettings { tempo_bpm: Some(90.0), ..saw_core::ProjectSettings::default() }).unwrap();

    let page = serde_json::to_value(OutsideWorkView::of(work, ProjectView::of(&session))).unwrap();

    assert_eq!(page["app"], json!("Cursor"));
    assert_eq!(page["proposal"], json!(2));
    assert_eq!(page["broughtBackFrom"], json!(1));
    assert_eq!(page["settings"], json!([{ "step": 4, "changes": ["Tempo 120 → 90 bpm"] }]));
    assert_eq!(page["mixed"], json!(["Muted \"Synth\""]));
    assert_eq!(page["project"]["tempoBpm"], json!(90.0));
}
