use std::time::{Duration, SystemTime};

use saw_core::{Clip, Command, Note, NotesWrite, PPQ, Project, Proposer, Session, TimeSignature, WhySetAside};
use serde_json::json;

use crate::answers::{Asked, answer, no_plugins_running};

use super::worked_on;

fn session_with_claudes_proposal_open() -> Session {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let track = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(8 * 4 * PPQ, vec![Note::new(60, 0, PPQ, 100)]));
    p.place_clip(track, clip, 0);
    let mut s = Session::new(p);
    s.write_notes(NotesWrite::new("Synth", 2, 2, "2.1.000 E4 1/4 v100")).unwrap();
    s
}

#[test]
fn a_proposal_an_app_request_sets_aside_is_kept_at_the_time_the_request_came_in() {
    let mut s = session_with_claudes_proposal_open();
    let replaced = s.proposal().unwrap().id;
    let came_in = SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_000_042);
    let fields = json!({ "track": "Synth", "start_bar": 3, "end_bar": 3, "notes": "3.1.000 G4 1/4 v100", "summary": "A G." });
    let asked = Asked { tool: "write_notes", fields: &fields, by: &Proposer::App("Cursor".to_string()), at: came_in, seen: None, recording: false, sets_controls: &no_plugins_running };

    worked_on(&mut s, &asked, answer).0.unwrap();

    let kept = &s.set_aside()[0];
    assert_eq!((kept.proposal.id, kept.why, kept.set_aside_at), (replaced, WhySetAside::Replaced, came_in));
}
