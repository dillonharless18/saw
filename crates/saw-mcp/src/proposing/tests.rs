use std::time::SystemTime;

use saw_core::{Clip, Command, MAX_TRANSFORM_OPERATIONS, Note, NotesWrite, PPQ, Project, Proposer, Session, TimeSignature, TransformError};
use serde_json::{Value, json};

use crate::answers::{Asked, answer};

const BAR: u64 = 4 * PPQ;
const C4: u8 = 60;
const E4: u8 = 64;

fn cursor() -> Proposer {
    Proposer::App("Cursor".to_string())
}

fn session() -> Session {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let track = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(8 * BAR, vec![Note::new(C4, 0, PPQ, 100), Note::new(E4, BAR, PPQ, 90)]));
    p.place_clip(track, clip, 0);
    Session::new(p)
}

fn called(s: &mut Session, tool: &str, fields: Value) -> Result<String, String> {
    answer(s, &Asked { tool, fields: &fields, by: &cursor(), at: SystemTime::now(), seen: None, recording: false, controls: None })
}

fn write_bar(bar: u32) -> Value {
    json!({ "track": "Synth", "start_bar": bar, "end_bar": bar, "notes": format!("{bar}.1.000 G4 1/4 v100"), "summary": "A G on the downbeat." })
}

fn open_id(s: &Session) -> u32 {
    s.proposal().unwrap().id
}

#[test]
fn a_write_opens_a_proposal_naming_the_app_and_says_how_it_joins_and_who_accepts() {
    let mut s = session();

    let told = called(&mut s, "write_notes", write_bar(3)).unwrap();

    assert_eq!(s.proposal().unwrap().by, cursor());
    assert!(told.starts_with("Wrote bar 3 on the track \"Synth\". It opened your proposal 1."), "{told}");
    assert!(told.contains("join it until you call finish_proposal"), "{told}");
    assert!(told.contains("only the user accepts or rejects it"), "{told}");
    assert!(told.contains("The card shows: "), "{told}");
}

#[test]
fn a_copy_and_a_transform_join_the_apps_proposal_and_after_finishing_a_write_starts_another() {
    let mut s = session();
    called(&mut s, "write_notes", write_bar(1)).unwrap();
    let first = open_id(&s);

    let copied = called(
        &mut s,
        "copy_bars",
        json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 2, "to_start_bar": 3, "times": 2, "on_top": false, "summary": "The riff again." }),
    )
    .unwrap();
    let transformed = called(
        &mut s,
        "transform_notes",
        json!({ "target": "bars", "track": "Synth", "start_bar": 2, "end_bar": 2, "operations": [{ "operation": "transpose", "semitones": 12 }], "summary": "Up an octave." }),
    )
    .unwrap();
    let finished = called(&mut s, "finish_proposal", json!({})).unwrap();
    called(&mut s, "write_notes", write_bar(8)).unwrap();

    assert!(copied.starts_with("Copied to bars 3 to 6 on \"Synth\""), "{copied}");
    assert!(copied.contains("It joined your proposal 1."), "{copied}");
    assert!(transformed.starts_with("Transformed the notes on the track \"Synth\" in bar 2. It joined your proposal 1."), "{transformed}");
    assert!(finished.starts_with("Your proposal 1 is finished"), "{finished}");
    assert_ne!(open_id(&s), first);
}

#[test]
fn finishing_with_nothing_of_the_apps_open_says_so() {
    let mut s = session();

    assert_eq!(
        called(&mut s, "finish_proposal", json!({})),
        Ok("You have no proposal open to finish: your next write_notes, copy_bars or transform_notes starts one.".to_string())
    );
}

#[test]
fn a_write_that_sets_another_proposal_aside_says_so() {
    let mut s = session();
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 D4 1/4 v100")).unwrap();

    let told = called(&mut s, "write_notes", write_bar(3)).unwrap();

    assert!(told.ends_with("The proposal that was open (number 1) was set aside; the user can bring it back."), "{told}");
}

#[test]
fn a_bad_write_gets_the_shared_checks_words() {
    let mut s = session();

    let refused = called(&mut s, "write_notes", json!({ "track": "Synth", "start_bar": 0 })).unwrap_err();

    assert!(refused.starts_with("INVALID_INPUT: write_notes needs track (its name)"), "{refused}");
    assert!(s.proposal().is_none());
}

#[test]
fn a_write_the_core_refuses_gets_the_cores_words() {
    let mut s = session();

    let refused = called(&mut s, "write_notes", json!({ "track": "Bass", "start_bar": 1, "end_bar": 1, "notes": "", "summary": "Bass." })).unwrap_err();

    assert_eq!(refused, "nothing was written: there is no track named \"Bass\". The tracks are: \"Synth\".");
}

#[test]
fn a_transform_of_the_selection_is_refused_until_the_selection_reaches_apps_saying_what_to_do() {
    let mut s = session();

    let refused = called(&mut s, "transform_notes", json!({ "target": "selection", "operations": [{ "operation": "transpose", "semitones": 2 }], "summary": "Up." }))
        .unwrap_err();

    assert!(refused.contains("target \"bars\""), "{refused}");
    assert!(s.proposal().is_none());
}

fn transposed_up_by_one(times: usize) -> Value {
    let operations = vec![json!({ "operation": "transpose", "semitones": 1 }); times];
    json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 2, "operations": operations, "summary": "Up." })
}

#[test]
fn an_apps_transform_of_as_many_operations_as_the_cap_is_proposed() {
    let mut s = session();

    called(&mut s, "transform_notes", transposed_up_by_one(MAX_TRANSFORM_OPERATIONS)).unwrap();

    assert_eq!(s.proposal().unwrap().by, cursor());
}

#[test]
fn an_apps_transform_of_more_operations_than_the_cap_is_refused_naming_the_limit_and_proposes_nothing() {
    let mut s = session();

    let refused = called(&mut s, "transform_notes", transposed_up_by_one(MAX_TRANSFORM_OPERATIONS + 1)).unwrap_err();

    assert_eq!(refused, TransformError::TooManyOperations { asked: MAX_TRANSFORM_OPERATIONS + 1 }.to_string());
    assert!(s.proposal().is_none());
}

#[test]
fn a_copy_of_the_selection_is_refused_here_saying_to_copy_bars() {
    let mut s = session();

    let refused = called(&mut s, "copy_bars", json!({ "source": "selection", "to_start_bar": 3, "times": 1, "on_top": true, "summary": "Again." }))
        .unwrap_err();

    assert!(refused.contains("Copy bars: from_start_bar and from_end_bar"), "{refused}");
    assert!(s.proposal().is_none());
}

#[test]
fn the_last_proposal_is_told_from_none_to_still_open_to_accepted() {
    let mut s = session();
    assert_eq!(called(&mut s, "last_proposal", json!({})), Ok("You have proposed nothing since SAW opened this project.".to_string()));

    called(&mut s, "write_notes", write_bar(3)).unwrap();
    let open = called(&mut s, "last_proposal", json!({})).unwrap();
    s.accept(open_id(&s)).unwrap();
    let accepted = called(&mut s, "last_proposal", json!({})).unwrap();

    assert!(open.starts_with("Your last proposal, number 1, is still open"), "{open}");
    assert!(accepted.starts_with("The user accepted your last proposal, number 1: its notes are in the music now."), "{accepted}");
}

#[test]
fn the_last_proposal_is_told_rejected() {
    let mut s = session();
    called(&mut s, "write_notes", write_bar(3)).unwrap();

    s.reject();

    let told = called(&mut s, "last_proposal", json!({})).unwrap();
    assert!(told.starts_with("The user rejected your last proposal, number 1."), "{told}");
    assert!(told.contains("bring_back"), "{told}");
}

#[test]
fn the_last_proposal_is_told_set_aside_naming_whose_proposal_took_over() {
    let mut s = session();
    called(&mut s, "write_notes", write_bar(3)).unwrap();

    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 D4 1/4 v100")).unwrap();

    let told = called(&mut s, "last_proposal", json!({})).unwrap();
    assert!(told.starts_with("Your last proposal, number 1, was replaced by a newer proposal from SAW's assistant."), "{told}");
}

#[test]
fn the_proposals_start_with_what_became_of_the_apps_last_once_it_is_no_longer_open() {
    let mut s = session();
    called(&mut s, "write_notes", write_bar(3)).unwrap();
    s.reject();

    let listed = called(&mut s, "list_proposals", json!({})).unwrap();

    assert!(listed.starts_with("The user rejected your last proposal, number 1."), "{listed}");
    assert!(listed.contains("No proposal is open."), "{listed}");
}

#[test]
fn a_set_aside_proposal_is_brought_back_by_its_number() {
    let mut s = session();
    called(&mut s, "write_notes", write_bar(3)).unwrap();
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 D4 1/4 v100")).unwrap();

    let told = called(&mut s, "bring_back", json!({ "id": 1 })).unwrap();

    assert!(told.starts_with("Brought back proposal 1 as proposal 3, which is now open."), "{told}");
    assert_eq!(s.proposal().unwrap().by, cursor());
}

#[test]
fn bringing_back_a_number_not_set_aside_gets_the_cores_words() {
    let mut s = session();

    let refused = called(&mut s, "bring_back", json!({ "id": 4 })).unwrap_err();

    assert_eq!(refused, "Can't bring back: no proposals are set aside.");
}

#[test]
fn bringing_back_needs_a_whole_number() {
    let mut s = session();

    let refused = called(&mut s, "bring_back", json!({ "id": "one" })).unwrap_err();

    assert_eq!(refused, "INVALID_INPUT: bring_back needs id, the number of a set-aside proposal from list_proposals. Got {\"id\":\"one\"}");
}

#[test]
fn a_proposal_after_the_last_was_rejected_says_so_first() {
    let mut s = session();
    called(&mut s, "write_notes", write_bar(3)).unwrap();
    s.reject();

    let told = called(&mut s, "write_notes", write_bar(4)).unwrap();

    assert!(told.starts_with("The user rejected your last proposal, number 1."), "{told}");
    assert!(told.contains("Wrote bar 4 on the track \"Synth\". It opened your proposal 2."), "{told}");
}

#[test]
fn a_copy_on_top_says_it_was_added_and_that_nothing_gave_way() {
    let mut s = session();

    let told = called(
        &mut s,
        "copy_bars",
        json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 2, "times": 1, "on_top": true, "summary": "Bar 1 over bar 2." }),
    );

    assert!(
        told.as_ref().is_ok_and(|told| told.starts_with("Added on top of what is in bar 2 on \"Synth\"") && told.contains("; nothing that starts there gives way")),
        "{told:?}"
    );
}

#[test]
fn a_copy_from_a_beat_says_where_it_runs_by_position() {
    let mut s = session();

    let told = called(
        &mut s,
        "copy_bars",
        json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 3, "to_beat": 3, "times": 1, "on_top": false, "summary": "Bar 1 from beat 3 of bar 3." }),
    );

    assert!(told.as_ref().is_ok_and(|told| told.starts_with("Copied to the stretch from 3.3.000 up to 4.3.000 on \"Synth\" (1 note(s))")), "{told:?}");
}

#[test]
fn a_copy_on_every_track_may_give_the_track_as_blank() {
    let mut s = session();

    let told = called(
        &mut s,
        "copy_bars",
        json!({ "track": "", "every_track": true, "from_start_bar": 1, "from_end_bar": 2, "to_start_bar": 3, "times": 1, "on_top": false, "summary": "Again." }),
    );

    assert!(told.is_ok_and(|told| told.starts_with("Copied to bars 3 to 4 on \"Synth\"")));
}

#[test]
fn a_brought_back_proposal_is_said_not_to_be_joined() {
    let mut s = session();
    called(&mut s, "write_notes", write_bar(3)).unwrap();
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 D4 1/4 v100")).unwrap();

    let told = called(&mut s, "bring_back", json!({ "id": 1 })).unwrap();

    assert!(told.ends_with("your next write_notes, copy_bars or transform_notes starts a new proposal and sets this one aside."), "{told}");
}

#[test]
fn a_transform_over_bars_keeps_to_the_pitches_named() {
    let mut s = session();

    called(
        &mut s,
        "transform_notes",
        json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 2, "pitches": "E4", "operations": [{ "operation": "transpose", "semitones": 12 }], "summary": "The E up an octave." }),
    )
    .unwrap();

    let pitches: Vec<u8> = s.audible().timeline_notes().iter().map(|note| note.pitch).collect();
    assert_eq!(pitches, [C4, E4 + 12]);
}

#[test]
fn a_transform_names_each_pitch_named_that_starts_nowhere_in_those_bars() {
    let mut s = session();

    let told = called(
        &mut s,
        "transform_notes",
        json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 2, "pitches": "E4, G4, B4", "operations": [{ "operation": "transpose", "semitones": 12 }], "summary": "The E up an octave." }),
    )
    .unwrap();

    assert!(
        told.starts_with("Transformed the notes on the track \"Synth\" in bars 1 to 2. No G4 or B4 starts in those bars, so none was changed. It opened your proposal 1."),
        "{told}"
    );
}

#[test]
fn a_transform_naming_pitches_with_the_selection_is_refused() {
    let mut s = session();

    let refused = called(&mut s, "transform_notes", json!({ "target": "selection", "pitches": "E4", "operations": [{ "operation": "transpose", "semitones": 12 }], "summary": "Up." }))
        .unwrap_err();

    assert!(refused.contains("pitches is \"\" unless target is \"bars\""), "{refused}");
}

#[test]
fn transform_notes_sent_every_placeholder_in_the_core_table_changes_only_the_fields_given() {
    let mut s = session();
    let given = json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 1, "operations": [{ "operation": "transpose", "semitones": 12, "step": "none", "count": 0, "velocity": 0, "percent": 0 }], "summary": "Up an octave." });

    let transformed = called(&mut s, "transform_notes", crate::core_table::every_placeholder_of_with("transform_notes", given));

    assert!(transformed.as_ref().is_ok_and(|told| told.starts_with("Transformed the notes on the track \"Synth\" in bar 1.")), "{transformed:?}");
}
