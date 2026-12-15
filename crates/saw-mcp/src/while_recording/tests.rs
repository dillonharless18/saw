use std::time::SystemTime;

use saw_core::tool_input::WAIT_WHILE_RECORDING;
use saw_core::{Clip, Command, Note, NotesWrite, PPQ, Project, Proposer, Session, TimeSignature};
use serde_json::{Value, json};

use crate::answers::{Asked, answer, no_plugins_running, proposals};

const BAR: u64 = 4 * PPQ;
const C4: u8 = 60;

fn cursor() -> Proposer {
    Proposer::App("Cursor".to_string())
}

fn session() -> Session {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let track = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(8 * BAR, vec![Note::new(C4, 0, PPQ, 100)]));
    p.place_clip(track, clip, 0);
    Session::new(p)
}

fn with_one_set_aside() -> Session {
    let mut s = session();
    answered(&mut s, false, "write_notes", write_bar(3)).unwrap();
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 D4 1/4 v100")).unwrap();
    s
}

fn answered(s: &mut Session, recording: bool, tool: &str, fields: Value) -> Result<String, String> {
    answer(s, &Asked { tool, fields: &fields, by: &cursor(), at: SystemTime::now(), seen: None, recording, sets_controls: &no_plugins_running })
}

fn while_recording(s: &mut Session, tool: &str, fields: Value) -> Result<String, String> {
    answered(s, true, tool, fields)
}

fn write_bar(bar: u32) -> Value {
    json!({ "track": "Synth", "start_bar": bar, "end_bar": bar, "notes": format!("{bar}.1.000 G4 1/4 v100"), "summary": "A G on the downbeat." })
}

fn as_it_stands(s: &Session) -> (Project, Option<u32>, String) {
    let at = SystemTime::UNIX_EPOCH;
    (s.project().clone(), s.proposal().map(|open| open.id), proposals(s, &cursor(), at))
}

fn refused_changing_nothing(tool: &str, fields: Value) {
    let mut s = with_one_set_aside();
    let before = as_it_stands(&s);

    let refused = while_recording(&mut s, tool, fields);

    assert_eq!(refused, Err(WAIT_WHILE_RECORDING.to_string()), "{tool}");
    assert_eq!(as_it_stands(&s), before, "{tool}");
}

#[test]
fn while_the_user_records_an_app_is_told_to_wait_and_nothing_is_proposed_or_brought_back() {
    refused_changing_nothing("write_notes", write_bar(1));
    refused_changing_nothing(
        "copy_bars",
        json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 2, "times": 1, "on_top": false, "summary": "Again." }),
    );
    refused_changing_nothing(
        "transform_notes",
        json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 1, "operation": "transpose", "semitones": 12, "summary": "Up." }),
    );
    refused_changing_nothing("bring_back", json!({ "id": 1 }));
}

#[test]
fn while_the_user_records_an_app_changes_no_track_clip_or_setting_that_moves_the_music() {
    refused_changing_nothing("set_project", json!({ "tempo_bpm": 100 }));
    refused_changing_nothing("set_project", json!({ "tempo_bpm": 100, "master_volume": 70 }));
    refused_changing_nothing("change_track", json!({ "operation": "rename", "track": "Synth", "name": "Lead" }));
    refused_changing_nothing("change_track", json!({ "operation": "move", "track": "Synth", "amount": 1 }));
    refused_changing_nothing("change_track", json!({ "operation": "add", "sound": "warm-pad", "name": "" }));
    refused_changing_nothing("change_clip", json!({ "operation": "resize", "track": "Synth", "bar": 1, "end_bar": 1 }));
}

#[test]
fn while_the_user_records_an_app_may_still_mix_read_and_finish_its_proposal() {
    let mut s = with_one_set_aside();
    answered(&mut s, false, "write_notes", write_bar(5)).unwrap();
    let synth = |s: &Session| s.project().tracks()[0].clone();
    let before = synth(&s);

    for (tool, fields) in [
        ("project_overview", json!({})),
        ("list_proposals", json!({})),
        ("mix_track", json!({ "track": "Synth", "volume": 70, "muted": "" })),
        ("set_project", json!({ "master_volume": 70, "reverb_size": 30, "reverb_mix": 20 })),
        ("change_track", json!({ "operation": "set_pan", "track": "Synth", "amount": -20 })),
    ] {
        let answer = while_recording(&mut s, tool, fields.clone());
        assert!(answer.is_ok(), "{tool} {fields}: {answer:?}");
    }
    let finished = while_recording(&mut s, "finish_proposal", json!({}));

    assert_ne!(synth(&s).strip.volume, before.strip.volume);
    assert_ne!(synth(&s).strip.pan, before.strip.pan);
    assert!(finished.as_ref().is_ok_and(|told| told.starts_with("Your proposal 3 is finished.")), "{finished:?}");
}

#[test]
fn when_the_user_is_not_recording_an_app_is_not_held_back() {
    let mut s = with_one_set_aside();

    let brought_back = answered(&mut s, false, "bring_back", json!({ "id": 1 }));

    assert!(brought_back.is_ok(), "{brought_back:?}");
}
