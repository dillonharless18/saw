use crate::common;

use std::fs;
use std::time::SystemTime;

use common::{BAR, C4, E4, QUARTER, add_a_quarter_by_hand, ids_set_aside, newest_set_aside, project_with};
use saw_core::{
    BarsCopy, Became, ClipChange, LastProposal, MixChange, Note, NotesWrite, ProjectSettings, Proposer, Session, SettingsChange, TrackChange, TrackId, Transform,
    TransformError, TransformTarget, WhySetAside,
};

const CURSOR: &str = "Cursor";
const ZED: &str = "Zed";

struct Synth {
    session: Session,
    track: TrackId,
}

fn synth_with_notes_in_bars_3_and_4() -> Synth {
    let (p, track) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, BAR, QUARTER, 100)]);
    Synth { session: Session::new(p), track }
}

const ONE_NOTE_IN_BAR: [&str; 5] = ["", "1.1.000 C3 1/4 v100", "2.1.000 C3 1/4 v100", "3.1.000 C3 1/4 v100", "4.1.000 C3 1/4 v100"];

fn one_note_in_bar(bar: u32) -> NotesWrite<'static> {
    NotesWrite::new("Synth", bar, bar, ONE_NOTE_IN_BAR[bar as usize])
}

fn app(name: &str) -> Proposer {
    Proposer::App(name.to_string())
}

fn written_by(s: &mut Session, name: &str, bar: u32) -> u32 {
    s.outside_agent(name).write_notes(one_note_in_bar(bar)).unwrap().id
}

fn written_by_the_assistant(s: &mut Session, bar: u32) -> u32 {
    s.write_notes(one_note_in_bar(bar)).unwrap().id
}

fn last_of(s: &mut Session, name: &str) -> Option<LastProposal> {
    s.outside_agent(name).last_proposal().cloned()
}

fn bars_written(s: &Session) -> Vec<u64> {
    let open = s.proposal().expect("a proposal is open");
    let mut bars: Vec<u64> = open.picked().iter().flat_map(|part| &part.added).map(|note| note.start_tick / BAR + 1).collect();
    bars.sort_unstable();
    bars.dedup();
    bars
}

#[test]
fn an_apps_writes_join_one_proposal_until_it_says_it_is_finished() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;

    let first = written_by(&mut s, CURSOR, 3);
    let second = written_by(&mut s, CURSOR, 4);

    assert_eq!(first, second);
    assert_eq!(bars_written(&s), [3, 4]);
    assert_eq!(s.outside_agent(CURSOR).finish_proposal(), Some(first));

    let third = written_by(&mut s, CURSOR, 1);

    assert_ne!(third, first);
    assert_eq!(bars_written(&s), [1]);
    assert_eq!(newest_set_aside(&s).0.id, first);
    assert_eq!(newest_set_aside(&s).1, WhySetAside::Replaced);
}

#[test]
fn an_apps_copy_joins_its_open_proposal_whatever_into_the_request_names() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let id = written_by(&mut s, CURSOR, 1);
    let copy = BarsCopy { track: Some("Synth"), to_track: None, from_start_bar: 3, from_end_bar: 3, to_start_bar: 2, to_beat: 0, times: 1, variation: None, into: None, summary: "", on_top: false };

    let copied = s.outside_agent(CURSOR).copy_bars(copy).unwrap();

    assert_eq!(copied.id, id);
    assert_eq!(bars_written(&s), [1, 2]);
}

#[test]
fn an_app_with_nothing_open_of_its_own_finishes_nothing() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    written_by_the_assistant(&mut s, 3);

    assert_eq!(s.outside_agent(CURSOR).finish_proposal(), None);
}

#[test]
fn a_proposal_records_who_made_it() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;

    written_by_the_assistant(&mut s, 3);
    assert_eq!(s.proposal().unwrap().by, Proposer::Assistant);

    written_by(&mut s, CURSOR, 3);
    assert_eq!(s.proposal().unwrap().by, app(CURSOR));
}

#[test]
fn a_proposal_from_saws_assistant_sets_an_apps_proposal_aside_even_when_asked_to_join_it() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let apps = written_by(&mut s, CURSOR, 3);

    let assistants = s.write_notes(NotesWrite { into: Some(apps), ..one_note_in_bar(4) }).unwrap().id;

    assert_ne!(assistants, apps);
    assert_eq!(s.proposal().unwrap().by, Proposer::Assistant);
    assert_eq!(bars_written(&s), [4]);
    assert_eq!(ids_set_aside(&s), [apps]);
}

#[test]
fn an_apps_proposal_sets_aside_one_from_saws_assistant() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let assistants = written_by_the_assistant(&mut s, 3);

    let apps = written_by(&mut s, CURSOR, 4);

    assert_ne!(apps, assistants);
    assert_eq!(ids_set_aside(&s), [assistants]);
    assert_eq!(
        s.last_proposal_of(&Proposer::Assistant),
        Some(&LastProposal { id: assistants, became: Became::SetAside { why: WhySetAside::Replaced, replaced_by: Some(app(CURSOR)) } })
    );
}

#[test]
fn another_apps_proposal_takes_over_and_the_first_apps_next_write_starts_again() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let cursors = written_by(&mut s, CURSOR, 3);
    let zeds = written_by(&mut s, ZED, 4);

    let cursors_again = written_by(&mut s, CURSOR, 1);

    assert!(cursors_again != cursors && cursors_again != zeds);
    assert_eq!(bars_written(&s), [1]);
    assert_eq!(ids_set_aside(&s), [zeds, cursors]);
}

const C3: u8 = 48;
const D3: u8 = 50;
const F_SHARP_4: u8 = 66;

fn up_a_tone_in_bar(s: &mut Session, name: &str, bar: u32) -> Result<u32, TransformError> {
    let target = TransformTarget::Bars { track: "Synth", start_bar: bar, end_bar: bar, pitches: "" };
    s.outside_agent(name).transform_notes(target, Transform::Transpose { semitones: 2 }, "Up a tone.").map(|proposed| proposed.id)
}

fn pitches_heard_in_bar(s: &Session, bar: u32) -> Vec<u8> {
    let bar_ticks = (u64::from(bar) - 1) * BAR..u64::from(bar) * BAR;
    s.audible().timeline_notes().into_iter().filter(|note| bar_ticks.contains(&note.start_tick)).map(|note| note.pitch).collect()
}

#[test]
fn an_apps_transform_joins_its_open_proposal_transforming_the_music_as_proposed() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let written = written_by(&mut s, CURSOR, 3);
    assert_eq!(pitches_heard_in_bar(&s, 3), [C3]);

    let transformed = up_a_tone_in_bar(&mut s, CURSOR, 3).unwrap();
    let transformed_again = up_a_tone_in_bar(&mut s, CURSOR, 4).unwrap();

    assert_eq!((transformed, transformed_again), (written, written));
    assert_eq!(pitches_heard_in_bar(&s, 3), [D3]);
    assert_eq!(pitches_heard_in_bar(&s, 4), [F_SHARP_4]);
    assert_eq!(s.proposal().unwrap().variations.len(), 1);
    assert_eq!(s.set_aside(), []);
}

fn one_bar_clip_played_in_bars_3_and_5() -> Session {
    let mut p = saw_core::Project::new(120.0, saw_core::TimeSignature::new(4, 4));
    p.apply(saw_core::Command::SetLength { bars: 6 }).unwrap();
    let track = p.add_track("Synth");
    let clip = p.add_clip(saw_core::Clip::midi(BAR, vec![Note::new(C4, 0, QUARTER, 100)]));
    p.place_clip(track, clip, 2 * BAR);
    p.place_clip(track, clip, 4 * BAR);
    Session::new(p)
}

const G4: u8 = 67;
const A4: u8 = 69;

#[test]
fn known_bug_56_a_transform_joining_a_write_to_a_clip_played_twice_doubles_its_notes() {
    let mut s = one_bar_clip_played_in_bars_3_and_5();
    s.outside_agent(CURSOR).write_notes(NotesWrite::new("Synth", 5, 5, "5.1.000 G4 1/4 v100")).unwrap();
    assert_eq!((pitches_heard_in_bar(&s, 3), pitches_heard_in_bar(&s, 5)), (vec![G4], vec![G4]));

    up_a_tone_in_bar(&mut s, CURSOR, 3).unwrap();

    assert_eq!((pitches_heard_in_bar(&s, 3), pitches_heard_in_bar(&s, 5)), (vec![G4, A4], vec![G4, A4]));
}

#[test]
fn an_apps_transform_with_nothing_to_join_opens_a_proposal_its_writes_then_join() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let written = written_by(&mut s, CURSOR, 1);
    s.outside_agent(CURSOR).finish_proposal();

    let transformed = up_a_tone_in_bar(&mut s, CURSOR, 3).unwrap();

    assert_ne!(transformed, written);
    assert_eq!(s.proposal().unwrap().by, app(CURSOR));
    assert_eq!(written_by(&mut s, CURSOR, 1), transformed);
}

#[test]
fn an_apps_transform_never_joins_another_proposers_proposal() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let assistants = written_by_the_assistant(&mut s, 3);

    let transformed = up_a_tone_in_bar(&mut s, CURSOR, 4).unwrap();

    assert_ne!(transformed, assistants);
    assert_eq!(ids_set_aside(&s), [assistants]);
}

#[test]
fn an_apps_transform_cannot_join_a_proposal_offering_variations_and_says_what_to_do() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    s.outside_agent(CURSOR).write_notes(NotesWrite { variation: Some("low"), ..one_note_in_bar(3) }).unwrap();

    let refused = up_a_tone_in_bar(&mut s, CURSOR, 4).unwrap_err();

    assert_eq!(refused, TransformError::AmongVariations { labels: vec!["low".to_string()] });
    assert!(refused.to_string().contains("finish"), "{refused}");
}

#[test]
fn an_apps_last_proposal_is_still_open_until_something_becomes_of_it() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    assert_eq!(last_of(&mut s, CURSOR), None);

    let id = written_by(&mut s, CURSOR, 3);

    assert_eq!(last_of(&mut s, CURSOR), Some(LastProposal { id, became: Became::StillOpen }));
}

#[test]
fn an_apps_last_proposal_reports_accepted() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let id = written_by(&mut s, CURSOR, 3);

    s.accept(id).unwrap();

    assert_eq!(last_of(&mut s, CURSOR), Some(LastProposal { id, became: Became::Accepted }));
}

#[test]
fn an_apps_last_proposal_reports_rejected() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let id = written_by(&mut s, CURSOR, 3);

    s.reject();

    assert_eq!(last_of(&mut s, CURSOR), Some(LastProposal { id, became: Became::SetAside { why: WhySetAside::Rejected, replaced_by: None } }));
}

#[test]
fn an_apps_last_proposal_reports_set_aside_by_a_hand_edit() {
    let Synth { mut session, track } = synth_with_notes_in_bars_3_and_4();
    let id = written_by(&mut session, CURSOR, 3);

    add_a_quarter_by_hand(&mut session, track, 70, 2 * BAR + QUARTER);

    assert_eq!(last_of(&mut session, CURSOR), Some(LastProposal { id, became: Became::SetAside { why: WhySetAside::HandEdit, replaced_by: None } }));
}

#[test]
fn an_apps_last_proposal_reports_set_aside_by_whose_proposal_took_over() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let cursors = written_by(&mut s, CURSOR, 3);
    written_by(&mut s, ZED, 4);
    let set_aside_by = |by: Proposer| Some(LastProposal { id: cursors, became: Became::SetAside { why: WhySetAside::Replaced, replaced_by: Some(by) } });

    assert_eq!(last_of(&mut s, CURSOR), set_aside_by(app(ZED)));

    let zeds = s.proposal().unwrap().id;
    written_by_the_assistant(&mut s, 1);
    assert_eq!(last_of(&mut s, ZED), Some(LastProposal { id: zeds, became: Became::SetAside { why: WhySetAside::Replaced, replaced_by: Some(Proposer::Assistant) } }));
}

#[test]
fn each_app_keeps_its_own_last_proposal() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let cursors = written_by(&mut s, CURSOR, 3);
    let zeds = written_by(&mut s, ZED, 4);

    s.accept(zeds).unwrap();

    assert_eq!(last_of(&mut s, ZED), Some(LastProposal { id: zeds, became: Became::Accepted }));
    assert_eq!(last_of(&mut s, CURSOR).map(|last| last.id), Some(cursors));
}

#[test]
fn a_set_aside_apps_proposal_brought_back_still_names_its_app_and_is_its_last_again() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let cursors = written_by(&mut s, CURSOR, 3);
    written_by_the_assistant(&mut s, 4);

    let brought = s.bring_back(cursors).unwrap();

    assert_eq!(s.proposal().unwrap().by, app(CURSOR));
    assert_eq!(last_of(&mut s, CURSOR), Some(LastProposal { id: brought.id, became: Became::StillOpen }));
}

#[test]
fn a_proposal_brought_back_is_not_joined_by_its_apps_next_write() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let cursors = written_by(&mut s, CURSOR, 3);
    s.reject();
    let brought = s.bring_back(cursors).unwrap().id;

    let next = written_by(&mut s, CURSOR, 4);

    assert_ne!(next, brought);
    assert_eq!(bars_written(&s), [4]);
}

#[test]
fn an_apps_set_aside_proposal_is_saved_and_opened_with_its_name_and_the_assistants_without_one() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    written_by_the_assistant(&mut s, 3);
    written_by(&mut s, CURSOR, 4);
    let kept = s.set_aside_to_save(SystemTime::UNIX_EPOCH);
    let folder = std::env::temp_dir().join(format!("saw-outside-{}", std::process::id())).join("Song.saw");
    let _ = fs::remove_dir_all(folder.parent().unwrap());

    common::save_chat(&folder, &[], &kept).unwrap();
    let opened = common::open_chat_beside_no_drums(&folder).unwrap();

    assert_eq!(opened.set_aside, kept);
    let by: Vec<&Proposer> = opened.set_aside.iter().map(|kept| &kept.proposal.by).collect();
    assert_eq!(by, [&app(CURSOR), &Proposer::Assistant]);
    let file = fs::read_to_string(folder.join("chat.json")).unwrap();
    assert_eq!(file.matches("\"by\"").count(), 1);
}

#[test]
fn saws_assistant_is_told_an_apps_proposal_is_open_and_that_its_own_would_set_it_aside() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    written_by(&mut s, "Cur<sor>", 3);

    let context = s.chat_context(&[], None);

    assert!(
        context.ends_with(
            "A change the app \"Cur\\u003csor\\u003e\" proposed is still open: it has not been accepted or rejected, and the music is \
             unchanged. A proposal of yours would set it aside; the user can bring it back. It changes the track \"Synth\".\n"
        ),
        "{context}"
    );
}

#[test]
fn saws_assistant_is_told_its_own_open_proposal_as_before() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    written_by_the_assistant(&mut s, 3);

    let context = s.chat_context(&[], None);

    assert!(context.contains("A change you proposed is still open"), "{context}");
    assert!(!context.contains("the app"), "{context}");
}

#[test]
fn the_set_aside_list_names_an_apps_proposal() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let cursors = written_by(&mut s, CURSOR, 3);
    let assistants = written_by_the_assistant(&mut s, 4);
    s.reject();

    let listed = s.set_aside_in_words(SystemTime::now());

    assert!(listed.contains(&format!("\n{cursors}: from the app \"Cursor\", \"Synth\", bar 3;")), "{listed}");
    assert!(listed.contains(&format!("\n{assistants}: \"Synth\", bar 4;")), "{listed}");
}

#[test]
fn an_apps_proposal_set_aside_by_one_brought_back_is_replaced_by_no_proposer() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let assistants = written_by_the_assistant(&mut s, 3);
    s.reject();
    let cursors = written_by(&mut s, CURSOR, 4);

    s.bring_back(assistants).unwrap();

    assert_eq!(last_of(&mut s, CURSOR), Some(LastProposal { id: cursors, became: Became::SetAside { why: WhySetAside::Replaced, replaced_by: None } }));
}

#[test]
fn an_app_is_told_its_own_open_proposal_as_its_own() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    written_by(&mut s, CURSOR, 3);

    let told = s.open_proposal_told_to(&app(CURSOR)).expect("a proposal is open");

    assert!(told.starts_with("A change you proposed is still open"), "{told}");
    assert!(told.ends_with("It changes the track \"Synth\".\n"), "{told}");
}

#[test]
fn an_app_is_told_saws_assistants_open_proposal_by_its_maker() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    written_by_the_assistant(&mut s, 3);

    let told = s.open_proposal_told_to(&app(CURSOR)).expect("a proposal is open");

    assert!(
        told.starts_with(
            "A change SAW's assistant proposed is still open: it has not been accepted or rejected, and the music is unchanged. \
             A proposal of yours would set it aside; the user can bring it back."
        ),
        "{told}"
    );
}

#[test]
fn an_app_is_told_another_apps_open_proposal_by_its_name() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    written_by(&mut s, ZED, 3);

    let told = s.open_proposal_told_to(&app(CURSOR)).expect("a proposal is open");

    assert!(told.starts_with("A change the app \"Zed\" proposed is still open"), "{told}");
}

#[test]
fn nothing_is_told_of_an_open_proposal_when_none_is_open() {
    let s = synth_with_notes_in_bars_3_and_4().session;

    assert_eq!(s.open_proposal_told_to(&app(CURSOR)), None);
}

fn tempo_at(bpm: f64) -> ProjectSettings {
    ProjectSettings { tempo_bpm: Some(bpm), ..ProjectSettings::default() }
}

fn each_stepped_change_an_app_can_make(s: &mut Session) -> Vec<SettingsChange> {
    let mut agent = s.outside_agent(CURSOR);
    vec![
        agent.set_project(tempo_at(90.0)).unwrap(),
        agent.change_track(TrackChange::Add { name: Some("Bass"), sound: "bass" }).unwrap(),
        agent.change_track(TrackChange::Rename { track: "Bass", name: "Low end" }).unwrap(),
        agent.change_clip(ClipChange::Split { track: "Synth", bar: 4 }).unwrap(),
    ]
}

fn track_names(s: &Session) -> Vec<String> {
    s.project().tracks().iter().map(|track| track.name.clone()).collect()
}

fn clips_on_synth(s: &Session) -> usize {
    s.project().tracks()[0].placements.len()
}

#[test]
fn each_change_an_app_makes_applies_at_once() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;

    each_stepped_change_an_app_can_make(&mut s);
    let mixed = s.outside_agent(CURSOR).mix_track(MixChange { track: "Low end", muted: Some(true), soloed: None, volume_percent: None }).unwrap();

    assert_eq!(s.project().tempo_bpm(), 90.0);
    assert_eq!(track_names(&s), ["Synth", "Low end"]);
    assert_eq!(clips_on_synth(&s), 2);
    assert!(s.project().tracks()[1].strip.muted);
    assert_eq!(mixed, ["Muted \"Low end\""]);
}

#[test]
fn each_change_an_app_makes_undoes_in_one_step() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;

    let steps: Vec<u64> = each_stepped_change_an_app_can_make(&mut s).iter().map(|made| made.step).collect();

    assert_eq!(s.done_step_ids(), steps);
    s.undo().unwrap();
    assert_eq!(clips_on_synth(&s), 1);
    s.undo().unwrap();
    assert_eq!(track_names(&s), ["Synth", "Bass"]);
    s.undo().unwrap();
    assert_eq!(track_names(&s), ["Synth"]);
    s.undo().unwrap();
    assert_eq!(s.project().tempo_bpm(), 120.0);
}

#[test]
fn an_apps_mix_change_is_no_undo_step_as_for_saws_assistant() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    let soloed = MixChange { track: "Synth", muted: None, soloed: Some(true), volume_percent: None };

    s.outside_agent(CURSOR).mix_track(soloed).unwrap();

    assert_eq!(s.done_step_ids(), Vec::<u64>::new());
    assert!(s.has_unsaved_changes());
}

#[test]
fn each_change_an_app_makes_records_the_app() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;

    let made = each_stepped_change_an_app_can_make(&mut s);
    s.outside_agent(ZED).mix_track(MixChange { track: "Synth", muted: None, soloed: None, volume_percent: Some(50) }).unwrap();

    let recorded: Vec<(Proposer, Option<u64>)> = s.app_changes().iter().map(|change| (change.by.clone(), change.step)).collect();
    let mut expected: Vec<(Proposer, Option<u64>)> = made.iter().map(|made| (app(CURSOR), Some(made.step))).collect();
    expected.push((app(ZED), None));
    assert_eq!(recorded, expected);
    assert_eq!(s.app_changes()[0].changes, made[0].changes);
    assert_eq!(s.app_changes()[4].changes, ["Volume \"Synth\" 100% → 50%"]);
}

#[test]
fn saws_assistants_changes_record_no_app() {
    let mut s = synth_with_notes_in_bars_3_and_4().session;

    s.set_project(tempo_at(90.0)).unwrap();

    assert!(s.app_changes().is_empty());
}

fn with_cursors_proposal_open() -> Session {
    let mut s = synth_with_notes_in_bars_3_and_4().session;
    written_by(&mut s, CURSOR, 3);
    s
}

#[test]
fn an_apps_change_keeps_or_sets_aside_an_open_proposal_as_saws_assistants_does() {
    let changes = [
        TrackChange::Add { name: None, sound: "bass" },
        TrackChange::Rename { track: "Synth", name: "Lead" },
        TrackChange::SetSound { track: "Synth", sound: "drums" },
        TrackChange::Delete { track: "Synth" },
    ];
    for change in changes {
        let mut by_the_app = with_cursors_proposal_open();
        let mut by_the_assistant = with_cursors_proposal_open();

        let app_made = by_the_app.outside_agent(ZED).change_track(change).map(|made| made.proposal_set_aside);
        let assistant_made = by_the_assistant.change_track(change).map(|made| made.proposal_set_aside);

        assert_eq!(app_made, assistant_made, "{change:?}");
        assert_eq!(by_the_app.proposal().map(|open| open.id), by_the_assistant.proposal().map(|open| open.id), "{change:?}");
        assert_eq!(ids_set_aside(&by_the_app), ids_set_aside(&by_the_assistant), "{change:?}");
    }
}

#[test]
fn an_app_is_told_its_proposal_was_set_aside_by_its_own_change_to_the_tracks() {
    let mut s = with_cursors_proposal_open();

    let made = s.outside_agent(CURSOR).change_track(TrackChange::Add { name: None, sound: "bass" }).unwrap();

    assert_eq!(made.proposal_set_aside, Some(1));
    assert_eq!(s.app_changes()[0].proposal_set_aside, Some(1));
    assert_eq!(last_of(&mut s, CURSOR).unwrap().became, Became::SetAside { why: WhySetAside::TrackChange, replaced_by: None });
}

fn open_and_set_aside(s: &Session) -> (Option<u32>, Vec<u32>) {
    (s.proposal().map(|open| open.id), ids_set_aside(s))
}

#[test]
fn an_apps_clip_change_keeps_or_sets_aside_an_open_proposal_as_saws_assistants_does() {
    let changes = [
        ClipChange::Rename { track: "Synth", bar: 3, name: "Verse" },
        ClipChange::Split { track: "Synth", bar: 4 },
        ClipChange::Move { track: "Synth", bar: 3, to_bar: 5, to_track: None },
    ];
    for change in changes {
        let mut by_the_app = with_cursors_proposal_open();
        let mut by_the_assistant = with_cursors_proposal_open();

        let app_made = by_the_app.outside_agent(ZED).change_clip(change).map(|made| made.proposal_set_aside);
        let assistant_made = by_the_assistant.change_clip(change).map(|made| made.proposal_set_aside);

        assert_eq!(app_made, assistant_made, "{change:?}");
        assert_eq!(open_and_set_aside(&by_the_app), open_and_set_aside(&by_the_assistant), "{change:?}");
    }
}

#[test]
fn an_apps_settings_change_keeps_or_sets_aside_an_open_proposal_as_saws_assistants_does() {
    let shortened = ProjectSettings { length_bars: Some(2), ..ProjectSettings::default() };
    for settings in [tempo_at(90.0), shortened] {
        let mut by_the_app = with_cursors_proposal_open();
        let mut by_the_assistant = with_cursors_proposal_open();

        let app_made = by_the_app.outside_agent(ZED).set_project(settings).map(|made| made.proposal_set_aside);
        let assistant_made = by_the_assistant.set_project(settings).map(|made| made.proposal_set_aside);

        assert_eq!(app_made, assistant_made, "{settings:?}");
        assert_eq!(open_and_set_aside(&by_the_app), open_and_set_aside(&by_the_assistant), "{settings:?}");
    }
    let mut s = with_cursors_proposal_open();
    assert_eq!(s.outside_agent(ZED).set_project(shortened).unwrap().proposal_set_aside, Some(1));
}
