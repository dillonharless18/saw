use crate::common;

use common::{assert_as_before_but_the_id_counter, four_four_bars_long, heard_from, open_proposal_on, placed, quarter_note, set_clip_length, BAR, C4, G4, QUARTER};
use saw_core::{Clip, ClipChange, ClipId, Command, HandStep, NoteRef, Pad, Project, Session, Sound, TrackId, TrackKind};

const BARS: u32 = 16;
const TWO_BARS: u64 = 2 * BAR;
const EIGHT_BARS: u64 = 8 * BAR;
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

fn copy_to(band: &mut Band, to: fn(&Band) -> TrackId, start_tick: u64) -> Result<(), String> {
    band.session
        .edit(vec![Command::DuplicateClip { clip: band.fill, start_tick, to_track: Some(to(band)) }])
        .map(|notes| assert_eq!(notes, vec![], "a copy reports no notes to select"))
        .map_err(|refusal| refusal.to_string())
}

fn claude_copies(band: &mut Band, to_bar: Option<u32>, to_track: &str) -> Result<String, String> {
    band.session
        .change_clip(ClipChange::Duplicate { track: "Bass", bar: 5, to_bar, to_track: Some(to_track) })
        .map(|made| made.changes.join("\n"))
        .map_err(|refusal| refusal.to_string())
}

fn the_copy_on(p: &Project, track: TrackId, start_tick: u64) -> ClipId {
    placed(p, track).iter().find(|(_, start, _)| *start == start_tick).expect("the copy is placed there").0
}

fn notes_of(p: &Project, clip: ClipId) -> Vec<(u8, u64, u64)> {
    p.clip(clip).expect("the clip is in the list").notes().iter().map(|(_, note)| (note.pitch, note.start_tick, note.duration_ticks)).collect()
}

#[test]
fn a_clip_copied_to_another_track_lands_on_the_same_bars_there_cutting_what_lies_there_and_stays_on_its_own() {
    let mut band = band();

    copy_to(&mut band, |b| b.lead, BAR_5).unwrap();

    let p = band.session.project();
    assert_eq!(placed(p, band.bass), vec![(band.fill, BAR_5, TWO_BARS)]);
    let lead = placed(p, band.lead);
    let copy = lead[1].0;
    assert_ne!(copy, band.fill);
    assert_eq!(lead, vec![(band.riff, 0, BAR_5), (copy, BAR_5, TWO_BARS), (lead[2].0, BAR_7, TWO_BARS)]);
    assert_eq!(p.clip(copy).unwrap().name(), "Fill");
    assert_eq!(notes_of(p, copy), notes_of(p, band.fill), "the hidden note is copied too");
    assert!(p.timeline_notes().iter().filter(|n| n.id.clip == copy).all(|n| n.track == band.lead));
    assert_eq!(band.session.done_step_ids().len(), 1);
}

#[test]
fn copying_a_clip_to_another_track_then_undoing_restores_both_tracks_exactly_and_redo_copies_it_again() {
    let mut band = band();
    let before = band.session.project().clone();
    copy_to(&mut band, |b| b.lead, BAR_5).unwrap();
    let copied = band.session.project().clone();

    band.session.undo().unwrap();

    assert_as_before_but_the_id_counter(band.session.project(), &before);

    band.session.redo().unwrap();

    assert_eq!(band.session.project(), &copied);
}

#[test]
fn editing_the_copy_on_another_track_leaves_the_original_unchanged() {
    let mut band = band();
    copy_to(&mut band, |b| b.lead, BAR_9).unwrap();
    let original_before = notes_of(band.session.project(), band.fill);
    let copy = the_copy_on(band.session.project(), band.lead, BAR_9);
    let copied: Vec<NoteRef> = heard_from(band.session.project(), copy).iter().map(|(note, _)| *note).collect();

    band.session.edit(vec![Command::MoveNotes { notes: copied.clone(), delta_ticks: QUARTER as i64, delta_pitch: 2 }]).unwrap();
    band.session.edit(vec![Command::DeleteNotes { notes: vec![copied[0]] }]).unwrap();
    band.session.edit(vec![Command::RenameClip { clip: copy, name: "Fill 2".into() }]).unwrap();

    let p = band.session.project();
    assert_eq!(notes_of(p, copy).len(), original_before.len() - 1, "the copy was edited");
    assert_ne!(notes_of(p, copy), original_before[1..].to_vec());
    assert_eq!(notes_of(p, band.fill), original_before);
    assert_eq!(p.clip(band.fill).unwrap().name(), "Fill");
    assert_eq!(placed(p, band.bass), vec![(band.fill, BAR_5, TWO_BARS)]);
}

#[test]
fn a_pitched_clip_with_a_hidden_note_that_is_not_a_kit_pad_is_refused_as_a_copy_on_a_drum_track_and_changes_nothing() {
    let mut band = band();
    let before = band.session.project().clone();

    let refusal = copy_to(&mut band, |b| b.drums, BAR_5).unwrap_err();

    assert!(refusal.starts_with("the clip \"Fill\" holds notes that are not among the drum kit's pads"), "{refusal}");
    assert_eq!(band.session.project(), &before);
    assert_eq!(band.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn a_copy_of_kit_pads_alone_lands_on_a_drum_track_and_the_saved_file_opens_again() {
    let mut band = band_whose_fill_is_all_kit_pads();

    copy_to(&mut band, |b| b.drums, BAR_5).unwrap();

    let p = band.session.project();
    let copy = the_copy_on(p, band.drums, BAR_5);
    assert_eq!(placed(p, band.drums), vec![(copy, BAR_5, TWO_BARS)]);
    let reopened = Project::from_file_text(&p.to_file_text()).expect("the saved file opens again");
    assert_eq!(reopened.tracks(), p.tracks());
}

#[test]
fn a_copy_of_a_clip_of_notes_is_refused_on_an_audio_track() {
    let mut band = band();
    let before = band.session.project().clone();

    let refusal = copy_to(&mut band, |b| b.vox, BAR_5).unwrap_err();

    assert!(refusal.starts_with("the clip \"Fill\" holds notes, and \"Vox\" is an audio track"), "{refusal}");
    assert_eq!(band.session.project(), &before);
}

#[test]
fn a_copy_to_its_own_track_by_name_is_a_copy_along_it() {
    let mut band = band();

    copy_to(&mut band, |b| b.bass, BAR_9).unwrap();

    let p = band.session.project();
    let copy = the_copy_on(p, band.bass, BAR_9);
    assert_eq!(placed(p, band.bass), vec![(band.fill, BAR_5, TWO_BARS), (copy, BAR_9, TWO_BARS)]);
}

#[test]
fn the_gate_asks_before_a_copy_to_another_track_with_a_proposal_open() {
    let mut band = band();
    open_proposal_on(&mut band.session, "Lead", 3);

    assert!(band.session.would_set_aside(&HandStep::Edit(vec![Command::DuplicateClip { clip: band.fill, start_tick: BAR_5, to_track: Some(band.lead) }])));
}

#[test]
fn claudes_copy_to_another_track_with_no_bar_lands_on_the_same_bars_names_the_track_says_what_it_cut_and_undoes() {
    let mut band = band();
    let before = band.session.project().clone();

    let made = band.session.change_clip(ClipChange::Duplicate { track: "Bass", bar: 6, to_bar: None, to_track: Some("Lead") }).unwrap();

    assert_eq!(made.changes[0], "Copied \"Fill\" to \"Lead\", bars 5 to 6");
    assert_eq!(made.changes.len(), 2, "and a line for the clip it splits: {:?}", made.changes);
    assert!(made.changes[1].contains("\"Riff\""), "the cut line names the clip it splits: {}", made.changes[1]);
    let p = band.session.project();
    assert_eq!(placed(p, band.lead)[1].1, BAR_5);
    assert_eq!(placed(p, band.bass), vec![(band.fill, BAR_5, TWO_BARS)]);
    assert_eq!(band.session.undo_step(made.step), Ok(true));
    assert_as_before_but_the_id_counter(band.session.project(), &before);
}

#[test]
fn claudes_copy_to_another_track_and_another_bar_lands_there() {
    let mut band = band_whose_fill_is_all_kit_pads();

    assert_eq!(claude_copies(&mut band, Some(9), "Drums"), Ok("Copied \"Fill\" to \"Drums\", bars 9 to 10".to_string()));
    assert_eq!(placed(band.session.project(), band.drums)[0].1, BAR_9);
}

#[test]
fn claudes_copy_to_its_own_first_bar_on_another_track_is_not_refused_as_a_copy_on_itself() {
    let mut band = band_whose_fill_is_all_kit_pads();

    assert_eq!(claude_copies(&mut band, Some(5), "Drums"), Ok("Copied \"Fill\" to \"Drums\", bars 5 to 6".to_string()));
}

#[test]
fn claudes_copy_naming_its_own_track_is_a_duplicate_along_it() {
    let mut band = band();

    let on_itself = claude_copies(&mut band, Some(5), "Bass").unwrap_err();
    assert!(on_itself.starts_with("nothing was changed"), "{on_itself}");
    assert_eq!(claude_copies(&mut band, None, "Bass"), Ok("Duplicated \"Fill\" on \"Bass\" to bars 7 to 8".to_string()));
}

#[test]
fn claudes_copy_says_why_it_is_refused_on_a_drum_track_an_audio_track_or_a_track_not_there() {
    let mut band = band();

    let on_the_kit = claude_copies(&mut band, None, "Drums").unwrap_err();
    assert!(on_the_kit.starts_with("nothing was changed: the clip \"Fill\" holds notes that are not among the drum kit's pads"), "{on_the_kit}");
    let on_audio = claude_copies(&mut band, None, "Vox").unwrap_err();
    assert!(on_audio.starts_with("nothing was changed: the clip \"Fill\" holds notes, and \"Vox\" is an audio track"), "{on_audio}");
    let not_there = claude_copies(&mut band, None, "Strings").unwrap_err();
    assert!(not_there.starts_with("nothing was changed: there is no track named \"Strings\""), "{not_there}");
    assert_eq!(band.session.done_step_ids(), Vec::<u64>::new());
}
