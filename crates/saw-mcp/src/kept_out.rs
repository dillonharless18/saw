use std::time::SystemTime;

use saw_core::{Clip, Command, Note, PPQ, Project, Proposer, Session, TimeSignature};
use serde_json::{Value, json};

use crate::answers::{Asked, answer};
use crate::tools::tools;

const BAR: u64 = 4 * PPQ;
const C4: u8 = 60;
const KEPT_OUT: &str = "the user keeps AI out of \"Synth\"";

fn synth_kept_out_with_a_proposal_set_aside() -> Session {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let synth = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(2 * BAR, vec![Note::new(C4, 0, PPQ, 100)]));
    p.place_clip(synth, clip, 0);
    let mut s = Session::new(p);
    called(&mut s, "write_notes", json!({ "track": "Synth", "start_bar": 5, "end_bar": 5, "notes": "5.1.000 E4 1/4 v100", "summary": "An E." })).unwrap();
    s.reject();
    s.edit(vec![Command::SetTrackLocked { track: synth, locked: true }]).unwrap();
    s
}

fn called(s: &mut Session, tool: &str, fields: Value) -> Result<String, String> {
    answer(s, &Asked { tool, fields: &fields, by: &Proposer::App("Cursor".to_string()), at: SystemTime::now(), seen: None, recording: false, controls: None })
}

fn on_synth(tool: &str) -> Option<Value> {
    Some(match tool {
        "write_notes" => json!({ "track": "Synth", "start_bar": 1, "end_bar": 1, "notes": "1.1.000 E4 1/4 v100", "summary": "An E." }),
        "copy_bars" => json!({ "track": "Synth", "from_start_bar": 1, "from_end_bar": 1, "to_start_bar": 3, "times": 1, "on_top": false, "summary": "Again." }),
        "transform_notes" => json!({ "target": "bars", "track": "Synth", "start_bar": 1, "end_bar": 1, "operations": [{ "operation": "transpose", "semitones": 12 }], "summary": "Up." }),
        "bring_back" => json!({ "id": 1 }),
        "change_track" => json!({ "operation": "rename", "track": "Synth", "name": "Lead" }),
        "change_clip" => json!({ "operation": "split", "track": "Synth", "bar": 2, "start_bar": 0, "end_bar": 0, "to_bar": 0, "to_track": "", "name": "" }),
        "mix_track" => json!({ "track": "Synth", "muted": true }),
        _ => return None,
    })
}

const CHANGES_NO_TRACK: [&str; 10] = [
    "project_overview",
    "read_bars",
    "list_proposals",
    "finish_proposal",
    "last_proposal",
    "selection_and_view",
    "set_view",
    "set_notes_behind",
    "plugin_controls",
    "set_project",
];

#[test]
fn every_tool_an_outside_app_has_is_either_tried_on_a_kept_out_track_or_changes_no_track() {
    let names: Vec<String> = tools().into_iter().map(|tool| tool.name.to_string()).collect();

    for name in &names {
        assert!(on_synth(name).is_some() || CHANGES_NO_TRACK.contains(&name.as_str()), "{name}: does it change a track? Try it on a kept-out track here, or list it as changing none");
    }
}

#[test]
fn every_tool_that_changes_a_track_is_refused_on_a_kept_out_one_and_nothing_changes() {
    for tool in tools() {
        let Some(fields) = on_synth(&tool.name) else { continue };
        let mut s = synth_kept_out_with_a_proposal_set_aside();
        let before = s.project().clone();

        let refused = called(&mut s, &tool.name, fields).expect_err(&tool.name);

        assert!(refused.contains(KEPT_OUT) || refused.contains("AI is kept out of \"Synth\""), "{}: {refused}", tool.name);
        assert_eq!(s.project(), &before, "{}", tool.name);
        assert!(s.proposal().is_none(), "{}", tool.name);
    }
}

#[test]
fn an_outside_app_is_told_which_tracks_keep_ai_out() {
    let s = synth_kept_out_with_a_proposal_set_aside();

    let told = crate::answers::overview(&s, &Proposer::App("Cursor".to_string()));

    assert!(told.contains("The user keeps AI out of \"Synth\""), "{told}");
}
