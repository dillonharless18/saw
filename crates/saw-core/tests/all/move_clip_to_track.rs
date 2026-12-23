use crate::common;

use common::{assert_as_before_but_the_id_counter, four_four_bars_long, heard_from, open_proposal_on, placed, quarter_note, set_clip_length, BAR, C4, G4};
use saw_core::{Clip, ClipChange, ClipId, Command, HandStep, Pad, Project, Session, Sound, TrackId, TrackKind};

const BARS: u32 = 16;
const TWO_BARS: u64 = 2 * BAR;
const EIGHT_BARS: u64 = 8 * BAR;
const BAR_3: u64 = 2 * BAR;
const BAR_5: u64 = 4 * BAR;
const BAR_7: u64 = 6 * BAR;
const BAR_9: u64 = 8 * BAR;
const HIDDEN_PAST_ITS_END: u64 = 3 * BAR;

struct Band {
    session: Session,
    bass: TrackId,
    lead: TrackId,
    drums: TrackId,
    vox: TrackId,
    fill: ClipId,
    riff: ClipId,
}

fn kick(start_tick: u64) -> saw_core::Note {
    quarter_note(Pad::Kick.pitch(), start_tick)
}

fn fill_of(hidden: saw_core::Note) -> Clip {
    Clip::midi(4 * BAR, vec![kick(0), quarter_note(Pad::Snare.pitch(), BAR), hidden]).named("Fill")
}

fn band_with_fill(fill: Clip) -> Band {
    let mut project = four_four_bars_long(BARS);
    let bass = project.add_track_playing("Bass", Sound::Bass);
    let lead = project.add_track_playing("Lead", Sound::Synth);
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
    let fill = project.add_clip(fill);
    set_clip_length(&mut project, fill, TWO_BARS);
    let riff = project.add_clip(Clip::midi(EIGHT_BARS, vec![quarter_note(C4, 0), quarter_note(C4, BAR_5)]).named("Riff"));
    project.place_clip(bass, fill, BAR_5);
    project.place_clip(lead, riff, 0);
    Band { session: Session::new(project), bass, lead, drums, vox, fill, riff }
}

fn band() -> Band {
    band_with_fill(fill_of(quarter_note(G4, HIDDEN_PAST_ITS_END)))
}

fn band_whose_fill_is_all_kit_pads() -> Band {
    band_with_fill(fill_of(kick(HIDDEN_PAST_ITS_END)))
}

fn move_to(band: &mut Band, to: fn(&Band) -> TrackId, start_tick: u64) -> Result<(), String> {
    band.session
        .edit(vec![Command::MoveClip { clip: band.fill, start_tick, to_track: Some(to(band)) }])
        .map(|notes| assert_eq!(notes, vec![], "a move reports no notes to select"))
        .map_err(|refusal| refusal.to_string())
}

fn claude_moves(band: &mut Band, to_bar: u32, to_track: &str) -> Result<String, String> {
    band.session
        .change_clip(ClipChange::Move { track: "Bass", bar: 5, to_bar, to_track: Some(to_track) })
        .map(|made| made.changes.join("\n"))
        .map_err(|refusal| refusal.to_string())
}

fn the_riffs_part_after(p: &Project, lead: TrackId) -> ClipId {
    placed(p, lead)[2].0
}

#[test]
fn a_clip_moved_to_another_track_cuts_what_lies_there_and_leaves_its_own_track() {
    let mut band = band();

    move_to(&mut band, |b| b.lead, BAR_5).unwrap();

    let p = band.session.project();
    assert_eq!(placed(p, band.bass), vec![]);
    let after = the_riffs_part_after(p, band.lead);
    assert_eq!(placed(p, band.lead), vec![(band.riff, 0, BAR_5), (band.fill, BAR_5, TWO_BARS), (after, BAR_7, BAR_3)]);
    assert_eq!(band.session.done_step_ids().len(), 1);
}

#[test]
fn moving_a_clip_to_another_track_then_undoing_restores_both_tracks_exactly_and_redo_moves_it_again() {
    let mut band = band();
    let before = band.session.project().clone();
    move_to(&mut band, |b| b.lead, BAR_5).unwrap();
    let moved = band.session.project().clone();

    band.session.undo().unwrap();

    assert_as_before_but_the_id_counter(band.session.project(), &before);

    band.session.redo().unwrap();

    assert_eq!(band.session.project(), &moved);
}

#[test]
fn a_clip_moved_to_another_track_keeps_its_notes_and_plays_them_there() {
    let mut band = band();
    let before = heard_from(band.session.project(), band.fill);

    move_to(&mut band, |b| b.lead, BAR_9).unwrap();

    let p = band.session.project();
    let shifted: Vec<_> = before.iter().map(|(r, tick)| (*r, tick - BAR_5 + BAR_9)).collect();
    assert_eq!(heard_from(p, band.fill), shifted);
    assert!(p.timeline_notes().iter().filter(|n| n.id.clip == band.fill).all(|n| n.track == band.lead));
    assert_eq!(p.clip(band.fill).expect("the clip is there").notes().len(), 3, "the hidden note goes with it");
}

#[test]
fn a_pitched_clip_with_a_hidden_note_that_is_not_a_kit_pad_is_refused_on_a_drum_track_and_changes_nothing() {
    let mut band = band();
    let before = band.session.project().clone();

    let refusal = move_to(&mut band, |b| b.drums, BAR_5).unwrap_err();

    assert!(
        refusal.starts_with("the clip \"Fill\" holds notes that are not among the drum kit's pads, counting those hidden past its end, so it cannot go on the drum track \"Drums\""),
        "{refusal}"
    );
    assert_eq!(band.session.project(), &before);
    assert_eq!(band.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn a_clip_of_kit_pads_alone_moves_onto_a_drum_track_and_the_saved_file_opens_again() {
    let mut band = band_whose_fill_is_all_kit_pads();

    move_to(&mut band, |b| b.drums, BAR_5).unwrap();

    let p = band.session.project();
    assert_eq!(placed(p, band.drums), vec![(band.fill, BAR_5, TWO_BARS)]);
    let reopened = Project::from_file_text(&p.to_file_text()).expect("the saved file opens again");
    assert_eq!(reopened.tracks(), p.tracks());
}

#[test]
fn a_clip_of_notes_is_refused_on_an_audio_track() {
    let mut band = band();
    let before = band.session.project().clone();

    assert_eq!(
        move_to(&mut band, |b| b.vox, BAR_5),
        Err("the clip \"Fill\" holds notes, and \"Vox\" is an audio track, which holds audio alone; put it on a track that plays notes".to_string())
    );
    assert_eq!(band.session.project(), &before);
}

#[test]
fn a_move_to_its_own_track_by_name_is_a_move_along_it() {
    let mut band = band();

    move_to(&mut band, |b| b.bass, BAR_9).unwrap();

    assert_eq!(placed(band.session.project(), band.bass), vec![(band.fill, BAR_9, TWO_BARS)]);
}

#[test]
fn the_gate_asks_before_a_move_to_another_track_with_a_proposal_open() {
    let mut band = band();
    open_proposal_on(&mut band.session, "Lead", 3);

    assert!(band.session.would_set_aside(&HandStep::Edit(vec![Command::MoveClip { clip: band.fill, start_tick: BAR_5, to_track: Some(band.lead) }])));
}

#[test]
fn claudes_move_to_another_track_at_the_same_bars_names_both_tracks_and_the_bars_and_says_what_it_cut() {
    let mut band = band();
    let before = band.session.project().clone();

    let made = band.session.change_clip(ClipChange::Move { track: "Bass", bar: 6, to_bar: 5, to_track: Some("Lead") }).unwrap();

    assert_eq!(made.changes[0], "Moved \"Fill\" from \"Bass\" to \"Lead\", bars 5 to 6");
    assert_eq!(made.changes.len(), 2, "and a line for the clip it splits: {:?}", made.changes);
    assert_eq!(placed(band.session.project(), band.lead)[1], (band.fill, BAR_5, TWO_BARS));
    assert_eq!(band.session.undo_step(made.step), Ok(true));
    assert_as_before_but_the_id_counter(band.session.project(), &before);
}

#[test]
fn claudes_move_to_another_track_and_other_bars_names_the_bars_on_each() {
    let mut band = band_whose_fill_is_all_kit_pads();

    assert_eq!(claude_moves(&mut band, 9, "Drums"), Ok("Moved \"Fill\" from \"Bass\", bars 5 to 6, to \"Drums\", bars 9 to 10".to_string()));
}

#[test]
fn claudes_move_to_its_own_bars_on_another_track_is_not_refused_as_already_starting_there() {
    let mut band = band_whose_fill_is_all_kit_pads();

    assert_eq!(claude_moves(&mut band, 5, "Drums"), Ok("Moved \"Fill\" from \"Bass\" to \"Drums\", bars 5 to 6".to_string()));
}

#[test]
fn claudes_move_naming_its_own_track_is_a_move_along_it() {
    let mut band = band();

    assert_eq!(claude_moves(&mut band, 5, "Bass"), Err("nothing was changed: the clip \"Fill\" on \"Bass\" already starts at bar 5".to_string()));
    assert_eq!(claude_moves(&mut band, 9, "Bass"), Ok("Moved \"Fill\" on \"Bass\" from bars 5 to 6 to bars 9 to 10".to_string()));
}

#[test]
fn claudes_move_says_why_it_is_refused_on_a_drum_track_an_audio_track_or_a_track_not_there() {
    let mut band = band();

    let on_the_kit = claude_moves(&mut band, 5, "Drums").unwrap_err();
    assert!(on_the_kit.starts_with("nothing was changed: the clip \"Fill\" holds notes that are not among the drum kit's pads"), "{on_the_kit}");
    assert!(on_the_kit.contains("kick"), "it lists the pads: {on_the_kit}");
    assert_eq!(
        claude_moves(&mut band, 5, "Vox"),
        Err("nothing was changed: the clip \"Fill\" holds notes, and \"Vox\" is an audio track, which holds audio alone; put it on a track that plays notes".to_string())
    );
    let not_there = claude_moves(&mut band, 5, "Strings").unwrap_err();
    assert!(not_there.starts_with("nothing was changed: there is no track named \"Strings\""), "{not_there}");
    assert_eq!(band.session.done_step_ids(), Vec::<u64>::new());
}
