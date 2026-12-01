mod common;

use common::{clip_ids_in_list_order, four_four, summary, BAR, C4, E4, G4, QUARTER};
use saw_core::{BarSpan, Clip, ClipChange, ClipId, Command, CommandError, Note, NoteId, NoteRef, NotesWrite, Project, Session, TrackId, WhySetAside};

const BARS: u32 = 16;
const BAR_9: u64 = 8 * BAR;
const IN_BAR_2: u64 = BAR + QUARTER;
const IN_BAR_8: u64 = 7 * BAR + 3 * QUARTER;
const IN_BAR_12: u64 = 11 * BAR;
const PAST_THE_CLIP: u64 = 16 * BAR + QUARTER;
const HELD_ACROSS_BAR_9: u64 = 2 * BAR;

struct Bass {
    session: Session,
    track: TrackId,
    clip: ClipId,
}

fn note(pitch: u8, start_tick: u64, duration_ticks: u64) -> Note {
    Note::new(pitch, start_tick, duration_ticks, 100)
}

fn held_note() -> Note {
    note(E4, IN_BAR_8, HELD_ACROSS_BAR_9)
}

fn bass_over(bars: u32, notes: Vec<Note>) -> Bass {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Bass");
    let clip = project.add_clip(Clip::midi(u64::from(bars) * BAR, notes).named("Bass"));
    project.place_clip(track, clip, 0);
    Bass { session: Session::new(project), track, clip }
}

fn sixteen_bars_of_bass() -> Bass {
    bass_over(
        BARS,
        vec![note(C4, IN_BAR_2, QUARTER), held_note(), note(G4, IN_BAR_12, QUARTER), note(C4, PAST_THE_CLIP, QUARTER)],
    )
}

fn split(bass: &mut Bass, bar: u32) -> Result<Vec<NoteRef>, String> {
    let clip = bass.clip;
    bass.session.edit(vec![Command::SplitClip { clip, bar }]).map_err(|refusal| refusal.to_string())
}

fn placed(p: &Project, track: TrackId) -> Vec<(ClipId, u64, u64)> {
    let track = p.tracks().iter().find(|t| t.id == track).expect("the track is there");
    p.clips_on(track).iter().map(|on| (on.placement.clip, on.placement.start_tick, on.clip.length_ticks)).collect()
}

fn notes_of(p: &Project, clip: ClipId) -> Vec<(NoteId, Note)> {
    p.clip(clip).expect("the clip is there").notes().to_vec()
}

fn second_part(p: &Project, track: TrackId) -> ClipId {
    placed(p, track)[1].0
}

#[test]
fn a_split_at_a_bar_line_makes_a_second_clip_from_there_with_the_same_name_and_the_notes_from_that_bar_on() {
    let mut bass = sixteen_bars_of_bass();
    let first = bass.clip;

    assert_eq!(split(&mut bass, 9), Ok(Vec::new()));

    let p = bass.session.project();
    let second = second_part(p, bass.track);
    assert_ne!(second, first);
    assert_eq!(placed(p, bass.track), vec![(first, 0, BAR_9), (second, BAR_9, BAR_9)]);
    assert_eq!(p.clip(second).unwrap().name(), "Bass");
    assert_eq!(
        notes_of(p, second),
        vec![(NoteId(1), note(G4, IN_BAR_12 - BAR_9, QUARTER)), (NoteId(2), note(C4, PAST_THE_CLIP - BAR_9, QUARTER))],
        "numbered afresh, moved back by the bars before the split, a note hidden past the clip's end still hidden"
    );
    assert_eq!(clip_ids_in_list_order(p), vec![first, second]);
}

#[test]
fn the_first_part_keeps_its_notes_under_their_ids_so_every_note_reference_still_holds() {
    let mut bass = sixteen_bars_of_bass();
    let before = notes_of(bass.session.project(), bass.clip);

    split(&mut bass, 9).unwrap();

    assert_eq!(notes_of(bass.session.project(), bass.clip), before[..2].to_vec());
}

#[test]
fn a_note_held_across_the_split_stays_in_the_first_part_with_its_stored_length() {
    let mut bass = sixteen_bars_of_bass();

    split(&mut bass, 9).unwrap();

    let first_part = notes_of(bass.session.project(), bass.clip);
    assert_eq!(first_part[1], (NoteId(2), held_note()));
}

#[test]
fn splitting_changes_nothing_that_is_heard() {
    let mut bass = sixteen_bars_of_bass();
    let heard = summary(bass.session.project());

    split(&mut bass, 9).unwrap();

    assert_eq!(summary(bass.session.project()), heard);
}

#[test]
fn one_undo_puts_the_clip_back_exactly_and_redo_gives_the_second_part_the_same_id() {
    let mut bass = sixteen_bars_of_bass();
    let before = bass.session.project().clone();
    split(&mut bass, 9).unwrap();
    let split_project = bass.session.project().clone();
    let second = second_part(&split_project, bass.track);

    bass.session.undo().unwrap();

    let p = bass.session.project();
    assert_eq!(p.tracks(), before.tracks());
    assert_eq!(p.clip(bass.clip), before.clip(bass.clip));
    assert_eq!(p.clip(second), None);
    assert_eq!(clip_ids_in_list_order(p), vec![bass.clip]);

    bass.session.redo().unwrap();

    assert_eq!(second_part(bass.session.project(), bass.track), second);
    assert_eq!(bass.session.project(), &split_project);
}

#[test]
fn a_clip_split_then_undone_takes_new_notes_under_ids_it_had_not_given_out() {
    let mut bass = sixteen_bars_of_bass();
    split(&mut bass, 9).unwrap();
    bass.session.undo().unwrap();

    let added = bass
        .session
        .edit(vec![Command::AddNote { track: bass.track, pitch: C4, start_tick: 0, duration_ticks: QUARTER, velocity: 90 }])
        .unwrap();

    assert_eq!(added, vec![NoteRef { clip: bass.clip, note: NoteId(5) }]);
}

#[test]
fn a_split_project_saves_and_opens_again_as_it_was() {
    let mut bass = sixteen_bars_of_bass();
    split(&mut bass, 9).unwrap();
    let p = bass.session.project();

    let reopened = Project::from_file_text(&p.to_file_text()).expect("a split project is a sound file");

    assert_eq!(placed(&reopened, bass.track), placed(p, bass.track));
    assert_eq!(summary(&reopened), summary(p));
}

#[test]
fn splitting_at_a_clips_first_bar_is_refused_naming_its_bars() {
    let mut bass = sixteen_bars_of_bass();

    assert_eq!(
        split(&mut bass, 1),
        Err("the clip \"Bass\" on \"Bass\" starts at bar 1, so it cannot be split there. Split it at a bar from 2 to 16.".to_string())
    );
}

#[test]
fn splitting_a_clip_at_a_bar_it_does_not_play_is_refused_naming_its_bars() {
    let mut bass = bass_over(8, vec![]);

    assert_eq!(
        split(&mut bass, 12),
        Err("bar 12 is not in the clip \"Bass\" on \"Bass\", which plays bars 1 to 8. Split it at a bar from 2 to 8.".to_string())
    );
}

#[test]
fn a_clip_one_bar_long_cannot_be_split() {
    let mut bass = bass_over(1, vec![]);

    assert_eq!(split(&mut bass, 1), Err("the clip \"Bass\" on \"Bass\" is one bar long (bar 1), so it cannot be split.".to_string()));
}

#[test]
fn a_refused_split_changes_nothing_and_makes_no_step() {
    let mut bass = sixteen_bars_of_bass();
    let before = bass.session.project().clone();

    split(&mut bass, 1).unwrap_err();

    assert_eq!(bass.session.project(), &before);
    assert_eq!(bass.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn splitting_a_clip_that_is_not_there_is_refused() {
    let mut bass = sixteen_bars_of_bass();
    bass.clip = ClipId(999);

    assert_eq!(split(&mut bass, 9), Err("there is no clip 999".to_string()));
}

#[test]
fn a_split_by_hand_sets_an_open_proposal_aside() {
    let mut bass = sixteen_bars_of_bass();
    let open = bass.session.write_notes(NotesWrite::new("Bass", 3, 3, "3.1.000 C3 1/4 v100")).unwrap().clone();

    split(&mut bass, 9).unwrap();

    assert_eq!(bass.session.proposal(), None);
    let newest = &bass.session.set_aside()[0];
    assert_eq!((&newest.proposal, newest.why), (&open, WhySetAside::HandEdit));
}

fn change_clip(bass: &mut Bass, track: &str, bar: u32) -> Result<String, String> {
    bass.session
        .change_clip(ClipChange::Split { track, bar })
        .map(|made| made.changes.join("; "))
        .map_err(|refusal| refusal.to_string())
}

#[test]
fn claude_splits_a_clip_picked_by_track_and_bar_and_the_card_says_what_became_of_it() {
    let mut bass = sixteen_bars_of_bass();

    let made = bass.session.change_clip(ClipChange::Split { track: "Bass", bar: 9 }).unwrap();

    assert_eq!(made.changes, vec!["Split \"Bass\" (bars 1 to 16) into bars 1 to 8 and 9 to 16".to_string()]);
    assert_eq!(bass.session.done_step_ids(), vec![made.step]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(placed(bass.session.project(), bass.track).len(), 2);
}

#[test]
fn claudes_split_is_one_step_the_cards_undo_takes_back() {
    let mut bass = sixteen_bars_of_bass();
    let before = bass.session.project().tracks().to_vec();
    let made = bass.session.change_clip(ClipChange::Split { track: "Bass", bar: 16 }).unwrap();

    assert_eq!(made.changes, vec!["Split \"Bass\" (bars 1 to 16) into bars 1 to 15 and bar 16".to_string()]);
    assert_eq!(bass.session.undo_step(made.step), Ok(true));
    assert_eq!(bass.session.project().tracks(), before.as_slice());
}

#[test]
fn claude_is_refused_a_split_at_a_clips_first_bar_naming_its_bars() {
    let mut bass = sixteen_bars_of_bass();

    assert_eq!(
        change_clip(&mut bass, "Bass", 1),
        Err("nothing was changed: the clip \"Bass\" on \"Bass\" starts at bar 1, so it cannot be split there. Split it at a bar from 2 to 16.".to_string())
    );
}

#[test]
fn claude_is_refused_a_split_where_the_track_has_no_clip_in_clip_ats_words() {
    let mut bass = bass_over(8, vec![]);

    assert_eq!(
        change_clip(&mut bass, "Bass", 12),
        Err("nothing was changed: \"Bass\" has no clip at bars 9 to 16. Its clip is bars 1 to 8.".to_string())
    );
}

#[test]
fn claude_is_refused_a_split_on_a_track_that_is_not_there() {
    let mut bass = sixteen_bars_of_bass();

    assert_eq!(
        change_clip(&mut bass, "Drums", 9),
        Err("nothing was changed: there is no track named \"Drums\". The tracks are: \"Bass\".".to_string())
    );
    assert_eq!(bass.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn claudes_split_sets_an_open_proposal_aside_as_a_clip_change() {
    let mut bass = sixteen_bars_of_bass();
    let open = bass.session.write_notes(NotesWrite::new("Bass", 3, 3, "3.1.000 C3 1/4 v100")).unwrap().clone();

    let made = bass.session.change_clip(ClipChange::Split { track: "Bass", bar: 9 }).unwrap();

    assert_eq!(made.proposal_set_aside, Some(open.id));
    let newest = &bass.session.set_aside()[0];
    assert_eq!((&newest.proposal, newest.why), (&open, WhySetAside::ClipChange));
}

#[test]
fn claude_is_refused_a_split_at_bar_0() {
    let mut bass = sixteen_bars_of_bass();

    assert_eq!(change_clip(&mut bass, "Bass", 0), Err("nothing was changed: bars count from 1, so there is no bar 0".to_string()));
}

const ODD_TRACK: &str = "Lead \"x\"\n<y>";
const ODD_TRACK_QUOTED: &str = r#""Lead \"x\"\n\u003cy\u003e""#;
const ODD_CLIP: &str = "Riff \"r\"\n<z>";
const ODD_CLIP_QUOTED: &str = r#""Riff \"r\"\n\u003cz\u003e""#;

fn an_odd_track_holding_an_odd_clip(bars: u32) -> Bass {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track(ODD_TRACK);
    let clip = project.add_clip(Clip::midi(u64::from(bars) * BAR, vec![]).named(ODD_CLIP));
    project.place_clip(track, clip, 0);
    Bass { session: Session::new(project), track, clip }
}

fn holds_both_names_only_as_escaped_strings(told: &str) {
    for quoted in [ODD_TRACK_QUOTED, ODD_CLIP_QUOTED] {
        assert!(told.contains(quoted), "{quoted} in {told}");
    }
    assert!(!told.contains(ODD_TRACK) && !told.contains(ODD_CLIP), "{told}");
    assert!(!told.contains('<') && !told.contains('>'), "{told}");
}

#[test]
fn the_split_card_holds_the_clips_name_as_one_escaped_string() {
    let mut odd = an_odd_track_holding_an_odd_clip(BARS);

    let card = change_clip(&mut odd, ODD_TRACK, 9).unwrap();

    assert_eq!(card, format!("Split {ODD_CLIP_QUOTED} (bars 1 to 16) into bars 1 to 8 and 9 to 16"));
}

#[test]
fn a_split_refused_at_a_clips_first_bar_or_in_a_one_bar_clip_names_the_clip_and_track_as_escaped_strings() {
    let mut odd = an_odd_track_holding_an_odd_clip(BARS);
    holds_both_names_only_as_escaped_strings(&change_clip(&mut odd, ODD_TRACK, 1).unwrap_err());

    let mut one_bar = an_odd_track_holding_an_odd_clip(1);
    holds_both_names_only_as_escaped_strings(&change_clip(&mut one_bar, ODD_TRACK, 1).unwrap_err());

    let plays = BarSpan { first: 3, last: 5 };
    let outside = CommandError::NotASplitPoint { clip: ODD_CLIP.to_string(), track: ODD_TRACK.to_string(), bar: 7, plays };
    holds_both_names_only_as_escaped_strings(&outside.to_string());
}

#[test]
fn a_split_refused_where_the_track_has_no_clip_names_the_track_as_one_escaped_string() {
    let mut odd = an_odd_track_holding_an_odd_clip(8);

    let refused = change_clip(&mut odd, ODD_TRACK, 12).unwrap_err();

    assert_eq!(refused, format!("nothing was changed: {ODD_TRACK_QUOTED} has no clip at bars 9 to 16. Its clip is bars 1 to 8."));
    let none = CommandError::NoClipAt { track: odd.track, name: ODD_TRACK.to_string(), gap: BarSpan { first: 1, last: 1 }, clips: vec![] };
    assert_eq!(none.to_string(), format!("{ODD_TRACK_QUOTED} has no clips."));
}

fn a_saved_bass_of_two_bars_among_many_clips(clips: u64) -> Bass {
    let mut project = four_four();
    let track = project.add_track("Bass");
    for n in 0..clips {
        let one_tick = project.add_clip(Clip::midi(1, Vec::new()));
        project.place_clip(track, one_tick, 2 * BAR + n);
    }
    let clip = project.add_clip(Clip::midi(2 * BAR, vec![note(C4, IN_BAR_2, QUARTER)]).named("Bass"));
    project.place_clip(track, clip, 0);
    let reopened = Project::from_file_text(&project.to_file_text()).expect("the project opens again");
    Bass { session: Session::new(reopened), track, clip }
}

fn placements_on(p: &Project, track: TrackId) -> usize {
    p.tracks().iter().find(|t| t.id == track).map_or(0, |t| t.placements.len())
}

#[test]
fn claudes_split_among_many_clips_is_made_undone_and_redone_without_stalling() {
    let clips = 100_000;
    let mut bass = a_saved_bass_of_two_bars_among_many_clips(clips);
    let before = bass.session.project().clone();

    let started = std::time::Instant::now();
    bass.session.change_clip(ClipChange::Split { track: "Bass", bar: 2 }).unwrap();
    let split_took = started.elapsed();
    let after_split = bass.session.project().clone();
    let started = std::time::Instant::now();
    bass.session.undo().unwrap();
    let undo_took = started.elapsed();
    let undone = bass.session.project().clone();
    let started = std::time::Instant::now();
    bass.session.redo().unwrap();
    let redo_took = started.elapsed();

    let budget = std::time::Duration::from_secs(5);
    assert!(split_took < budget && undo_took < budget && redo_took < budget, "split {split_took:?}, undo {undo_took:?}, redo {redo_took:?}");
    assert_eq!(placements_on(&after_split, bass.track), clips as usize + 2);
    assert_eq!(after_split.clip(bass.clip).map(|c| c.length_ticks), Some(BAR));
    assert_eq!(undone.tracks(), before.tracks());
    assert_eq!(undone.clip(bass.clip), before.clip(bass.clip));
    assert_eq!(clip_ids_in_list_order(&undone), clip_ids_in_list_order(&before));
    assert_eq!(bass.session.project(), &after_split);
}
