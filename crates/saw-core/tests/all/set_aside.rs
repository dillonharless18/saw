use crate::common;

use std::time::{Duration, SystemTime};

use common::{BAR, C4, E4, FIXTURE_CLIP_START, G4, QUARTER, add_sixteenth, four_four, ids_set_aside, labelled, project_with};
use saw_core::{
    BarsCopy, Clip, Command, Hearing, MAX_SET_ASIDE, MAX_SET_ASIDE_NOTES, Note, NotesWrite, Project, Proposal, ProjectSettings, Session, Takes, TrackChange, TrackId,
    Transform, TransformTarget, WhySetAside,
};

const BAR_3: u64 = FIXTURE_CLIP_START;
const BAR_4: u64 = BAR_3 + BAR;
const BAR_3_REWRITE: &str = "3.1.000 C4 1/8 v100\n3.2.000 E4 1/4 v100";
const BAR_4_REWRITE: &str = "4.1.000 G4 1/2 v90";

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_000_000 + seconds)
}

fn synth_with_c4_e4_in_bar_3_and_g4_in_bar_4() -> (Session, TrackId) {
    let (p, track) = project_with(vec![
        Note::new(C4, 0, QUARTER, 100),
        Note::new(E4, QUARTER, QUARTER, 100),
        Note::new(G4, BAR, QUARTER, 100),
    ]);
    (Session::new(p), track)
}

fn write_bar_3(s: &mut Session) -> Proposal {
    s.write_notes(NotesWrite::new("Synth", 3, 3, BAR_3_REWRITE)).unwrap().clone()
}

fn write_bar_4(s: &mut Session) -> Proposal {
    s.write_notes(NotesWrite::new("Synth", 4, 4, BAR_4_REWRITE)).unwrap().clone()
}

fn transpose_bar_3(s: &mut Session) -> Proposal {
    let bar_3 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" };
    s.transform_notes(bar_3, Transform::Transpose { semitones: 2 }).unwrap().clone()
}

fn copy_bar_3_to_bar_4() -> BarsCopy<'static> {
    BarsCopy {
        track: Some("Synth"),
        to_track: None,
        from_start_bar: 3,
        from_end_bar: 3,
        to_start_bar: 4,
        to_beat: 0,
        times: 1,
        variation: None,
        into: None,
        summary: "",
        on_top: false,
    }
}

fn newest_set_aside(s: &Session) -> (&Proposal, WhySetAside) {
    let newest = s.set_aside().first().expect("a proposal was set aside");
    (&newest.proposal, newest.why)
}

#[test]
fn rejecting_sets_the_proposal_aside_at_the_time_the_shell_supplied() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_bar_3(&mut s);

    s.act_at(at(7));
    s.reject();

    assert_eq!(newest_set_aside(&s), (&open, WhySetAside::Rejected));
    assert_eq!(s.set_aside()[0].set_aside_at, at(7));
    assert_eq!(s.proposal(), None);
    assert_eq!(s.hearing(), Hearing::Original);
}

#[test]
fn a_hand_edit_and_a_replacement_set_aside_at_the_times_the_shell_supplied_newest_first() {
    let (mut s, synth) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let by_hand = write_bar_3(&mut s);
    s.act_at(at(1));
    s.edit(vec![add_sixteenth(synth, C4, BAR_4 + QUARTER)]).unwrap();
    let replaced = write_bar_4(&mut s);

    s.act_at(at(2));
    transpose_bar_3(&mut s);

    let kept: Vec<_> = s.set_aside().iter().map(|kept| (kept.proposal.id, kept.why, kept.set_aside_at)).collect();
    assert_eq!(kept, [(replaced.id, WhySetAside::Replaced, at(2)), (by_hand.id, WhySetAside::HandEdit, at(1))]);
}

#[test]
fn a_hand_edit_sets_the_proposal_aside() {
    let (mut s, synth) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_bar_3(&mut s);

    s.edit(vec![add_sixteenth(synth, C4, BAR_4 + QUARTER)]).unwrap();

    assert_eq!(newest_set_aside(&s), (&open, WhySetAside::HandEdit));
}

#[test]
fn undo_and_a_cards_undo_set_the_proposal_aside() {
    let (mut s, synth) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    s.edit(vec![add_sixteenth(synth, C4, BAR_4 + QUARTER)]).unwrap();
    let by_undo = write_bar_3(&mut s);

    s.undo().unwrap();

    assert_eq!(newest_set_aside(&s), (&by_undo, WhySetAside::Undo));

    s.redo().unwrap();
    let by_a_cards_undo = write_bar_3(&mut s);
    let step = s.done_step_ids()[0];

    assert!(s.undo_step(step).unwrap());

    assert_eq!(newest_set_aside(&s), (&by_a_cards_undo, WhySetAside::Undo));
}

#[test]
fn redo_sets_the_proposal_aside() {
    let (mut s, synth) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    s.edit(vec![add_sixteenth(synth, C4, BAR_4 + QUARTER)]).unwrap();
    s.undo().unwrap();
    let open = write_bar_3(&mut s);

    s.redo().unwrap();

    assert_eq!(newest_set_aside(&s), (&open, WhySetAside::Redo));
}

#[test]
fn a_new_write_that_does_not_join_sets_the_open_proposal_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let replaced = write_bar_3(&mut s);

    let new = write_bar_4(&mut s);

    assert_eq!(newest_set_aside(&s), (&replaced, WhySetAside::Replaced));
    assert_eq!(s.proposal(), Some(&new));
}

#[test]
fn a_write_that_joins_sets_nothing_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let id = write_bar_3(&mut s).id;

    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Synth", 4, 4, BAR_4_REWRITE) }).unwrap();

    assert_eq!(s.set_aside(), []);
}

#[test]
fn a_new_copy_sets_the_open_proposal_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let replaced = write_bar_3(&mut s);

    s.copy_bars(copy_bar_3_to_bar_4()).unwrap();

    assert_eq!(newest_set_aside(&s), (&replaced, WhySetAside::Replaced));
}

#[test]
fn a_transform_sets_the_open_proposal_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let replaced = write_bar_4(&mut s);

    let transform = transpose_bar_3(&mut s);

    assert_eq!(newest_set_aside(&s), (&replaced, WhySetAside::Replaced));
    assert_eq!(s.proposal(), Some(&transform));
}

#[test]
fn claudes_track_change_sets_the_proposal_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_bar_3(&mut s);

    let change = s.change_track(TrackChange::Add { name: Some("Bass"), sound: "bass" }).unwrap();

    assert_eq!(change.proposal_set_aside, Some(open.id));
    assert_eq!(newest_set_aside(&s), (&open, WhySetAside::TrackChange));
}

#[test]
fn claudes_rename_keeps_the_proposal_and_sets_nothing_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_bar_3(&mut s);

    s.change_track(TrackChange::Rename { track: "Synth", name: "Lead" }).unwrap();

    assert_eq!(s.proposal(), Some(&open));
    assert_eq!(s.set_aside(), []);
}

#[test]
fn a_length_by_hand_that_cuts_the_proposal_off_sets_it_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_bar_4(&mut s);

    s.edit(vec![Command::SetLength { bars: 3 }]).unwrap();

    assert_eq!(newest_set_aside(&s), (&open, WhySetAside::CutOff));
}

#[test]
fn claudes_length_that_cuts_the_proposal_off_sets_it_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_bar_4(&mut s);

    let change = s.set_project(ProjectSettings { length_bars: Some(3), ..ProjectSettings::default() }).unwrap();

    assert_eq!(change.proposal_set_aside, Some(open.id));
    assert_eq!(newest_set_aside(&s), (&open, WhySetAside::CutOff));
}

#[test]
fn a_step_that_keeps_the_proposal_open_sets_nothing_aside() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_bar_3(&mut s);

    s.edit(vec![Command::SetLoop { start_tick: BAR_3, end_tick: BAR_4 }]).unwrap();
    s.edit(vec![Command::SetTempo { bpm: 96.0 }]).unwrap();
    s.edit(vec![Command::SetLength { bars: 8 }]).unwrap();

    assert_eq!(s.proposal(), Some(&open));
    assert_eq!(s.set_aside(), []);
}

#[test]
fn accepting_drops_the_proposal_and_leaves_the_set_aside_ones_as_they_were() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    write_bar_4(&mut s);
    s.reject();
    let kept_before = s.set_aside().to_vec();
    let id = write_bar_3(&mut s).id;

    assert!(s.accept(id).unwrap().is_some());

    assert_eq!(s.proposal(), None);
    assert_eq!(s.set_aside(), kept_before);
}

#[test]
fn accepting_a_proposal_that_is_not_open_sets_nothing_aside_and_keeps_the_open_one() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let open = write_bar_3(&mut s);

    assert_eq!(s.accept(open.id + 1), Ok(None));

    assert_eq!(s.proposal(), Some(&open));
    assert_eq!(s.set_aside(), []);
}

#[test]
fn the_newest_set_aside_comes_first_and_an_eleventh_drops_the_oldest() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let mut ids = Vec::new();
    for _ in 0..=MAX_SET_ASIDE {
        ids.push(write_bar_3(&mut s).id);
        s.reject();
    }

    let newest_first: Vec<u32> = ids.iter().rev().take(MAX_SET_ASIDE).copied().collect();
    assert_eq!(ids_set_aside(&s), newest_first, "the first proposal set aside is the one dropped");
}

#[test]
fn setting_aside_changes_neither_the_unsaved_changes_nor_the_undo_history() {
    let (mut s, synth) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    s.edit(vec![add_sixteenth(synth, C4, BAR_4 + QUARTER)]).unwrap();
    s.edit(vec![add_sixteenth(synth, E4, BAR_4 + 2 * QUARTER)]).unwrap();
    s.undo().unwrap();
    let saved = s.save_point();
    s.mark_saved(saved);
    let (done, to_redo) = (s.done_step_ids(), s.redo_step_id());

    write_bar_3(&mut s);
    write_bar_4(&mut s);
    transpose_bar_3(&mut s);
    s.reject();

    assert_eq!(s.set_aside().len(), 3);
    assert!(!s.has_unsaved_changes());
    assert_eq!((s.done_step_ids(), s.redo_step_id()), (done, to_redo));
    assert!(to_redo.is_some(), "there was a step to redo, and it is still there");
}

#[test]
fn a_writes_and_a_copys_parts_take_bars_and_a_transforms_take_notes() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let takes = |proposal: &Proposal| proposal.picked_ignoring_locks().iter().map(|part| part.takes).collect::<Vec<_>>();

    assert_eq!(takes(&write_bar_3(&mut s)), [Takes::Bars]);
    s.copy_bars(copy_bar_3_to_bar_4()).unwrap();
    assert_eq!(takes(s.proposal().unwrap()), [Takes::Bars]);
    assert_eq!(takes(&transpose_bar_3(&mut s)), [Takes::Notes]);
}

#[test]
fn a_write_merged_into_a_transforms_part_on_the_same_track_takes_bars() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let id = transpose_bar_3(&mut s).id;

    let merged = s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Synth", 4, 4, BAR_4_REWRITE) }).unwrap();

    let part = &merged.picked_ignoring_locks()[..];
    assert_eq!(part.len(), 1, "the write joined the transform's part on the same track");
    assert_eq!((part[0].takes, part[0].start_tick, part[0].end_tick), (Takes::Bars, BAR_3, BAR_4 + BAR));
}

fn a_saved_bar_of_synth_after_many_clips_past_the_end(clips: u64) -> Session {
    let mut p = four_four();
    let track = p.add_track("Synth");
    let end = p.length_ticks();
    for n in 0..clips {
        let one_tick = p.add_clip(Clip::midi(1, Vec::new()));
        p.place_clip(track, one_tick, end + n);
    }
    let real = p.add_clip(Clip::midi(BAR, Vec::new()));
    p.place_clip(track, real, 0);
    Session::new(Project::from_file_text(&p.to_file_text()).expect("the project opens again"))
}

fn notes_across_bar_1(count: usize) -> String {
    (0..count).map(|n| format!("1.1.{:03} C4 1/16 v100\n", n % 960)).collect()
}

#[test]
fn a_write_among_many_clips_past_the_end_is_heard_and_kept_aside_without_stalling() {
    let notes = 2_048;
    let mut s = a_saved_bar_of_synth_after_many_clips_past_the_end(50_000);
    let budget = std::time::Duration::from_secs(5);

    let started = std::time::Instant::now();
    let id = s.write_notes(NotesWrite::new("Synth", 1, 1, &notes_across_bar_1(notes))).unwrap().id;
    let proposed = started.elapsed();
    s.hear(Hearing::Proposal);
    let started = std::time::Instant::now();
    let heard = s.audible();
    let open_listed = s.set_aside_now().len();
    let while_open = started.elapsed();
    assert!(s.reject());
    let started = std::time::Instant::now();
    let kept: Vec<(u32, bool)> = s.set_aside_now().iter().map(|now| (now.kept.proposal.id, now.can_bring_back().is_ok())).collect();
    let heard_after = s.audible();
    let once_aside = started.elapsed();

    assert!(
        proposed < budget && while_open < budget && once_aside < budget,
        "proposed {proposed:?}, while open {while_open:?}, once set aside {once_aside:?}"
    );
    assert_eq!(heard.timeline_notes().len(), notes);
    assert_eq!(open_listed, 0);
    assert_eq!(kept, vec![(id, true)]);
    assert!(heard_after.timeline_notes().is_empty());
}

fn grown_past_the_end_by_one_tick_clips(mut p: Project, track: TrackId, clips: u64) -> Project {
    let end = p.length_ticks();
    for n in 0..clips {
        let one_tick = p.add_clip(Clip::midi(1, Vec::new()));
        p.place_clip(track, one_tick, end + n);
    }
    Project::from_file_text(&p.to_file_text()).expect("the project opens again")
}

fn set_aside_with_three_variations_each(s: &mut Session, proposals: usize) {
    for _ in 0..proposals {
        let id = s.write_notes(labelled("Synth", "3.1.000 C4 1/4 v100", "busy", None)).unwrap().id;
        s.write_notes(labelled("Synth", "3.2.000 E4 1/4 v100", "sparse", Some(id))).unwrap();
        s.write_notes(labelled("Synth", "3.3.000 G4 1/4 v100", "high", Some(id))).unwrap();
        assert!(s.reject());
    }
}

fn an_edit_that_changes_nothing(s: &mut Session) {
    let length_bars = s.project().length_bars();
    let point = s.save_point();
    s.edit(vec![Command::SetLength { bars: length_bars }]).unwrap();
    assert_eq!(s.save_point(), point, "the edit changed nothing");
}

#[test]
fn among_half_a_million_clips_ten_set_aside_proposals_are_answered_for_again_at_once_when_nothing_changed() {
    let (small, track) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let mut asked = small;
    set_aside_with_three_variations_each(&mut asked, MAX_SET_ASIDE);
    let kept = asked.set_aside_to_save(SystemTime::now());
    let mut s = Session::new(grown_past_the_end_by_one_tick_clips(asked.project().clone(), track, 500_000));
    s.keep_set_aside(kept, []);
    let first: Vec<bool> = s.set_aside_now().iter().map(|now| now.kept.proposal.variations.len() == 3 && now.can_bring_back().is_ok()).collect();

    let started = std::time::Instant::now();
    an_edit_that_changes_nothing(&mut s);
    let again = s.set_aside_now().len();
    let in_words = s.set_aside_in_words(SystemTime::now());
    let answered_in = started.elapsed();

    assert_eq!(first, vec![true; MAX_SET_ASIDE]);
    assert_eq!(again, MAX_SET_ASIDE);
    assert_eq!(in_words.matches("can be brought back").count(), MAX_SET_ASIDE);
    assert!(answered_in < Duration::from_millis(100), "answered again in {answered_in:?}");
}

fn ids_of(kept: &[saw_core::SetAside]) -> Vec<u32> {
    kept.iter().map(|kept| kept.proposal.id).collect()
}

fn written_and_rejected_in_turn(s: &mut Session, times: usize) -> Vec<u32> {
    (0..times)
        .map(|_| {
            let id = write_bar_3(s).id;
            s.reject();
            id
        })
        .collect()
}

fn notes_across_bar_3(count: usize) -> String {
    (0..count).map(|n| format!("3.1.{:03} C4 1/16 v100\n", n % 960)).collect()
}

#[test]
fn the_open_proposal_is_saved_as_set_aside_newest_and_stays_open() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let rejected = written_and_rejected_in_turn(&mut s, 2);
    let open = write_bar_4(&mut s);
    let at = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);

    let to_save = s.set_aside_to_save(at);

    assert_eq!(ids_of(&to_save), [open.id, rejected[1], rejected[0]]);
    assert_eq!((&to_save[0].proposal, to_save[0].why, to_save[0].set_aside_at), (&open, WhySetAside::Saved, at));
    assert_eq!(s.proposal(), Some(&open));
    assert_eq!(ids_set_aside(&s), [rejected[1], rejected[0]]);
}

#[test]
fn what_is_saved_holds_the_ten_newest_with_the_open_one() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let rejected = written_and_rejected_in_turn(&mut s, MAX_SET_ASIDE);
    let open = write_bar_4(&mut s);

    let to_save = s.set_aside_to_save(SystemTime::now());

    let newest: Vec<u32> = std::iter::once(open.id).chain(rejected.iter().rev().take(MAX_SET_ASIDE - 1).copied()).collect();
    assert_eq!(ids_of(&to_save), newest);
    assert_eq!(s.set_aside().len(), MAX_SET_ASIDE);
}

#[test]
fn a_proposal_too_big_to_save_is_left_out_of_what_is_saved() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let too_big = s.write_notes(NotesWrite::new("Synth", 3, 3, &notes_across_bar_3(MAX_SET_ASIDE_NOTES))).unwrap().id;

    assert_eq!(ids_of(&s.set_aside_to_save(SystemTime::now())), Vec::<u32>::new());
    s.reject();
    assert_eq!((ids_set_aside(&s), s.set_aside()[0].too_big_to_save), (vec![too_big], true));
    assert_eq!(ids_of(&s.set_aside_to_save(SystemTime::now())), Vec::<u32>::new());

    let open = write_bar_4(&mut s);
    assert_eq!(ids_of(&s.set_aside_to_save(SystemTime::now())), [open.id]);
}

#[test]
fn a_kept_list_from_an_earlier_session_is_kept_and_new_proposals_are_numbered_after_it() {
    let (mut earlier, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    let saved_ids = written_and_rejected_in_turn(&mut earlier, 3);
    let saved = earlier.set_aside().to_vec();
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    s.keep_set_aside(saved.clone(), []);

    assert_eq!(s.set_aside(), saved.as_slice());
    assert_eq!(write_bar_4(&mut s).id, saved_ids[2] + 1);
}

#[test]
fn new_proposals_are_numbered_after_every_number_the_saved_chat_names() {
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    s.keep_set_aside(Vec::new(), [4, 17, 9]);

    assert_eq!(write_bar_3(&mut s).id, 18);
}

#[test]
fn a_kept_list_longer_than_the_cap_keeps_its_newest() {
    let (mut earlier, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();
    written_and_rejected_in_turn(&mut earlier, 2);
    let mut saved = earlier.set_aside().to_vec();
    let one = saved[0].clone();
    saved.extend((0..MAX_SET_ASIDE).map(|n| saw_core::SetAside { proposal: Proposal { id: 100 + n as u32, ..one.proposal.clone() }, ..one.clone() }));
    let (mut s, _) = synth_with_c4_e4_in_bar_3_and_g4_in_bar_4();

    s.keep_set_aside(saved.clone(), []);

    assert_eq!(ids_set_aside(&s), ids_of(&saved[..MAX_SET_ASIDE]));
}
