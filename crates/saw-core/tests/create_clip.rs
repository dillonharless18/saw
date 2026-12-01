mod common;

use common::{four_four, placed, saved_json, BAR, C4, E4, G4, QUARTER};
use saw_core::{Clip, ClipChange, ClipId, Command, HandStep, Note, NotesWrite, Project, Session, TrackId, WhySetAside};

const BARS: u32 = 16;
const PROJECT_END: u64 = 16 * BAR;
const ONE_BAR: u64 = BAR;
const TWO_BARS: u64 = 2 * BAR;
const FOUR_BARS: u64 = 4 * BAR;
const EIGHT_BARS: u64 = 8 * BAR;
const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_6: u64 = 5 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_9: u64 = 8 * BAR;
const BAR_11: u64 = 10 * BAR;
const BAR_13: u64 = 12 * BAR;

struct Keys {
    session: Session,
    track: TrackId,
    intro: ClipId,
    fill: ClipId,
    chorus: ClipId,
}

fn note(pitch: u8, start_tick: u64) -> Note {
    Note::new(pitch, start_tick, QUARTER, 100)
}

fn intro_fill_and_chorus() -> Keys {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Keys");
    let intro = project.add_clip(Clip::midi(FOUR_BARS, vec![note(C4, 0), note(E4, BAR_3)]).named("Intro"));
    let fill = project.add_clip(Clip::midi(ONE_BAR, vec![note(C4, 0), note(G4, QUARTER)]).named("Fill"));
    let chorus = project.add_clip(Clip::midi(EIGHT_BARS, vec![note(C4, 0), note(E4, BAR), note(G4, 4 * BAR), note(C4, 5 * BAR)]).named("Chorus"));
    project.place_clip(track, intro, 0);
    project.place_clip(track, fill, BAR_6);
    project.place_clip(track, chorus, BAR_9);
    Keys { session: Session::new(project), track, intro, fill, chorus }
}

fn create(track: TrackId, ticks: std::ops::Range<u64>, name: &str) -> Command {
    Command::CreateClip { track, start_tick: ticks.start, end_tick: ticks.end, name: name.to_string() }
}

fn ending_before_it_starts(start_tick: u64, end_tick: u64) -> std::ops::Range<u64> {
    start_tick..end_tick
}

fn draw(keys: &mut Keys, ticks: std::ops::Range<u64>, name: &str) -> Result<(), String> {
    keys.session.edit(vec![create(keys.track, ticks, name)]).map(|_| ()).map_err(|refusal| refusal.to_string())
}

fn claude_creates(keys: &mut Keys, start_bar: u32, end_bar: u32, name: &str) -> Result<Vec<String>, String> {
    keys.session
        .change_clip(ClipChange::Create { track: "Keys", start_bar, end_bar, name })
        .map(|made| made.changes)
        .map_err(|refusal| refusal.to_string())
}

fn clip_placed_at(p: &Project, track: TrackId, start_tick: u64) -> ClipId {
    let found = placed(p, track).into_iter().find(|(_, start, _)| *start == start_tick);
    found.expect("a clip is placed there").0
}

fn all_but_the_id_counter(p: &Project) -> serde_json::Value {
    let mut file = saved_json(p);
    file.as_object_mut().expect("a project file is an object").remove("next_id");
    file
}

fn open_proposal(keys: &mut Keys) -> saw_core::Proposal {
    keys.session.write_notes(NotesWrite::new("Keys", 1, 1, "1.1.000 C3 1/4 v100")).unwrap().clone()
}

#[test]
fn a_clip_drawn_on_empty_bars_is_an_empty_midi_clip_named_after_its_track_made_in_one_step() {
    let mut keys = intro_fill_and_chorus();

    draw(&mut keys, BAR_7..BAR_9, "").unwrap();

    let p = keys.session.project();
    let made = clip_placed_at(p, keys.track, BAR_7);
    assert_eq!(
        placed(p, keys.track),
        vec![(keys.intro, 0, FOUR_BARS), (keys.fill, BAR_6, ONE_BAR), (made, BAR_7, TWO_BARS), (keys.chorus, BAR_9, EIGHT_BARS)]
    );
    let clip = p.clip(made).expect("the new clip is in the list");
    assert_eq!((clip.name(), clip.notes().len()), ("Keys", 0));
    assert_eq!(keys.session.done_step_ids().len(), 1);
}

#[test]
fn a_clip_drawn_with_a_name_takes_it_trimmed() {
    let mut keys = intro_fill_and_chorus();

    draw(&mut keys, BAR_5..BAR_6, "  Bridge ").unwrap();

    let made = clip_placed_at(keys.session.project(), keys.track, BAR_5);
    assert_eq!(keys.session.project().clip(made).map(|clip| clip.name()), Some("Bridge"));
}

#[test]
fn undo_takes_a_drawn_clip_away_exactly_and_redo_makes_it_again_with_the_same_id() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();
    draw(&mut keys, BAR_7..BAR_9, "").unwrap();
    let made = keys.session.project().clone();

    keys.session.undo().unwrap();
    assert_eq!(all_but_the_id_counter(keys.session.project()), all_but_the_id_counter(&before));

    keys.session.redo().unwrap();
    assert_eq!(keys.session.project(), &made);
}

#[test]
fn a_clip_drawn_over_others_cuts_them_as_a_move_would_and_one_undo_restores_them_exactly() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();

    draw(&mut keys, BAR_3..BAR_13, "").unwrap();

    let p = keys.session.project().clone();
    let made = clip_placed_at(&p, keys.track, BAR_3);
    let trimmed_chorus = placed(&p, keys.track).into_iter().find(|(clip, _, _)| *clip == keys.chorus);
    assert_eq!(placed(&p, keys.track)[..2], [(keys.intro, 0, TWO_BARS), (made, BAR_3, EIGHT_BARS + TWO_BARS)]);
    assert_eq!(p.clip(keys.fill), None, "the fill it covered is taken out");
    assert_eq!(trimmed_chorus, Some((keys.chorus, BAR_13, FOUR_BARS)), "the chorus is trimmed to start where the new clip ends");
    assert_eq!(keys.session.done_step_ids().len(), 1);

    keys.session.undo().unwrap();
    assert_eq!(all_but_the_id_counter(keys.session.project()), all_but_the_id_counter(&before));

    keys.session.redo().unwrap();
    assert_eq!(keys.session.project(), &p);
}

#[test]
fn a_clip_drawn_inside_another_splits_it_around_itself_and_one_undo_restores_it_exactly() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();

    draw(&mut keys, BAR_11..BAR_13, "Break").unwrap();

    let p = keys.session.project().clone();
    let made = clip_placed_at(&p, keys.track, BAR_11);
    let after = clip_placed_at(&p, keys.track, BAR_13);
    assert_eq!(
        placed(&p, keys.track)[2..],
        [(keys.chorus, BAR_9, TWO_BARS), (made, BAR_11, TWO_BARS), (after, BAR_13, FOUR_BARS)]
    );
    assert_eq!(p.clip(after).map(|clip| clip.name()), Some("Chorus"));

    keys.session.undo().unwrap();
    assert_eq!(all_but_the_id_counter(keys.session.project()), all_but_the_id_counter(&before));
}

#[test]
fn a_clip_that_would_end_before_it_starts_start_or_end_past_the_project_or_go_on_no_track_is_refused_and_changes_nothing() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();
    let no_track = TrackId(999);

    let refusals = [
        draw(&mut keys, BAR_7..BAR_7, ""),
        draw(&mut keys, ending_before_it_starts(BAR_9, BAR_7), ""),
        draw(&mut keys, PROJECT_END..PROJECT_END + BAR, ""),
        draw(&mut keys, BAR_13..PROJECT_END + 4 * BAR, ""),
        keys.session.edit(vec![create(no_track, BAR_7..BAR_9, "")]).map(|_| ()).map_err(|refusal| refusal.to_string()),
    ];

    assert_eq!(
        refusals,
        [
            Err("a clip must end after it starts; make it at least one bar long".to_string()),
            Err("a clip must end after it starts; make it at least one bar long".to_string()),
            Err("the project is 16 bars long, so a clip cannot start at bar 17; start it at bar 16 or earlier".to_string()),
            Err("the project is 16 bars long, so a clip cannot end at bar 20; end it at bar 16 or earlier".to_string()),
            Err("there is no track 999".to_string()),
        ]
    );
    assert_eq!(keys.session.project(), &before);
    assert!(keys.session.done_step_ids().is_empty());
}

#[test]
fn the_gate_asks_before_a_clip_is_drawn_by_hand_with_a_proposal_open() {
    let mut keys = intro_fill_and_chorus();
    open_proposal(&mut keys);

    assert!(keys.session.would_set_aside(&HandStep::Edit(vec![create(keys.track, BAR_7..BAR_9, "")])));
}

#[test]
fn claudes_card_says_which_clip_it_made_on_which_track_and_bars() {
    let mut keys = intro_fill_and_chorus();

    assert_eq!(claude_creates(&mut keys, 7, 8, "Bridge"), Ok(vec!["Made an empty clip \"Bridge\" on \"Keys\", bars 7 to 8".to_string()]));
    assert_eq!(claude_creates(&mut keys, 5, 5, ""), Ok(vec!["Made an empty clip \"Keys\" on \"Keys\", bar 5".to_string()]));
}

#[test]
fn claudes_card_has_a_line_for_each_clip_it_cut() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();

    let made = keys.session.change_clip(ClipChange::Create { track: "Keys", start_bar: 3, end_bar: 12, name: "Bridge" }).unwrap();

    assert_eq!(
        made.changes,
        vec![
            "Made an empty clip \"Bridge\" on \"Keys\", bars 3 to 12".to_string(),
            "It cut \"Intro\" (bars 1 to 4) to bars 1 to 2; its 1 note in 3 to 4 is hidden, not deleted".to_string(),
            "It took out \"Fill\" (bar 6) with its 2 notes".to_string(),
            "It trimmed \"Chorus\" to start at bar 13; its 2 notes in bars 9 to 12 are hidden".to_string(),
        ]
    );
    assert_eq!(keys.session.undo_step(made.step), Ok(true));
    assert_eq!(all_but_the_id_counter(keys.session.project()), all_but_the_id_counter(&before));
}

#[test]
fn claudes_create_is_refused_in_words_for_an_end_before_its_start_bar_0_past_the_end_or_an_unknown_track() {
    let mut keys = intro_fill_and_chorus();
    let before = keys.session.project().clone();

    let unknown = keys.session.change_clip(ClipChange::Create { track: "Pads", start_bar: 7, end_bar: 8, name: "" }).map_err(|e| e.to_string());

    assert_eq!(
        claude_creates(&mut keys, 12, 8, ""),
        Err("nothing was changed: a clip cannot end at bar 8, before it starts at bar 12; end it at bar 12 or later".to_string())
    );
    assert_eq!(claude_creates(&mut keys, 0, 8, ""), Err("nothing was changed: bars count from 1, so there is no bar 0".to_string()));
    assert_eq!(
        claude_creates(&mut keys, 13, 20, ""),
        Err("nothing was changed: the project is 16 bars long, so a clip cannot end at bar 20; end it at bar 16 or earlier".to_string())
    );
    assert_eq!(unknown, Err("nothing was changed: there is no track named \"Pads\". The tracks are: \"Keys\".".to_string()));
    assert_eq!(keys.session.project(), &before);
}

#[test]
fn claudes_create_sets_an_open_proposal_aside_as_a_clip_change() {
    let mut keys = intro_fill_and_chorus();
    let open = open_proposal(&mut keys);

    let made = keys.session.change_clip(ClipChange::Create { track: "Keys", start_bar: 7, end_bar: 8, name: "" }).unwrap();

    assert_eq!(made.proposal_set_aside, Some(open.id));
    let newest = &keys.session.set_aside()[0];
    assert_eq!((&newest.proposal, newest.why), (&open, WhySetAside::ClipChange));
}
