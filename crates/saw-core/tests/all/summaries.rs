use crate::common;

use std::fs;
use std::time::{Duration, SystemTime};

use common::{BAR, C4, E4, FIXTURE_CLIP_START, G4, QUARTER, project_with};
use saw_core::{BarsCopy, Clip, Note, NotesWrite, Proposal, Session, Transform, TransformTarget};

const BUSY_SYNTH: &str = "A busier synth line, climbing to G.";
const ROOTS: &str = "The bass holds the root under each chord.";
const LAID_OUT: &str = "Bar 3 played again in bar 4.";

fn synth_and_bass() -> Session {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, QUARTER, QUARTER, 100), Note::new(G4, BAR, QUARTER, 100)]);
    let bass = p.add_track("Bass");
    let clip = p.add_clip(Clip::midi(2 * BAR, vec![Note::new(36, 0, QUARTER, 100)]));
    p.place_clip(bass, clip, FIXTURE_CLIP_START);
    Session::new(p)
}

fn said<'a>(track: &'a str, notes: &'a str, summary: &'a str, into: Option<u32>) -> NotesWrite<'a> {
    NotesWrite { summary, into, ..NotesWrite::new(track, 3, 3, notes) }
}

fn copy_of_bar_3(track: Option<&'static str>, summary: &'static str, into: Option<u32>) -> BarsCopy<'static> {
    BarsCopy { track, to_track: None, from_start_bar: 3, from_end_bar: 3, to_start_bar: 4, to_beat: 0, times: 1, variation: None, into, summary, on_top: false }
}

fn summaries(proposal: &Proposal) -> Vec<(String, String)> {
    proposal.rows().iter().map(|row| (row.name.to_string(), row.part.map_or(String::new(), |part| part.summary.clone()))).collect()
}

fn summaries_open(s: &Session) -> Vec<(String, String)> {
    summaries(s.proposal().expect("a proposal is open"))
}

fn pairs(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter().map(|(name, summary)| (name.to_string(), summary.to_string())).collect()
}

fn a_write_on_each_track(s: &mut Session) -> u32 {
    let id = s.write_notes(said("Synth", "3.1.000 C4 1/8 v100\n3.2.000 G4 1/8 v100", BUSY_SYNTH, None)).unwrap().id;
    s.write_notes(said("Bass", "3.1.000 C2 1/2 v100", ROOTS, Some(id))).unwrap();
    id
}

#[test]
fn each_track_a_proposal_writes_to_carries_the_summary_its_write_gave() {
    let mut s = synth_and_bass();

    a_write_on_each_track(&mut s);

    assert_eq!(summaries_open(&s), pairs(&[("Synth", BUSY_SYNTH), ("Bass", ROOTS)]));
}

#[test]
fn a_further_write_on_a_track_replaces_its_summary_and_one_with_none_keeps_it() {
    let mut s = synth_and_bass();
    let id = a_write_on_each_track(&mut s);

    s.write_notes(said("Synth", "3.1.000 E4 1/4 v100", "The synth thinned to one E.", Some(id))).unwrap();
    s.write_notes(said("Bass", "3.3.000 G1 1/4 v80", "", Some(id))).unwrap();

    assert_eq!(summaries_open(&s), pairs(&[("Synth", "The synth thinned to one E."), ("Bass", ROOTS)]));
}

#[test]
fn a_copy_of_every_track_gives_its_summary_only_to_the_tracks_without_one() {
    let mut s = synth_and_bass();
    let id = s.write_notes(said("Synth", "3.1.000 C4 1/8 v100", BUSY_SYNTH, None)).unwrap().id;

    s.copy_bars(copy_of_bar_3(None, LAID_OUT, Some(id))).unwrap();

    assert_eq!(summaries_open(&s), pairs(&[("Synth", BUSY_SYNTH), ("Bass", LAID_OUT)]));
}

#[test]
fn a_copy_of_one_track_replaces_that_tracks_summary() {
    let mut s = synth_and_bass();
    let id = s.write_notes(said("Synth", "3.1.000 C4 1/8 v100", BUSY_SYNTH, None)).unwrap().id;

    s.copy_bars(copy_of_bar_3(Some("Synth"), "The busier line, twice.", Some(id))).unwrap();

    assert_eq!(summaries_open(&s), pairs(&[("Synth", "The busier line, twice.")]));
}

#[test]
fn a_transform_gives_its_summary_to_every_track_it_changes() {
    let mut s = synth_and_bass();
    let bar_3 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" };

    s.transform_notes_with_summary(bar_3, Transform::Transpose { semitones: 2 }, "The synth up a tone.").unwrap();

    assert_eq!(summaries_open(&s), pairs(&[("Synth", "The synth up a tone.")]));
}

#[test]
fn each_track_row_shows_the_summary_of_the_variation_it_picked() {
    let mut s = synth_and_bass();
    let id = s.write_notes(NotesWrite { variation: Some("busy"), ..said("Synth", "3.1.000 C4 1/8 v100", BUSY_SYNTH, None) }).unwrap().id;
    s.write_notes(NotesWrite { variation: Some("sparse"), ..said("Synth", "3.1.000 E4 1/1 v80", "One long E.", Some(id)) }).unwrap();
    let synth = s.project().tracks()[0].id;

    assert!(s.pick_variation(id, Some(synth), 1));

    assert_eq!(summaries_open(&s), pairs(&[("Synth", "One long E.")]));
}

#[test]
fn a_proposal_brought_back_keeps_its_summaries() {
    let mut s = synth_and_bass();
    let id = a_write_on_each_track(&mut s);
    s.reject();

    s.bring_back(id).unwrap();

    assert_eq!(summaries_open(&s), pairs(&[("Synth", BUSY_SYNTH), ("Bass", ROOTS)]));
}

#[test]
fn a_set_aside_proposal_is_saved_and_opened_with_its_summaries() {
    let mut s = synth_and_bass();
    a_write_on_each_track(&mut s);
    s.reject();
    let kept = s.set_aside_to_save(SystemTime::UNIX_EPOCH + Duration::from_secs(1_764_590_400));
    let folder = std::env::temp_dir().join(format!("saw-summaries-{}", std::process::id())).join("Song.saw");
    let _ = fs::remove_dir_all(&folder);

    common::save_chat(&folder, &[], &kept).unwrap();
    let opened = common::open_chat_beside_no_drums(&folder).unwrap();

    assert_eq!(summaries(&opened.set_aside[0].proposal), pairs(&[("Synth", BUSY_SYNTH), ("Bass", ROOTS)]));
}

#[test]
fn an_outside_apps_write_and_the_transform_joining_it_carry_their_summaries_as_claudes_do() {
    let mut s = synth_and_bass();
    s.outside_agent("Cursor").write_notes(said("Bass", "3.1.000 C2 1/2 v100", ROOTS, None)).unwrap();
    assert_eq!(summaries_open(&s), pairs(&[("Bass", ROOTS)]));

    let bar_3 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" };
    s.outside_agent("Cursor").transform_notes(bar_3, Transform::Transpose { semitones: 2 }, "The synth up a tone.").unwrap();

    assert_eq!(summaries_open(&s), pairs(&[("Bass", ROOTS), ("Synth", "The synth up a tone.")]));
}
