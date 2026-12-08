use crate::common;

use common::{four_four, BAR, C4, QUARTER};
use saw_core::{Clip, ClipChange, ClipId, Command, HandStep, Note, NotesWrite, Project, Session, TrackId, MAX_CLIP_NAME_CHARS};

const BARS: u32 = 8;
const BAR_5: u64 = 4 * BAR;

struct Bass {
    session: Session,
    track: TrackId,
    verse: ClipId,
    fill: ClipId,
}

fn bass_in_two_clips() -> Bass {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Bass");
    let verse = project.add_clip(Clip::midi(4 * BAR, vec![Note::new(C4, 0, QUARTER, 100)]).named("Bass"));
    let fill = project.add_clip(Clip::midi(4 * BAR, vec![Note::new(C4, QUARTER, QUARTER, 100)]).named("Bass"));
    project.place_clip(track, verse, 0);
    project.place_clip(track, fill, BAR_5);
    Bass { session: Session::new(project), track, verse, fill }
}

fn name_of(bass: &Bass, clip: ClipId) -> &str {
    bass.session.project().clip(clip).expect("the clip is there").name()
}

fn rename(session: &mut Session, clip: ClipId, name: &str) -> Result<(), String> {
    session
        .edit(vec![Command::RenameClip { clip, name: name.to_string() }])
        .map(|notes| assert_eq!(notes, vec![], "a rename touches no notes"))
        .map_err(|refusal| refusal.to_string())
}

fn open_proposal(bass: &mut Bass) -> saw_core::Proposal {
    bass.session.write_notes(NotesWrite::new("Bass", 3, 3, "3.1.000 C3 1/4 v100")).unwrap().clone()
}

#[test]
fn a_rename_by_hand_names_the_clip_and_is_one_step() {
    let mut bass = bass_in_two_clips();

    rename(&mut bass.session, bass.fill, "Fill").unwrap();

    assert_eq!(name_of(&bass, bass.fill), "Fill");
    assert_eq!(name_of(&bass, bass.verse), "Bass");
    assert_eq!(bass.session.done_step_ids().len(), 1);
}

#[test]
fn undo_gives_the_clip_its_old_name_back_and_redo_the_new_one() {
    let mut bass = bass_in_two_clips();
    let before = bass.session.project().clone();
    rename(&mut bass.session, bass.fill, "Fill").unwrap();

    bass.session.undo().unwrap();

    assert_eq!(bass.session.project(), &before);
    assert_eq!(name_of(&bass, bass.fill), "Bass");

    bass.session.redo().unwrap();

    assert_eq!(name_of(&bass, bass.fill), "Fill");
}

#[test]
fn undo_puts_back_a_name_the_rename_would_not_take_exactly_as_it_was() {
    for old in [Clip::midi(BAR, vec![]), Clip::midi(BAR, vec![]).named(" Verse ")] {
        let mut project = four_four();
        let track = project.add_track("Bass");
        let clip = project.add_clip(old);
        project.place_clip(track, clip, 0);
        let before = project.clone();
        let mut session = Session::new(project);
        rename(&mut session, clip, "Fill").unwrap();

        session.undo().unwrap();
        assert_eq!(session.project(), &before);

        session.redo().unwrap();
        assert_eq!(session.project().clip(clip).map(Clip::name), Some("Fill"));
    }
}

#[test]
fn renaming_a_clip_to_the_name_it_has_is_no_step() {
    let mut bass = bass_in_two_clips();

    rename(&mut bass.session, bass.fill, "Bass").unwrap();
    rename(&mut bass.session, bass.fill, "  Bass ").unwrap();

    assert_eq!(bass.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn a_name_is_kept_without_the_spaces_around_it_and_capped() {
    let mut bass = bass_in_two_clips();

    rename(&mut bass.session, bass.fill, "  Fill  ").unwrap();
    assert_eq!(name_of(&bass, bass.fill), "Fill");

    rename(&mut bass.session, bass.fill, &"x".repeat(MAX_CLIP_NAME_CHARS + 10)).unwrap();
    assert_eq!(name_of(&bass, bass.fill), "x".repeat(MAX_CLIP_NAME_CHARS));
}

#[test]
fn a_blank_name_is_refused_and_changes_nothing() {
    let mut bass = bass_in_two_clips();

    assert_eq!(rename(&mut bass.session, bass.fill, "   "), Err("a clip needs a name".to_string()));
    assert_eq!(name_of(&bass, bass.fill), "Bass");
    assert_eq!(bass.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn renaming_a_clip_that_is_not_there_is_refused() {
    let mut bass = bass_in_two_clips();

    assert_eq!(rename(&mut bass.session, ClipId(999), "Fill"), Err("there is no clip 999".to_string()));
}

#[test]
fn a_rename_by_hand_keeps_an_open_proposal_open_and_so_do_its_undo_and_redo() {
    let mut bass = bass_in_two_clips();
    let open = open_proposal(&mut bass);

    rename(&mut bass.session, bass.verse, "Verse").unwrap();
    assert_eq!(bass.session.proposal(), Some(&open));

    bass.session.undo().unwrap();
    assert_eq!(bass.session.proposal(), Some(&open));

    bass.session.redo().unwrap();
    assert_eq!(bass.session.proposal(), Some(&open));
    assert!(bass.session.set_aside().is_empty());
}

#[test]
fn the_gate_does_not_ask_before_a_rename_by_hand_or_its_undo_and_redo_with_a_proposal_open() {
    let mut bass = bass_in_two_clips();
    open_proposal(&mut bass);
    let renaming = Command::RenameClip { clip: bass.verse, name: "Verse".to_string() };

    assert!(!bass.session.would_set_aside(&HandStep::Edit(vec![renaming])));
    rename(&mut bass.session, bass.verse, "Verse").unwrap();
    assert!(!bass.session.would_set_aside(&HandStep::Undo));
    bass.session.undo().unwrap();
    assert!(!bass.session.would_set_aside(&HandStep::Redo));
}

#[test]
fn a_renamed_clip_saves_and_opens_again_with_its_name() {
    let mut bass = bass_in_two_clips();
    rename(&mut bass.session, bass.fill, "Fill").unwrap();

    let reopened = Project::from_file_text(&bass.session.project().to_file_text()).expect("a renamed project is a sound file");

    assert_eq!(reopened.clip(bass.fill).map(Clip::name), Some("Fill"));
}

fn change_clip(bass: &mut Bass, track: &str, bar: u32, name: &str) -> Result<String, String> {
    bass.session
        .change_clip(ClipChange::Rename { track, bar, name })
        .map(|made| made.changes.join("; "))
        .map_err(|refusal| refusal.to_string())
}

#[test]
fn claude_renames_the_clip_a_track_plays_in_a_bar_and_the_card_names_its_bars() {
    let mut bass = bass_in_two_clips();

    let made = bass.session.change_clip(ClipChange::Rename { track: "Bass", bar: 6, name: "Fill" }).unwrap();

    assert_eq!(made.changes, vec!["Renamed the clip at bars 5 to 8 of \"Bass\" to \"Fill\"".to_string()]);
    assert_eq!(bass.session.done_step_ids(), vec![made.step]);
    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(name_of(&bass, bass.fill), "Fill");
    assert_eq!(name_of(&bass, bass.verse), "Bass");
}

#[test]
fn claudes_card_for_a_one_bar_clip_names_its_bar_and_the_name_as_kept() {
    let mut project = four_four();
    let track = project.add_track("Keys");
    let clip = project.add_clip(Clip::midi(BAR, vec![]).named("Keys"));
    project.place_clip(track, clip, 2 * BAR);
    let mut keys = Bass { session: Session::new(project), track, verse: clip, fill: clip };

    assert_eq!(change_clip(&mut keys, "Keys", 3, "  Stab "), Ok("Renamed the clip at bar 3 of \"Keys\" to \"Stab\"".to_string()));
}

#[test]
fn claudes_rename_is_one_step_the_cards_undo_takes_back() {
    let mut bass = bass_in_two_clips();
    let before = bass.session.project().clone();
    let made = bass.session.change_clip(ClipChange::Rename { track: "Bass", bar: 1, name: "Verse" }).unwrap();

    assert_eq!(bass.session.undo_step(made.step), Ok(true));

    assert_eq!(bass.session.project(), &before);
}

#[test]
fn claudes_rename_keeps_an_open_proposal_open() {
    let mut bass = bass_in_two_clips();
    let open = open_proposal(&mut bass);

    let made = bass.session.change_clip(ClipChange::Rename { track: "Bass", bar: 3, name: "Verse" }).unwrap();

    assert_eq!(made.proposal_set_aside, None);
    assert_eq!(bass.session.proposal(), Some(&open));
    assert!(bass.session.set_aside().is_empty());
}

#[test]
fn claude_is_refused_a_rename_to_the_name_the_clip_has_in_words_and_no_step_is_made() {
    let mut bass = bass_in_two_clips();

    assert_eq!(
        change_clip(&mut bass, "Bass", 5, " Bass "),
        Err("nothing was changed: the clip at bars 5 to 8 of \"Bass\" is already named \"Bass\"".to_string())
    );
    assert_eq!(bass.session.done_step_ids(), Vec::<u64>::new());
}

#[test]
fn claude_is_refused_a_blank_name() {
    let mut bass = bass_in_two_clips();

    assert_eq!(change_clip(&mut bass, "Bass", 5, " "), Err("nothing was changed: a clip needs a name".to_string()));
}

#[test]
fn claude_is_refused_a_rename_where_the_track_has_no_clip_in_clip_ats_words() {
    let mut project = four_four();
    project.apply(Command::SetLength { bars: BARS }).expect("an empty project can be lengthened");
    let track = project.add_track("Bass");
    let clip = project.add_clip(Clip::midi(4 * BAR, vec![]).named("Bass"));
    project.place_clip(track, clip, 0);
    let mut bass = Bass { session: Session::new(project), track, verse: clip, fill: clip };

    assert_eq!(
        change_clip(&mut bass, "Bass", 6, "Fill"),
        Err("nothing was changed: \"Bass\" has no clip at bars 5 to 8. Its clip is bars 1 to 4.".to_string())
    );
    assert_eq!(bass.track, track);
}

#[test]
fn claude_is_refused_a_rename_on_a_track_that_is_not_there_or_at_bar_0() {
    let mut bass = bass_in_two_clips();

    assert_eq!(
        change_clip(&mut bass, "Drums", 1, "Fill"),
        Err("nothing was changed: there is no track named \"Drums\". The tracks are: \"Bass\".".to_string())
    );
    assert_eq!(change_clip(&mut bass, "Bass", 0, "Fill"), Err("nothing was changed: bars count from 1, so there is no bar 0".to_string()));
}

const ODD_TRACK: &str = "Lead \"x\"\n<y>";
const ODD_TRACK_QUOTED: &str = r#""Lead \"x\"\n\u003cy\u003e""#;
const ODD_NAME: &str = "Riff \"r\"\n<z>";
const ODD_NAME_QUOTED: &str = r#""Riff \"r\"\n\u003cz\u003e""#;

#[test]
fn the_rename_card_and_refusal_hold_the_names_as_escaped_strings() {
    let mut project = four_four();
    let track = project.add_track(ODD_TRACK);
    let clip = project.add_clip(Clip::midi(BAR, vec![]).named("Lead"));
    project.place_clip(track, clip, 0);
    let mut odd = Bass { session: Session::new(project), track, verse: clip, fill: clip };

    let card = change_clip(&mut odd, ODD_TRACK, 1, ODD_NAME).unwrap();
    assert_eq!(card, format!("Renamed the clip at bar 1 of {ODD_TRACK_QUOTED} to {ODD_NAME_QUOTED}"));

    let refused = change_clip(&mut odd, ODD_TRACK, 1, ODD_NAME).unwrap_err();
    assert_eq!(refused, format!("nothing was changed: the clip at bar 1 of {ODD_TRACK_QUOTED} is already named {ODD_NAME_QUOTED}"));
}
