use std::num::NonZeroU64;

use saw_core::{
    BarsCopy, ClipChange, Command, CommandError, ControlsChanged, Lyric, MixChange, Note, NoteRef, NotesCopy, NotesTransform, NotesWrite, PickError, Project, ProjectSettings, Session, Sound,
    TrackChange, TrackId, TrackKind, TrackSetting, Transform, TransformTarget,
};

use crate::common::{BAR, C4, E4, QUARTER, project_with, ref_of_note_at};
use crate::plugin_controls::{all_read, keys_with_a_sampler_an_eq_and_a_delay};

const KEPT_OUT_OF_SYNTH: &str = "the user keeps AI out of \"Synth\": leave it as it is, and make any change again without it";

struct Song {
    s: Session,
    synth: TrackId,
    bass: TrackId,
}

fn synth_and_bass() -> Song {
    let (p, synth) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, BAR, QUARTER, 100)]);
    let mut s = Session::new(p);
    s.edit(vec![
        Command::SetLength { bars: 8 },
        Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) },
        Command::AddBus { name: "Verb".to_string() },
    ])
    .unwrap();
    let bass = s.project().tracks()[1].id;
    Song { s, synth, bass }
}

fn lock(s: &mut Session, track: TrackId, locked: bool) {
    s.edit(vec![Command::SetTrackLocked { track, locked }]).expect("the switch is the user's");
}

fn synth_kept_out() -> Song {
    let mut song = synth_and_bass();
    lock(&mut song.s, song.synth, true);
    song
}

fn synth_notes(s: &Session, synth: TrackId) -> Vec<NoteRef> {
    s.project().timeline_notes().iter().filter(|note| note.track == synth).map(|note| note.id).collect()
}

type Asked = fn(&mut Session, TrackId) -> Result<(), String>;

fn shown<T, E: ToString>(done: Result<T, E>) -> Result<(), String> {
    done.map(drop).map_err(|refused| refused.to_string())
}

const WRITE_ON_SYNTH: Asked = |s, _| shown(s.write_notes(NotesWrite::new("Synth", 5, 5, "5.1.000 E4 1/4 v100")));

const COPY_SYNTH_ONTO_ITSELF: Asked = |s, _| {
    shown(s.copy_bars(BarsCopy {
        track: Some("Synth"),
        to_track: None,
        from_start_bar: 3,
        from_end_bar: 3,
        to_start_bar: 5,
        to_beat: 1,
        times: 1,
        variation: None,
        into: None,
        summary: "",
        on_top: false,
    }))
};

const COPY_NOTES_ONTO_SYNTH: Asked = |s, synth| {
    let notes = synth_notes(s, synth);
    shown(s.copy_notes(NotesCopy {
        notes: &notes,
        grid_ticks: NonZeroU64::new(QUARTER).unwrap(),
        track: None,
        to_track: None,
        to_start_bar: 6,
        to_beat: 1,
        times: 1,
        variation: None,
        into: None,
        summary: "",
    }))
};

const TRANSFORM_SYNTH: Asked = |s, _| {
    shown(s.transform_notes_with(NotesTransform {
        target: TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 4, pitches: "" },
        transforms: &[Transform::Transpose { semitones: 2 }],
        summary: "",
        into: None,
    }))
};

const WORDS_ON_SYNTH: Asked = |s, _| shown(s.put_words_on_notes(TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 4, pitches: "" }, "la la", ""));

const RENAME_SYNTH: Asked = |s, _| shown(s.change_track(TrackChange::Rename { track: "Synth", name: "Lead" }));
const PAN_SYNTH: Asked = |s, _| shown(s.change_track(TrackChange::SetPan { track: "Synth", pan: 20 }));
const DELETE_SYNTH: Asked = |s, _| shown(s.change_track(TrackChange::Delete { track: "Synth" }));
const SOUND_OF_SYNTH: Asked = |s, _| shown(s.change_track(TrackChange::SetSound { track: "Synth", sound: "organ" }));
const SEND_FROM_SYNTH: Asked = |s, _| shown(s.change_track(TrackChange::SetSend { track: "Synth", to: "Verb", amount: 30 }));
const SPLIT_SYNTH_S_CLIP: Asked = |s, _| shown(s.change_clip(ClipChange::Split { track: "Synth", bar: 4 }));
const MOVE_SYNTH_S_CLIP: Asked = |s, _| shown(s.change_clip(ClipChange::Move { track: "Synth", bar: 3, to_bar: 5, to_track: None }));
const DELETE_SYNTH_S_CLIP: Asked = |s, _| shown(s.change_clip(ClipChange::Delete { track: "Synth", bar: 3 }));
const MUTE_SYNTH: Asked = |s, _| shown(s.mix_track(MixChange { track: "Synth", muted: Some(true), soloed: None, volume_percent: None }));
const LOUDER_SYNTH: Asked = |s, _| shown(s.mix_track(MixChange { track: "Synth", muted: None, soloed: None, volume_percent: Some(40) }));
const SYNTH_S_CLIP_ONTO_BASS: Asked = |s, _| shown(s.change_clip(ClipChange::Move { track: "Synth", bar: 3, to_bar: 3, to_track: Some("Bass") }));

enum Tried {
    Refused(Asked),
    InItsOwnTest,
    ChangesNoTrack,
}

const ON_THE_KEPT_OUT_TRACK: [(&str, Tried); 18] = [
    ("write_notes", Tried::Refused(WRITE_ON_SYNTH)),
    ("copy_bars", Tried::Refused(COPY_SYNTH_ONTO_ITSELF)),
    ("copy_notes", Tried::Refused(COPY_NOTES_ONTO_SYNTH)),
    ("transform_notes", Tried::Refused(TRANSFORM_SYNTH)),
    ("put_words_on_notes", Tried::Refused(WORDS_ON_SYNTH)),
    ("change_track", Tried::Refused(RENAME_SYNTH)),
    ("change_track", Tried::Refused(PAN_SYNTH)),
    ("change_track", Tried::Refused(DELETE_SYNTH)),
    ("change_track", Tried::Refused(SOUND_OF_SYNTH)),
    ("change_track", Tried::Refused(SEND_FROM_SYNTH)),
    ("change_clip", Tried::Refused(SPLIT_SYNTH_S_CLIP)),
    ("change_clip", Tried::Refused(MOVE_SYNTH_S_CLIP)),
    ("change_clip", Tried::Refused(DELETE_SYNTH_S_CLIP)),
    ("mix_track", Tried::Refused(MUTE_SYNTH)),
    ("mix_track", Tried::Refused(LOUDER_SYNTH)),
    ("change_clip", Tried::Refused(SYNTH_S_CLIP_ONTO_BASS)),
    ("set_project", Tried::ChangesNoTrack),
    ("take_controls_set", Tried::InItsOwnTest),
];

fn each_refused() -> impl Iterator<Item = (&'static str, Asked)> {
    ON_THE_KEPT_OUT_TRACK.iter().filter_map(|(entry, tried)| match tried {
        Tried::Refused(asked) => Some((*entry, *asked)),
        Tried::InItsOwnTest | Tried::ChangesNoTrack => None,
    })
}

fn as_it_stands(s: &Session) -> (Project, Option<u32>) {
    (s.project().clone(), s.proposal().map(|open| open.id))
}

#[test]
fn every_change_by_ai_to_a_track_kept_out_is_refused_with_why_and_nothing_changes() {
    for (entry, asked) in each_refused() {
        let Song { mut s, synth, .. } = synth_kept_out();
        let before = as_it_stands(&s);

        let refused = asked(&mut s, synth).expect_err(entry);

        assert!(refused.contains(KEPT_OUT_OF_SYNTH), "{entry}: {refused}");
        assert_eq!(as_it_stands(&s), before, "{entry} changed nothing");
    }
}

#[test]
fn each_of_those_changes_goes_through_when_ai_is_let_in() {
    for (entry, asked) in each_refused() {
        let Song { mut s, synth, .. } = synth_and_bass();
        asked(&mut s, synth).unwrap_or_else(|refused| panic!("{entry}: {refused}"));
    }
}

fn changes_named_in(source: &str, owner: &str) -> Vec<String> {
    let body = source.split(&format!("impl {owner} {{")).nth(1).expect("the impl is there");
    body.lines()
        .filter_map(|line| line.trim().strip_prefix("pub fn "))
        .map(|rest| rest.split(['(', '<']).next().unwrap().to_string())
        .collect()
}

const ONLY_READS_OR_ENDS: [&str; 3] = ["finish_proposal", "mix_changes_are_undo_steps", "last_proposal"];

#[test]
fn every_way_an_outside_app_changes_the_song_is_tried_on_a_kept_out_track() {
    let outside_agent = include_str!("../../src/outside_agent.rs");
    let ways = changes_named_in(outside_agent, "OutsideAgent<'_>");

    assert!(ways.len() > 5, "the agent's ways were read: {ways:?}");
    for way in ways.iter().filter(|way| !ONLY_READS_OR_ENDS.contains(&way.as_str())) {
        assert!(ON_THE_KEPT_OUT_TRACK.iter().any(|(entry, _)| entry == way), "{way} changes the song: try it on a kept-out track");
    }
}

#[test]
fn an_outside_app_is_refused_as_claude_is() {
    let Song { mut s, .. } = synth_kept_out();
    let mut app = s.outside_agent("Cursor");

    let written = app.write_notes(NotesWrite::new("Synth", 5, 5, "5.1.000 E4 1/4 v100")).map(drop).expect_err("kept out").to_string();
    let renamed = app.change_track(TrackChange::Rename { track: "Synth", name: "Lead" }).expect_err("kept out").to_string();
    let muted = app.mix_track(MixChange { track: "Synth", muted: Some(true), soloed: None, volume_percent: None }).expect_err("kept out").to_string();

    for refused in [written, renamed, muted] {
        assert!(refused.contains(KEPT_OUT_OF_SYNTH), "{refused}");
    }
}

#[test]
fn plugin_controls_asked_by_ai_on_a_kept_out_track_are_refused_before_any_plugin_is_set() {
    let (mut s, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    s.know_plugin_controls(all_read(&s, keys));
    lock(&mut s, keys, true);
    let before = s.project().clone();
    let change = TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" };

    let asked = s.controls_asked(&change).expect("a set").expect_err("kept out").to_string();
    let changed = s.change_track(change).expect_err("kept out").to_string();

    assert!(asked.contains("the user keeps AI out of \"Keys\""), "{asked}");
    assert_eq!(changed, asked);
    assert_eq!(s.project(), &before);
}

#[test]
fn plugin_controls_asked_before_the_track_kept_ai_out_are_refused_when_taken() {
    let (mut s, keys) = keys_with_a_sampler_an_eq_and_a_delay();
    s.know_plugin_controls(all_read(&s, keys));
    let asked = s.controls_asked(&TrackChange::SetPluginControls { track: "Keys", place: 1, said: "Gain -6" }).expect("a set").expect("wanted");
    lock(&mut s, keys, true);
    let before = s.project().clone();
    let set = Command::SetEffect { strip: saw_core::StripKey::Track(keys), place: 0, effect: saw_core::PluginRef { id: crate::plugin_controls::EQ.to_string(), state: vec![9] } };

    let refused = s.take_controls_set(&asked, Ok(ControlsChanged { window_edits: Vec::new(), set })).expect_err("kept out").to_string();

    assert!(refused.contains("the user keeps AI out of \"Keys\""), "{refused}");
    assert_eq!(s.project(), &before);
}

#[test]
fn a_change_that_touches_a_kept_out_track_and_others_is_refused_whole() {
    let Song { mut s, .. } = synth_kept_out();
    s.write_notes(NotesWrite::new("Bass", 3, 3, "3.1.000 C2 1/4 v100")).unwrap();
    s.accept(s.proposal().unwrap().id).unwrap();
    let before = s.project().clone();

    let every_track = s.copy_bars(BarsCopy { track: None, to_track: None, from_start_bar: 3, from_end_bar: 3, to_start_bar: 5, to_beat: 1, times: 1, variation: None, into: None, summary: "", on_top: false });
    let onto_bass = SYNTH_S_CLIP_ONTO_BASS(&mut s, TrackId(0));

    assert!(every_track.map(drop).unwrap_err().to_string().contains(KEPT_OUT_OF_SYNTH));
    assert!(onto_bass.unwrap_err().contains(KEPT_OUT_OF_SYNTH));
    assert_eq!(s.project(), &before);
    assert!(s.proposal().is_none());
}

#[test]
fn ai_still_reads_a_kept_out_track_and_changes_the_others() {
    let Song { mut s, synth, bass } = synth_kept_out();

    let copied = s.copy_bars(BarsCopy { track: Some("Synth"), to_track: Some("Bass"), from_start_bar: 3, from_end_bar: 3, to_start_bar: 5, to_beat: 1, times: 1, variation: None, into: None, summary: "", on_top: false });
    let tempo = s.set_project(ProjectSettings { tempo_bpm: Some(90.0), length_bars: Some(6), ..ProjectSettings::default() });

    assert!(copied.is_ok(), "{copied:?}");
    assert!(tempo.is_ok(), "{tempo:?}");
    assert_eq!(s.proposal().unwrap().tracks(), [bass]);
    assert_eq!(synth_notes(&s, synth).len(), 2);
}

#[test]
fn the_users_own_edits_on_a_kept_out_track_work_as_before() {
    let Song { mut s, synth, .. } = synth_kept_out();
    let c4 = ref_of_note_at(&s, synth, 2 * BAR);

    s.edit(vec![Command::AddNote { track: synth, pitch: E4, start_tick: 2 * BAR + QUARTER, duration_ticks: QUARTER, velocity: 90, lyric: Lyric::NONE }]).unwrap();
    s.edit(vec![Command::MoveNotes { notes: vec![c4], delta_ticks: 0, delta_pitch: 1 }]).unwrap();
    s.edit(vec![Command::RenameTrack { track: synth, name: "Lead".to_string() }]).unwrap();
    s.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();

    let lead = &s.project().tracks()[0];
    assert_eq!((lead.name.as_str(), lead.strip.muted, lead.locked), ("Lead", true, true));
    assert_eq!(synth_notes(&s, synth).len(), 3);
}

#[test]
fn keeping_ai_out_is_one_undo_step_each_way() {
    let Song { mut s, synth, .. } = synth_and_bass();

    lock(&mut s, synth, true);
    s.undo().unwrap();
    assert!(!s.project().tracks()[0].locked);
    s.redo().unwrap();
    assert!(s.project().tracks()[0].locked);
    lock(&mut s, synth, false);
    s.undo().unwrap();
    assert!(s.project().tracks()[0].locked);
}

#[test]
fn the_switch_is_saved_with_the_song_and_only_a_song_holding_it_needs_the_newer_file() {
    let Song { mut s, synth, .. } = synth_and_bass();
    let version = |p: &Project| serde_json::from_str::<serde_json::Value>(&p.to_file_text()).unwrap()["version"].clone();
    assert_eq!(version(s.project()), 20);

    lock(&mut s, synth, true);
    let opened = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(version(s.project()), 21);
    assert!(opened.tracks()[0].locked);
    assert!(!opened.tracks()[1].locked);
}

#[test]
fn a_song_from_a_newer_saw_is_refused_rather_than_opened_without_what_it_holds() {
    let Song { mut s, synth, .. } = synth_and_bass();
    lock(&mut s, synth, true);
    let newer = s.project().to_file_text().replacen("\"version\": 21", "\"version\": 22", 1);

    let refused = Project::from_file_text(&newer).expect_err("too new").to_string();

    assert!(refused.contains("newer version of SAW"), "{refused}");
}

#[test]
fn claude_is_told_which_tracks_keep_ai_out_and_that_only_the_users_switch_lets_it_back() {
    let Song { mut s, synth, .. } = synth_and_bass();
    assert!(!s.chat_context(&[], None).contains("keeps AI out"));

    lock(&mut s, synth, true);

    assert!(s.chat_context(&[], None).contains("The user keeps AI out of \"Synth\": read it, change nothing on it. Only the user's Keep AI Out switch lets AI back in; asked to change it, say so."));
}

fn on_both_tracks(s: &mut Session) -> u32 {
    let id = s.write_notes(NotesWrite::new("Synth", 5, 5, "5.1.000 E4 1/4 v100")).unwrap().id;
    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Bass", 5, 5, "5.1.000 C2 1/4 v100") }).unwrap();
    id
}

fn heard_on(s: &Session, track: TrackId) -> usize {
    s.audible().timeline_notes().iter().filter(|note| note.track == track).count()
}

#[test]
fn a_proposal_open_when_its_track_is_kept_out_stays_open_and_accepting_takes_the_other_tracks() {
    let Song { mut s, synth, bass } = synth_and_bass();
    let id = on_both_tracks(&mut s);

    lock(&mut s, synth, true);

    let open = s.proposal().expect("it stays open");
    let rows = open.rows(&s.project().locks());
    assert_eq!(rows.iter().map(|row| (row.track, row.left_out, row.kept_out)).collect::<Vec<_>>(), [(synth, true, true), (bass, false, false)]);
    assert_eq!(heard_on(&s, synth), 2, "what is heard is what Accept does");
    s.accept(id).unwrap();
    assert_eq!(synth_notes(&s, synth).len(), 2);
    assert_eq!(s.project().timeline_notes().iter().filter(|note| note.track == bass).count(), 1);
    assert_eq!(s.set_aside()[0].proposal.tracks(), [synth], "what was kept out is set aside");
}

#[test]
fn letting_ai_back_in_takes_the_track_back_into_the_open_proposal() {
    let Song { mut s, synth, .. } = synth_and_bass();
    let id = on_both_tracks(&mut s);
    assert!(s.leave_out(id, s.project().tracks()[1].id, true));

    lock(&mut s, synth, true);
    lock(&mut s, synth, false);

    let rows = s.proposal().unwrap().rows(&s.project().locks());
    assert_eq!(rows.iter().map(|row| row.left_out).collect::<Vec<_>>(), [false, true], "the user's own pick stays");
}

#[test]
fn an_undo_of_the_switch_keeps_the_open_proposal_and_takes_the_track_back_in() {
    let Song { mut s, synth, .. } = synth_and_bass();
    let id = on_both_tracks(&mut s);
    lock(&mut s, synth, true);

    s.undo().unwrap();

    assert_eq!(s.proposal().map(|open| open.id), Some(id));
    assert!(s.proposal().unwrap().rows(&s.project().locks()).iter().all(|row| !row.left_out));
}

#[test]
fn a_proposal_only_on_a_kept_out_track_stays_to_hear_and_cannot_be_accepted() {
    let Song { mut s, synth, .. } = synth_and_bass();
    let id = s.write_notes(NotesWrite::new("Synth", 5, 5, "5.1.000 E4 1/4 v100")).unwrap().id;
    lock(&mut s, synth, true);
    let before = s.project().clone();

    let refused = s.accept(id).expect_err("kept out");

    assert!(matches!(&refused, CommandError::KeptOut(kept_out) if kept_out.tracks == ["Synth"]), "{refused:?}");
    assert_eq!(s.project(), &before);
    assert_eq!(s.proposal().map(|open| open.id), Some(id));
}

#[test]
fn claude_cannot_take_a_kept_out_track_back_into_the_proposal() {
    let Song { mut s, synth, .. } = synth_and_bass();
    on_both_tracks(&mut s);
    lock(&mut s, synth, true);

    let refused = s.pick_variation_named("Synth", "taken in").expect_err("kept out");

    assert!(matches!(refused, PickError::KeptOut(_)));
    assert!(refused.to_string().contains(KEPT_OUT_OF_SYNTH));
    assert!(s.proposal().unwrap().rows(&s.project().locks())[0].left_out);
}

#[test]
fn claude_adding_to_an_open_proposal_on_another_track_keeps_the_kept_out_part_to_hear() {
    let Song { mut s, synth, .. } = synth_and_bass();
    let id = on_both_tracks(&mut s);
    lock(&mut s, synth, true);

    let joined = s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Bass", 6, 6, "6.1.000 D2 1/4 v100") });

    assert!(joined.is_ok(), "{:?}", joined.map(drop));
    assert!(s.proposal().unwrap().rows(&s.project().locks())[0].kept_out);
}

#[test]
fn a_proposal_set_aside_with_a_part_on_a_kept_out_track_cannot_be_brought_back_until_ai_is_let_in() {
    let Song { mut s, synth, .. } = synth_and_bass();
    let id = s.write_notes(NotesWrite::new("Synth", 5, 5, "5.1.000 E4 1/4 v100")).unwrap().id;
    s.reject();
    lock(&mut s, synth, true);

    let refused = s.bring_back(id).expect_err("kept out");

    assert_eq!(refused.to_string(), "Can't bring back: AI is kept out of \"Synth\"");
    assert_eq!(refused.shown(), "Can't bring back: AI is kept out of “Synth”");
    lock(&mut s, synth, false);
    assert!(s.bring_back(id).is_ok());
}

#[test]
fn undoing_and_redoing_an_accepted_piece_keeps_a_kept_out_track_out_of_the_proposal_put_back() {
    let Song { mut s, synth, bass } = synth_and_bass();
    let id = s.write_notes(NotesWrite::new("Synth", 5, 6, "5.1.000 E4 1/4 v100\n6.1.000 G4 1/4 v100")).unwrap().id;
    s.write_notes(NotesWrite { into: Some(id), ..NotesWrite::new("Bass", 5, 6, "5.1.000 C2 1/4 v100\n6.1.000 D2 1/4 v100") }).unwrap();
    lock(&mut s, synth, true);
    assert!(s.take_only_bars(id, Some((5, 5))));
    s.accept(id).unwrap();
    let kept_out_rows = |s: &Session| s.proposal().expect("open").rows(&s.project().locks()).iter().map(|row| (row.track, row.kept_out)).collect::<Vec<_>>();

    s.undo().unwrap();

    assert_eq!(kept_out_rows(&s), [(synth, true), (bass, false)]);
    s.redo().unwrap();
    assert_eq!(kept_out_rows(&s), [(synth, true), (bass, false)]);
    s.accept(id).unwrap();
    assert_eq!(synth_notes(&s, synth).len(), 2, "the kept-out track is as it was");
    assert_eq!(s.project().timeline_notes().iter().filter(|note| note.track == bass).count(), 2);
}

#[test]
fn a_proposal_set_aside_while_its_track_is_kept_out_and_brought_back_after_ai_is_let_in_is_taken_whole() {
    let Song { mut s, synth, .. } = synth_and_bass();
    let id = s.write_notes(NotesWrite::new("Synth", 5, 5, "5.1.000 E4 1/4 v100")).unwrap().id;
    lock(&mut s, synth, true);
    s.reject();
    lock(&mut s, synth, false);

    let brought = s.bring_back(id).expect("AI is let in").id;

    assert!(s.proposal().unwrap().rows(&s.project().locks()).iter().all(|row| !row.kept_out && !row.left_out));
    s.accept(brought).expect("nothing is kept out");
    assert_eq!(synth_notes(&s, synth).len(), 3);
}

#[test]
fn claude_proposing_the_same_part_again_on_a_kept_out_track_keeps_it_out_of_the_new_proposal() {
    let Song { mut s, synth, .. } = synth_and_bass();
    let on_synth = || NotesWrite::new("Synth", 5, 5, "5.1.000 E4 1/4 v100");
    s.write_notes(on_synth()).unwrap();
    lock(&mut s, synth, true);

    let again = s.write_notes(on_synth()).expect("the part is held open").id;

    assert!(s.proposal().unwrap().rows(&s.project().locks())[0].kept_out);
    let refused = s.accept(again).expect_err("kept out");
    assert!(matches!(&refused, CommandError::KeptOut(kept_out) if kept_out.tracks == ["Synth"]), "{refused:?}");
    assert_eq!(synth_notes(&s, synth).len(), 2);
}

#[test]
fn a_proposal_rejected_while_its_track_is_kept_out_is_listed_with_that_part_as_its_card_shows_it() {
    let Song { mut s, synth, .. } = synth_and_bass();
    s.write_notes(NotesWrite::new("Synth", 5, 5, "5.1.000 E4 1/4 v100")).unwrap();
    lock(&mut s, synth, true);

    s.reject();

    let listed = s.set_aside_in_words(std::time::SystemTime::UNIX_EPOCH);
    assert!(listed.contains("\"Synth\": 1 note(s)"), "{listed}");
    assert!(listed.contains("AI is kept out of \"Synth\""), "{listed}");
}
