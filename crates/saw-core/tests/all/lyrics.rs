use crate::common;

use std::fs;
use std::time::{Duration, SystemTime};

use common::{BAR, C4, E4, FIXTURE_CLIP_START, G4, QUARTER, a_note_not_in_the_clip_of, project_with, refs_of, saved_json};
use saw_core::{BarsCopy, Command, CommandError, Lyric, Note, NoteRef, NotesWrite, Project, Session, Transform, TransformTarget, TrackId};

const BAR_3: u64 = FIXTURE_CLIP_START;
const BAR_4: u64 = BAR_3 + BAR;
const AT: Duration = Duration::from_secs(1_764_590_400);

fn sung(text: &str) -> Lyric {
    Lyric::new(text).expect("a short lyric")
}

fn twinkle_in_bar_3() -> (Session, TrackId) {
    let (project, track) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100).sung(sung("twin")),
        Note::new(E4, QUARTER, QUARTER, 100).sung(sung("kle")),
        Note::new(G4, 2 * QUARTER, QUARTER, 100),
    ]);
    (Session::new(project), track)
}

fn lyrics(p: &Project) -> Vec<(u8, u64, String)> {
    p.timeline_notes().iter().map(|n| (n.pitch, n.start_tick, n.lyric.to_string())).collect()
}

fn words(p: &Project) -> Vec<String> {
    p.timeline_notes().iter().map(|n| n.lyric.to_string()).collect()
}

fn set(s: &mut Session, notes: Vec<(NoteRef, Lyric)>) -> Result<Vec<NoteRef>, String> {
    s.edit(vec![Command::SetLyrics { notes }]).map_err(|refusal| refusal.to_string())
}

#[test]
fn a_lyric_is_set_changed_and_cleared_on_the_notes_given() {
    let (mut s, _) = twinkle_in_bar_3();
    let [twin, kle, little] = refs_of(s.project());

    let touched = set(&mut s, vec![(little, sung("lit")), (kle, sung("kling")), (twin, Lyric::NONE)]).unwrap();

    assert_eq!(touched, vec![little, kle, twin]);
    assert_eq!(words(s.project()), ["", "kling", "lit"]);
}

#[test]
fn undo_puts_each_lyric_back_as_it_was_and_redo_sets_them_again() {
    let (mut s, _) = twinkle_in_bar_3();
    let [twin, kle, little] = refs_of(s.project());
    set(&mut s, vec![(twin, sung("star")), (kle, Lyric::NONE), (little, sung("lit"))]).unwrap();

    s.undo().unwrap();
    assert_eq!(words(s.project()), ["twin", "kle", ""]);

    s.redo().unwrap();
    assert_eq!(words(s.project()), ["star", "", "lit"]);
}

#[test]
fn a_note_listed_twice_ends_with_the_lyric_given_last_and_undoes_to_the_first() {
    let (mut s, _) = twinkle_in_bar_3();
    let [twin, _, _] = refs_of(s.project());

    set(&mut s, vec![(twin, sung("a")), (twin, sung("b"))]).unwrap();
    assert_eq!(words(s.project())[0], "b");

    s.undo().unwrap();
    assert_eq!(words(s.project())[0], "twin");
}

#[test]
fn a_lyric_for_a_note_that_is_not_there_changes_nothing() {
    let (mut s, _) = twinkle_in_bar_3();
    let [twin, _, _] = refs_of(s.project());
    let missing = a_note_not_in_the_clip_of(twin);

    let refused = s.project().clone().apply(Command::SetLyrics { notes: vec![(twin, sung("star")), (missing, sung("x"))] });

    assert_eq!(refused, Err(CommandError::UnknownNote(missing)));
    assert!(set(&mut s, vec![(twin, sung("star")), (missing, sung("x"))]).is_err());
    assert_eq!(words(s.project()), ["twin", "kle", ""]);
}

#[test]
fn setting_the_lyrics_a_note_already_has_is_no_step() {
    let (mut s, _) = twinkle_in_bar_3();
    let [twin, _, _] = refs_of(s.project());

    set(&mut s, vec![(twin, sung("twin"))]).unwrap();

    assert!(s.done_step_ids().is_empty());
}

#[test]
fn a_note_moved_resized_or_quantised_keeps_its_lyric() {
    let (mut s, _) = twinkle_in_bar_3();
    let [twin, kle, _] = refs_of(s.project());

    s.edit(vec![Command::MoveNotes { notes: vec![twin], delta_ticks: 5, delta_pitch: 2 }]).unwrap();
    s.edit(vec![Command::ResizeNotes { notes: vec![kle], delta_ticks: QUARTER as i64 }]).unwrap();
    s.edit(vec![Command::QuantiseNotes { notes: vec![twin], step_ticks: QUARTER }]).unwrap();

    assert_eq!(lyrics(s.project()), [(C4 + 2, BAR_3, "twin".into()), (E4, BAR_3 + QUARTER, "kle".into()), (G4, BAR_3 + 2 * QUARTER, String::new())]);
}

#[test]
fn a_deleted_note_comes_back_with_its_lyric_on_undo() {
    let (mut s, _) = twinkle_in_bar_3();
    let [twin, _, _] = refs_of(s.project());

    s.edit(vec![Command::DeleteNotes { notes: vec![twin] }]).unwrap();
    s.undo().unwrap();

    assert_eq!(words(s.project()), ["twin", "kle", ""]);
}

#[test]
fn a_note_added_with_a_lyric_is_sung_as_pasted_notes_are() {
    let (mut s, track) = twinkle_in_bar_3();

    s.edit(vec![Command::add_note(track, Note::new(C4, BAR_4, QUARTER, 90).sung(sung("star")))]).unwrap();

    assert_eq!(lyrics(s.project()).last(), Some(&(C4, BAR_4, "star".to_string())));
}

#[test]
fn a_split_leaves_each_note_its_lyric_on_either_side() {
    let (project, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100).sung(sung("up")), Note::new(E4, BAR, QUARTER, 100).sung(sung("a"))]);
    let mut s = Session::new(project);
    let clip = refs_of::<2>(s.project())[0].clip;

    s.edit(vec![Command::SplitClip { clip, bar: 4 }]).unwrap();

    let clips: Vec<_> = s.project().timeline_notes().iter().map(|n| n.id.clip).collect();
    assert_ne!(clips[0], clips[1], "the split put the notes in two clips");
    assert_eq!(words(s.project()), ["up", "a"]);
}

#[test]
fn a_duplicated_clip_sings_the_same_words() {
    let (mut s, _) = twinkle_in_bar_3();
    let clip = refs_of::<3>(s.project())[0].clip;
    let after_it = BAR_3 + 4 * BAR;

    s.edit(vec![Command::SetLength { bars: 12 }, Command::DuplicateClip { clip, start_tick: after_it, to_track: None }]).unwrap();

    assert_eq!(words(s.project()), ["twin", "kle", "", "twin", "kle", ""]);
}

#[test]
fn bars_copied_by_claude_carry_their_lyrics() {
    let (mut s, _) = twinkle_in_bar_3();
    let copy = BarsCopy { track: Some("Synth"), to_track: None, from_start_bar: 3, from_end_bar: 3, to_start_bar: 4, to_beat: 0, times: 1, variation: None, into: None, summary: "", on_top: false };

    let id = s.copy_bars(copy).unwrap().id;
    s.accept(id).unwrap();

    assert_eq!(words(s.project()), ["twin", "kle", "", "twin", "kle", ""]);
}

#[test]
fn notes_claude_transposes_keep_their_lyrics() {
    let (mut s, _) = twinkle_in_bar_3();
    let bar_3 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" };

    let id = s.transform_notes(bar_3, Transform::Transpose { semitones: 2 }).unwrap().id;
    s.accept(id).unwrap();

    assert_eq!(lyrics(s.project()), [(C4 + 2, BAR_3, "twin".into()), (E4 + 2, BAR_3 + QUARTER, "kle".into()), (G4 + 2, BAR_3 + 2 * QUARTER, String::new())]);
}

#[test]
fn claude_reads_each_notes_lyric_at_the_end_of_its_line() {
    let (s, _) = twinkle_in_bar_3();

    let read = s.project().read_region(3, 3).unwrap();

    assert!(read.contains("3.1.000 C4 1/4 v100 \"twin\"\n3.2.000 E4 1/4 v100 \"kle\"\n3.3.000 G4 1/4 v100\n"), "{read}");
}

const STAR_ON_C4_NONE_ON_E4_LIGHT_ON_G4: &str = "3.1.000 C4 1/4 v100 \"star\"\n3.2.000 E4 1/4 v100\n3.3.000 G4 1/4 v100 \"light\"";

#[test]
fn claude_sets_changes_and_clears_lyrics_in_a_proposal_whose_card_counts_them_as_other_words() {
    let (mut s, _) = twinkle_in_bar_3();

    let proposal = s.write_notes(NotesWrite::new("Synth", 3, 3, STAR_ON_C4_NONE_ON_E4_LIGHT_ON_G4)).unwrap();

    let part = &proposal.picked()[0];
    let proposed: Vec<String> = part.added.iter().map(|note| note.lyric.to_string()).collect();
    assert_eq!(proposed, ["star", "", "light"]);
    assert_eq!((part.changed.notes, common::kinds(part)), (3, vec![("words", 3)]));
    assert_eq!(words(s.project()), ["twin", "kle", ""], "nothing changes before Accept");
}

#[test]
fn accepting_claudes_lyrics_sets_them_and_one_undo_puts_the_old_ones_back() {
    let (mut s, _) = twinkle_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, STAR_ON_C4_NONE_ON_E4_LIGHT_ON_G4)).unwrap().id;

    s.accept(id).unwrap();
    assert_eq!(words(s.project()), ["star", "", "light"]);

    s.undo().unwrap();
    assert_eq!(words(s.project()), ["twin", "kle", ""]);
    s.redo().unwrap();
    assert_eq!(words(s.project()), ["star", "", "light"]);
}

#[test]
fn rejecting_claudes_lyrics_leaves_the_words_as_they_were() {
    let (mut s, _) = twinkle_in_bar_3();
    s.write_notes(NotesWrite::new("Synth", 3, 3, STAR_ON_C4_NONE_ON_E4_LIGHT_ON_G4)).unwrap();

    assert!(s.reject());

    assert_eq!(words(s.project()), ["twin", "kle", ""]);
}

#[test]
fn rejected_lyrics_come_back_and_accepting_them_then_sets_them() {
    let (mut s, _) = twinkle_in_bar_3();
    let id = s.write_notes(NotesWrite::new("Synth", 3, 3, STAR_ON_C4_NONE_ON_E4_LIGHT_ON_G4)).unwrap().id;
    s.reject();

    let back = s.bring_back(id).unwrap().id;
    s.accept(back).unwrap();

    assert_eq!(words(s.project()), ["star", "", "light"]);
}

#[test]
fn notes_claude_writes_again_with_their_lyrics_are_no_change() {
    let (mut s, _) = twinkle_in_bar_3();
    let as_they_are_but_a_softer_e4 = "3.1.000 C4 1/4 v100 \"twin\"\n3.2.000 E4 1/4 v90 \"kle\"\n3.3.000 G4 1/4 v100";

    let proposal = s.write_notes(NotesWrite::new("Synth", 3, 3, as_they_are_but_a_softer_e4)).unwrap();

    let part = &proposal.picked()[0];
    assert_eq!((part.changed.notes, common::kinds(part)), (2, vec![("new", 1), ("removed", 1)]));
    let id = proposal.id;
    s.accept(id).unwrap();
    assert_eq!(words(s.project()), ["twin", "kle", ""]);
}

#[test]
fn the_project_file_writes_a_lyric_only_on_a_sung_note_and_opens_it_again() {
    let (s, _) = twinkle_in_bar_3();
    let file = saved_json(s.project());

    let notes = file["clips"][0]["notes"].as_array().unwrap();
    assert_eq!(notes[0]["lyric"], "twin");
    assert_eq!(notes[1]["lyric"], "kle");
    assert!(notes[2].get("lyric").is_none(), "{}", notes[2]);
    let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();
    assert_eq!(lyrics(&reopened), lyrics(s.project()));
}

#[test]
fn a_project_file_with_a_lyric_saw_would_refuse_is_damaged() {
    let (s, _) = twinkle_in_bar_3();
    for (bad, why) in [("a".repeat(40), "at most 31 bytes"), ("a\nb".to_string(), "no tabs or line breaks")] {
        let mut file = saved_json(s.project());
        file["clips"][0]["notes"][0]["lyric"] = bad.clone().into();

        let refused = Project::from_file_text(&file.to_string()).unwrap_err().to_string();

        assert!(refused.starts_with("it is damaged: a note in clip "), "{refused}");
        assert!(refused.contains(why), "{refused}");
    }
}

#[test]
fn a_proposal_set_aside_keeps_its_lyrics_in_the_saved_chat() {
    let (mut s, _) = twinkle_in_bar_3();
    let bar_3 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" };
    s.transform_notes(bar_3, Transform::Transpose { semitones: 2 }).unwrap();
    s.reject();
    let kept = s.set_aside_to_save(SystemTime::UNIX_EPOCH + AT);
    let folder = std::env::temp_dir().join(format!("saw-lyrics-{}", std::process::id())).join("Song.saw");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();

    common::save_chat(&folder, &[], &kept).unwrap();
    let opened = common::open_chat_beside_no_drums(&folder).unwrap();

    assert_eq!(opened.set_aside, kept);
    let added = &opened.set_aside[0].proposal.variations[0].parts[0].added;
    assert_eq!(added.iter().map(|n| n.lyric.to_string()).collect::<Vec<_>>(), ["twin", "kle", ""]);
}
