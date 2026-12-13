use std::time::SystemTime;

use saw_core::{Clip, Command, MissingAudio, Note, NotesWrite, PPQ, Project, Proposer, Session, TimeSignature};
use serde_json::{Value, json};

use super::{Asked, MOST_CHARS_A_RESULT, answer, asking_app, bars, last_that_fits, overview, proposals};

const BAR: u64 = 4 * PPQ;
const C4: u8 = 60;
const MOST_TOKENS_A_RESULT: usize = 25_000;
const FEWEST_CHARS_A_TOKEN: usize = 2;

fn cursor() -> Proposer {
    Proposer::App("Cursor".to_string())
}

fn project(bars: u32, notes_a_bar: u64) -> Project {
    let mut p = Project::new(120.0, TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars }).unwrap();
    let step = BAR / notes_a_bar;
    let notes = (0..u64::from(bars) * notes_a_bar).map(|at| Note::new(C4 + (at % 12) as u8, at * step, step, 100)).collect();
    let track = p.add_track("Synth");
    let clip = p.add_clip(Clip::midi(u64::from(bars) * BAR, notes));
    p.place_clip(track, clip, 0);
    p
}

fn note_lines(text: &str) -> usize {
    text.lines().filter(|line| line.starts_with(|c: char| c.is_ascii_digit())).count()
}

fn stopped_after(page: &str) -> Option<u32> {
    let rest = page.lines().last()?.strip_prefix("This read stops after bar ")?;
    rest.split(',').next()?.parse().ok()
}

fn read(p: &Project, start_bar: u32, end_bar: u32) -> Result<String, String> {
    bars(p, &MissingAudio::none(), &json!({ "start_bar": start_bar, "end_bar": end_bar }))
}

#[test]
fn bars_that_fit_read_as_saws_assistant_reads_them() {
    let p = project(8, 4);

    assert_eq!(read(&p, 2, 3), Ok(p.read_region(2, 3).unwrap()));
}

#[test]
fn a_long_read_pages_by_whole_bars_each_page_under_25k_tokens_and_together_every_note() {
    let p = project(400, 32);
    let mut start_bar = 1;
    let mut notes_read = 0;
    let mut pages = 0;

    while start_bar <= 400 {
        let page = read(&p, start_bar, 400).unwrap();
        assert!(page.len() / FEWEST_CHARS_A_TOKEN < MOST_TOKENS_A_RESULT, "{} characters", page.len());
        assert!(page.len() <= MOST_CHARS_A_RESULT);
        notes_read += note_lines(&page);
        pages += 1;
        start_bar = stopped_after(&page).map_or(401, |stopped| stopped + 1);
    }

    assert_eq!(notes_read, 400 * 32);
    assert!(pages > 1, "{pages} pages");
}

#[test]
fn a_page_says_where_to_read_on_from() {
    let p = project(400, 32);

    let page = read(&p, 1, 400).unwrap();
    let last = page.lines().last().unwrap();

    let stopped = stopped_after(&page).unwrap();
    assert_eq!(last, format!("This read stops after bar {stopped}, to fit in one result. Read on from bar {} with read_bars.", stopped + 1));
}

#[test]
fn a_bar_too_dense_for_one_result_is_refused_saying_what_to_do() {
    let p = project(2, 3840);

    let refused = read(&p, 1, 2).unwrap_err();

    assert!(refused.starts_with("INVALID_INPUT: bar 1 alone holds more notes than one result can carry"), "{refused}");
    assert!(refused.contains("tell the user"), "{refused}");
}

#[test]
fn a_bad_bar_range_is_refused_by_the_shared_check_quoting_what_was_sent() {
    let p = project(8, 4);

    let refused = bars(&p, &MissingAudio::none(), &json!({ "start_bar": 0, "end_bar": 2 })).unwrap_err();

    assert_eq!(refused, "INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got {\"end_bar\":2,\"start_bar\":0}");
}

#[test]
fn an_end_before_the_start_is_refused_by_the_core_worded_for_the_model() {
    let p = project(8, 4);

    let refused = read(&p, 3, 2).unwrap_err();

    assert!(refused.starts_with("INVALID_INPUT: bad bar range: start_bar 3, end_bar 2."), "{refused}");
}

#[test]
fn the_overview_is_the_projects_overview_and_the_open_proposal_as_told_to_the_app() {
    let mut s = Session::new(project(8, 4));
    s.outside_agent("Cursor").write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C3 1/4 v100")).unwrap();

    let told = overview(&s, &cursor());

    assert!(told.starts_with(&s.project().overview()), "{told}");
    assert!(told.contains("A change you proposed is still open"), "{told}");
}

#[test]
fn with_nothing_proposed_the_proposals_say_so() {
    let s = Session::new(project(8, 4));

    assert_eq!(proposals(&s, &cursor(), SystemTime::now()), "No proposal is open.\nNo proposals are set aside.\n");
}

#[test]
fn the_proposals_give_the_open_one_and_those_set_aside() {
    let mut s = Session::new(project(8, 4));
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C3 1/4 v100")).unwrap();
    s.outside_agent("Cursor").write_notes(NotesWrite::new("Synth", 2, 2, "2.1.000 C3 1/4 v100")).unwrap();

    let told = proposals(&s, &cursor(), SystemTime::now());

    assert!(told.starts_with("A change you proposed is still open"), "{told}");
    assert!(told.contains("Set aside, newest first:\n1: "), "{told}");
}

#[test]
fn an_unknown_tool_is_refused_naming_the_tools() {
    let mut s = Session::new(project(8, 4));
    let asked = Asked { tool: "play", fields: &Value::Null, by: &cursor(), at: SystemTime::now(), seen: None, recording: false };

    assert_eq!(
        answer(&mut s, &asked),
        Err("INVALID_INPUT: there is no tool \"play\". The tools are project_overview, read_bars, list_proposals, write_notes, copy_bars, transform_notes, finish_proposal, bring_back, last_proposal, set_project, change_track, change_clip, mix_track, selection_and_view, set_view, set_notes_behind.".to_string())
    );
}

#[test]
fn the_last_bar_that_fits_is_found_by_halving() {
    for last in 3..=20 {
        assert_eq!(last_that_fits(3, 21, |bar| bar <= last), last);
    }
}

#[test]
fn an_app_is_known_by_the_name_it_announces_or_else_as_an_unnamed_app() {
    assert_eq!(asking_app(Some("Cursor".to_string())), "Cursor");
    assert_eq!(asking_app(Some("  ".to_string())), "an unnamed app");
    assert_eq!(asking_app(None), "an unnamed app");
}

#[test]
fn an_apps_name_is_shown_on_one_line_trimmed_and_at_most_sixty_characters() {
    assert_eq!(asking_app(Some("  Cursor\n".to_string())), "Cursor");
    assert_eq!(asking_app(Some("Claude\nDesktop".to_string())), "Claude Desktop");
    assert_eq!(asking_app(Some("x".repeat(200))), "x".repeat(60));
}
