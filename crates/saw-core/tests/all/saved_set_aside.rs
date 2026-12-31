use crate::common;

use std::time::{Duration, SystemTime};

use common::{BAR, C4, E4, FIXTURE_CLIP_START, G4, QUARTER, kinds, labelled, project_with};
use saw_core::storage::{self, ChatEntry, PastProposal, PastSettingsChange, Speaker};
use saw_core::{BarsCopy, Clip, Command, CommandError, Locks, MAX_TRACKS, Note, NoteRef, NotesWrite, PADS, Pad, Project, Session, SetAside, Sound, Takes, TimelineNote, TrackId, Transform, TransformTarget, WhySetAside, WriteError};

const AT: Duration = Duration::from_nanos(1_764_590_400_123_456_789);

fn says(from: Speaker, text: &str) -> ChatEntry {
    ChatEntry::said(from, text)
}

fn carding(proposal: PastProposal) -> ChatEntry {
    ChatEntry { proposal: Some(proposal), ..says(Speaker::Claude, "Here.") }
}

struct SynthAndBass {
    session: Session,
    bass: TrackId,
}

fn synth_and_bass() -> SynthAndBass {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, QUARTER, QUARTER, 100), Note::new(G4, BAR, QUARTER, 100)]);
    let bass = p.add_track("Bass");
    let clip = p.add_clip(Clip::midi(2 * BAR, vec![Note::new(36, 0, QUARTER, 100)]));
    p.place_clip(bass, clip, FIXTURE_CLIP_START);
    SynthAndBass { session: Session::new(p), bass }
}

fn written_and_rejected(s: &mut Session, track: &str, notes: &str) -> u32 {
    let id = s.write_notes(NotesWrite::new(track, 3, 3, notes)).unwrap().id;
    s.reject();
    id
}

fn copied_and_rejected(s: &mut Session) -> u32 {
    let copy = BarsCopy { track: Some("Synth"), to_track: None, from_start_bar: 3, from_end_bar: 3, to_start_bar: 4, to_beat: 0, times: 1, variation: None, into: None, summary: "", on_top: false };
    let id = s.copy_bars(copy).unwrap().id;
    s.reject();
    id
}

fn transformed_and_rejected(s: &mut Session) -> u32 {
    let bar_3 = TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" };
    let id = s.transform_notes(bar_3, Transform::Transpose { semitones: 2 }).unwrap().id;
    s.reject();
    id
}

fn two_variations_on_two_tracks_with_bass_picked_apart(fixture: &mut SynthAndBass) -> u32 {
    let s = &mut fixture.session;
    let id = s.write_notes(labelled("Synth", "3.1.000 C4 1/8 v100", "Busy", None)).unwrap().id;
    s.write_notes(labelled("Synth", "3.2.000 E4 1/4 v90", "Sparse", Some(id))).unwrap();
    s.write_notes(labelled("Bass", "3.1.000 C2 1/2 v100", "Busy", Some(id))).unwrap();
    s.write_notes(labelled("Bass", "3.3.000 G1 1/4 v80", "Sparse", Some(id))).unwrap();
    assert!(s.pick_variation(id, None, 1));
    assert!(s.pick_variation(id, Some(fixture.bass), 0));
    id
}

fn every_kind_set_aside() -> Vec<SetAside> {
    let mut fixture = synth_and_bass();
    let s = &mut fixture.session;
    written_and_rejected(s, "Synth", "3.1.000 C4 1/8 v100\n3.2.000 E4 1/4 v100");
    copied_and_rejected(s);
    transformed_and_rejected(s);
    two_variations_on_two_tracks_with_bass_picked_apart(&mut fixture);
    fixture.session.set_aside_to_save(SystemTime::UNIX_EPOCH + AT)
}

fn saved_and_opened(entries: &[ChatEntry], kept: &[SetAside]) -> storage::SavedChat {
    let text = common::chat_text(entries, kept).unwrap();
    common::chat_opened_from(&text).unwrap()
}

#[test]
fn set_aside_writes_copies_and_transforms_with_their_variations_and_picks_come_back_exactly() {
    let kept = every_kind_set_aside();
    let takes: Vec<Vec<Takes>> = kept.iter().map(|kept| kept.proposal.variations[0].parts.iter().map(|part| part.takes).collect()).collect();
    assert_eq!(takes, [vec![Takes::Bars, Takes::Bars], vec![Takes::Notes], vec![Takes::Bars], vec![Takes::Bars]]);
    assert_eq!(kept[0].proposal.variations.len(), 2);

    let opened = saved_and_opened(&[], &kept);

    assert_eq!(opened.set_aside, kept);
}

#[test]
fn a_track_left_out_and_the_rest_left_out_on_accept_are_saved_and_opened_as_they_were() {
    let mut fixture = synth_and_bass();
    let id = two_variations_on_two_tracks_with_bass_picked_apart(&mut fixture);
    let s = &mut fixture.session;
    assert!(s.leave_out(id, fixture.bass, true));
    let open_with_bass_left_out = s.set_aside_to_save(SystemTime::UNIX_EPOCH + AT);
    s.accept(id).unwrap().expect("accepted");
    let rest = s.set_aside_to_save(SystemTime::UNIX_EPOCH + AT);
    assert_eq!(open_with_bass_left_out[0].proposal.picks.left_out(), [fixture.bass]);
    assert_eq!(rest[0].why, WhySetAside::LeftOut);

    assert_eq!(saved_and_opened(&[], &open_with_bass_left_out).set_aside, open_with_bass_left_out);
    assert_eq!(saved_and_opened(&[], &rest).set_aside, rest);
}

#[test]
fn a_transform_brought_back_with_a_note_deleted_since_is_saved_and_opened_with_its_pairs_whole() {
    let SynthAndBass { mut session, .. } = synth_and_bass();
    let id = transformed_and_rejected(&mut session);
    let e4 = session.project().timeline_notes().into_iter().find(|n| n.pitch == E4).expect("E4 is there").id;
    session.edit(vec![Command::DeleteNotes { notes: vec![e4] }]).unwrap();
    session.bring_back(id).unwrap();
    session.reject();
    let kept = session.set_aside_to_save(SystemTime::UNIX_EPOCH + AT);
    let part = &kept[0].proposal.variations[0].parts[0];
    assert_eq!((part.removed.len(), part.added.len(), part.paired.len()), (1, 2, 2));

    let opened = saved_and_opened(&[], &kept);

    assert_eq!(opened.set_aside, kept);
}

type Row = (String, usize, Vec<(&'static str, usize)>);

#[test]
fn a_set_aside_proposals_rows_keep_each_tracks_name_count_and_kinds() {
    let kept = every_kind_set_aside();
    let rows = |kept: &[SetAside]| -> Vec<Vec<Row>> {
        kept.iter()
            .map(|kept| {
                kept.proposal.rows(&Locks::none()).iter().map(|row| {
                    let part = row.part.expect("a row has its part");
                    (row.name.to_string(), part.changed.notes, kinds(part))
                })
                .collect()
            })
            .collect()
    };

    let opened = saved_and_opened(&[], &kept);

    assert_eq!(rows(&opened.set_aside), rows(&kept));
    assert!(rows(&kept).iter().flatten().any(|(_, _, kinds)| kinds.contains(&("transposed", 2))), "{:?}", rows(&kept));
    assert_eq!(rows(&kept)[0].iter().map(|(name, _, _)| name.as_str()).collect::<Vec<_>>(), ["Synth", "Bass"]);
}

#[test]
fn a_set_aside_card_saves_its_number_and_reads_as_discarded_once_its_proposal_is_not_kept() {
    let kept = every_kind_set_aside();
    let kept_id = kept[1].proposal.id;
    let entries = [carding(PastProposal::SetAside { id: kept_id }), carding(PastProposal::SetAside { id: 99 })];

    let text = common::chat_text(&entries, &kept).unwrap();
    assert!(text.contains(&format!("\"proposal\": {{\n        \"outcome\": \"setaside\",\n        \"id\": {kept_id}\n      }}")), "{text}");
    let opened = common::chat_opened_from(&text).unwrap();
    assert_eq!(opened.entries, [carding(PastProposal::SetAside { id: kept_id }), carding(PastProposal::Discarded)]);
    assert_eq!(opened.ids_named, [kept_id, 99]);
}

#[test]
fn an_accepted_card_saves_the_tracks_it_left_out_and_its_number_so_its_rest_can_come_back() {
    let mut fixture = synth_and_bass();
    let id = two_variations_on_two_tracks_with_bass_picked_apart(&mut fixture);
    fixture.session.leave_out(id, fixture.bass, true);
    fixture.session.accept(id).unwrap();
    let kept = fixture.session.set_aside_to_save(SystemTime::UNIX_EPOCH + AT);
    let card = PastProposal::Accepted { variation: None, added: 1, undone: false, tracks: Vec::new(), left_out: vec!["Bass".to_string()], id: Some(id) };

    let text = common::chat_text(&[carding(card.clone())], &kept).unwrap();
    let opened = common::chat_opened_from(&text).unwrap();

    assert!(text.contains("\"left_out\": [\n          \"Bass\"\n        ]"), "{text}");
    assert_eq!(opened.entries, [carding(card)]);
    assert_eq!(opened.ids_named, [id]);
    assert_eq!(opened.set_aside, kept);
}

#[test]
fn a_set_aside_card_without_its_number_or_with_one_larger_than_saw_gives_is_damage() {
    for card in [r#"{"outcome": "setaside"}"#, &format!(r#"{{"outcome": "setaside", "id": {}}}"#, u32::MAX)] {
        let file = format!(r#"{{"format": "saw-chat", "version": 2, "entries": [{{"from": "claude", "text": "Here.", "proposal": {card}}}]}}"#);

        let error = common::chat_opened_from(&file).unwrap_err().to_string();

        assert!(error.starts_with("it is damaged: the chat file is not laid out as expected ("), "{card}: {error}");
    }
}

fn conversation_of(items: usize) -> Vec<ChatEntry> {
    let the_entry_and_its_card = 2;
    let card = PastSettingsChange { changes: vec![String::new(); items - the_entry_and_its_card], undone: false };
    vec![ChatEntry { settings: vec![card], ..says(Speaker::Claude, "") }]
}

fn ten_new_notes() -> String {
    (0..10).map(|n| format!("3.1.{:03} C4 1/16 v100\n", n * 10)).collect()
}

fn three_kept_of_ten_notes_each() -> Vec<SetAside> {
    let (p, _) = project_with(Vec::new());
    let mut s = Session::new(p);
    for _ in 0..3 {
        s.write_notes(NotesWrite::new("Synth", 3, 3, &ten_new_notes())).unwrap();
        s.reject();
    }
    let kept = s.set_aside().to_vec();
    assert!(kept.iter().all(|kept| kept.proposal.variations[0].parts[0].added.len() == 10 && kept.proposal.variations[0].parts[0].removed.is_empty()));
    kept
}

#[test]
fn kept_proposals_fill_only_what_the_conversation_leaves_newest_first_and_the_conversation_is_saved_whole() {
    let kept = three_kept_of_ten_notes_each();
    let conversation = conversation_of(storage::MAX_CHAT_ITEMS - 10);

    let opened = saved_and_opened(&conversation, &kept);

    assert_eq!(opened.entries, conversation);
    assert_eq!(opened.set_aside, kept[..1]);
}

#[test]
fn with_no_room_left_the_conversation_is_saved_with_nothing_kept() {
    let conversation = conversation_of(storage::MAX_CHAT_ITEMS);

    let opened = saved_and_opened(&conversation, &three_kept_of_ten_notes_each());

    assert_eq!((opened.entries, opened.set_aside), (conversation, Vec::new()));
}

#[test]
fn a_file_whose_kept_notes_take_it_over_what_saw_shows_is_refused_on_open() {
    let kept = three_kept_of_ten_notes_each();
    let text = common::chat_text(&conversation_of(storage::MAX_CHAT_ITEMS - 10), &kept[..1]).unwrap();
    assert!(common::chat_opened_from(&text).is_ok());

    let text = text.replacen("\"entries\": [", "\"entries\": [{\"from\": \"user\", \"text\": \"\"},", 1);

    assert_eq!(
        common::chat_opened_from(&text).unwrap_err().to_string(),
        "it could not be read: the chat file holds more than the 50000 messages, cards, changes and notes SAW shows"
    );
}

#[test]
fn a_version_1_chat_file_opens_with_nothing_kept() {
    let text = include_str!("../fixtures/chat.json");

    let opened = common::chat_opened_from(text).unwrap();

    assert_eq!((opened.set_aside, opened.ids_named), (Vec::new(), Vec::new()));
    assert!(!opened.entries.is_empty());
}

fn opened_with_kept_edited(edit: impl FnOnce(&mut serde_json::Value)) -> Result<storage::SavedChat, storage::StorageError> {
    let text = common::chat_text(&[], &every_kind_set_aside()).unwrap();
    let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
    edit(&mut file["set_aside"]);
    let text = file.to_string();
    common::chat_opened_from(&text)
}

#[test]
fn a_kind_of_change_this_saw_does_not_know_is_left_out_of_the_row() {
    let opened = opened_with_kept_edited(|kept| {
        kept[2]["variations"][0]["parts"][0]["kinds"] = serde_json::json!([{"kind": "sparkly", "notes": 2}, {"kind": "transposed", "notes": 2}]);
    })
    .unwrap();

    assert_eq!(kinds(&opened.set_aside[2].proposal.variations[0].parts[0]), [("transposed", 2)]);
}

#[test]
fn a_kept_list_that_keeps_one_proposal_twice_or_one_with_no_or_too_many_variations_is_damage() {
    let twice = opened_with_kept_edited(|kept| kept[1]["id"] = kept[0]["id"].clone()).unwrap_err();
    let none = opened_with_kept_edited(|kept| kept[0]["variations"] = serde_json::json!([])).unwrap_err();
    let too_many = opened_with_kept_edited(|kept| {
        let one = kept[0]["variations"][0].clone();
        kept[0]["variations"] = serde_json::Value::Array(vec![one; 10]);
    })
    .unwrap_err();
    let too_large = opened_with_kept_edited(|kept| kept[0]["id"] = serde_json::json!(u32::MAX)).unwrap_err();
    let too_many_notes = opened_with_kept_edited(|kept| {
        let note = kept[0]["variations"][0]["parts"][0]["added"][0].clone();
        kept[0]["variations"][0]["parts"][0]["added"] = serde_json::Value::Array(vec![note; saw_core::MAX_SET_ASIDE_NOTES + 1]);
    })
    .unwrap_err();

    assert!(twice.to_string().starts_with("it is damaged: the chat file keeps proposal "), "{twice}");
    assert!(none.to_string().contains(" with 0 variations; a proposal has from 1 to 9"), "{none}");
    assert!(too_many.to_string().contains(" with 10 variations; a proposal has from 1 to 9"), "{too_many}");
    assert!(too_many_notes.to_string().contains("of more than 20000 notes"), "{too_many_notes}");
    assert_eq!(too_large.to_string(), format!("it is damaged: the chat file keeps a proposal numbered {}, larger than SAW numbers them", u32::MAX));
}

fn picking_apart_on_tracks(tracks: usize) -> impl FnOnce(&mut serde_json::Value) {
    move |kept| kept[0]["picked_by_track"] = (1..=tracks).map(|track| serde_json::json!({"track": track, "variation": 0})).collect()
}

#[test]
fn a_kept_proposal_picking_apart_on_more_tracks_than_a_project_holds_is_damage_and_one_at_the_limit_opens() {
    let over = opened_with_kept_edited(picking_apart_on_tracks(MAX_TRACKS + 1)).unwrap_err().to_string();
    let at_the_limit = opened_with_kept_edited(picking_apart_on_tracks(MAX_TRACKS)).unwrap();

    assert!(over.starts_with("it is damaged: the chat file keeps proposal "), "{over}");
    assert!(over.ends_with(&format!(" picked apart on {} tracks, and a project holds at most {MAX_TRACKS}", MAX_TRACKS + 1)), "{over}");
    assert_eq!(at_the_limit.set_aside[0].proposal.picks.by_track().len(), MAX_TRACKS);
}

const LARGEST_PROPOSAL_NUMBER: u32 = 1 << 31;

#[test]
fn after_a_chat_keeping_the_largest_proposal_number_no_proposal_is_numbered_past_it_and_the_chat_opens_again() {
    let opened = opened_with_kept_edited(|kept| kept[0]["id"] = serde_json::json!(LARGEST_PROPOSAL_NUMBER)).unwrap();
    let mut fixture = synth_and_bass();
    let s = &mut fixture.session;
    s.keep_set_aside(opened.set_aside, opened.ids_named);

    let written = s.write_notes(NotesWrite::new("Synth", 3, 3, "3.1.000 C4 1/8 v100")).map(|proposal| proposal.id);
    s.reject();
    let text = common::chat_text(&[], &s.set_aside_to_save(SystemTime::UNIX_EPOCH + AT)).unwrap();

    assert_eq!(written, Err(WriteError::Refused { position: String::new(), reason: CommandError::NoProposalNumbersLeft }));
    assert_eq!(
        written.unwrap_err().to_string(),
        "nothing was written: every number SAW gives a proposal has been given out in this song's chat, so SAW proposes nothing more in it; tell the user, who can still edit the song by hand."
    );
    assert!(common::chat_opened_from(&text).is_ok());
}

type EditOfTheKeptList = fn(&mut serde_json::Value);

#[test]
fn a_kept_note_span_or_part_a_project_could_not_hold_or_saw_could_not_write_or_a_pick_past_the_variations_is_damage() {
    let edits: [(&str, EditOfTheKeptList); 10] = [
        ("a note of pitch 200", |kept| kept[0]["variations"][0]["parts"][0]["added"][0]["pitch"] = serde_json::json!(200)),
        ("a note of velocity 128", |kept| kept[0]["variations"][0]["parts"][0]["added"][0]["velocity"] = serde_json::json!(128)),
        ("a note of no length", |kept| kept[0]["variations"][0]["parts"][0]["added"][0]["duration_ticks"] = serde_json::json!(0)),
        ("a note starting at tick", |kept| kept[0]["variations"][0]["parts"][0]["added"][0]["start_tick"] = serde_json::json!(u64::MAX)),
        ("a part over ticks", |kept| kept[0]["variations"][0]["parts"][0]["start_tick"] = serde_json::json!(u64::MAX)),
        ("a part over ticks", |kept| kept[0]["variations"][0]["parts"][0]["bars_taken"][0]["end_tick"] = serde_json::json!(0)),
        ("with variation 3 picked, of 2", |kept| kept[0]["picked"] = serde_json::json!(2)),
        ("a part taking notes with none paired or added", |kept| {
            kept[1]["variations"][0]["parts"][0]["paired"] = serde_json::json!([]);
            kept[1]["variations"][0]["parts"][0]["added"] = serde_json::json!([]);
        }),
        ("a part taking bars outside its own", |kept| kept[0]["variations"][0]["parts"][0]["bars_taken"][0]["end_tick"] = serde_json::json!(3 * BAR + 1)),
        ("a part taking bars outside its own", |kept| kept[0]["variations"][0]["parts"][0]["bars_taken"][0]["start_tick"] = serde_json::json!(2 * BAR - 1)),
    ];

    for (words, edit) in edits {
        let error = opened_with_kept_edited(edit).unwrap_err().to_string();

        assert!(error.starts_with("it is damaged: the chat file keeps proposal "), "{words}: {error}");
        assert!(error.contains(words), "{words}: {error}");
    }
}

#[test]
fn the_reason_a_proposal_was_set_aside_and_when_come_back() {
    let mut fixture = synth_and_bass();
    two_variations_on_two_tracks_with_bass_picked_apart(&mut fixture);
    let saved = fixture.session.set_aside_to_save(SystemTime::UNIX_EPOCH + AT);

    let opened = saved_and_opened(&[], &saved);

    assert_eq!((opened.set_aside[0].why, opened.set_aside[0].set_aside_at), (WhySetAside::Saved, SystemTime::UNIX_EPOCH + AT));
}

fn replayed_at_fixed_times() -> Session {
    let mut fixture = synth_and_bass();
    let s = &mut fixture.session;
    let at = |seconds| SystemTime::UNIX_EPOCH + AT + Duration::from_secs(seconds);
    s.act_at(at(1));
    written_and_rejected(s, "Synth", "3.1.000 C4 1/8 v100");
    s.write_notes(NotesWrite::new("Synth", 4, 4, "4.1.000 G4 1/2 v90")).unwrap();
    s.act_at(at(2));
    copied_and_rejected(s);
    s.write_notes(NotesWrite::new("Synth", 4, 4, "4.1.000 G4 1/2 v90")).unwrap();
    s.act_at(at(3));
    s.edit(vec![Command::SetLength { bars: 3 }]).unwrap();
    fixture.session
}

#[test]
fn the_same_actions_at_the_same_times_set_aside_the_same_records_and_they_come_back_from_their_file() {
    let first = replayed_at_fixed_times().set_aside().to_vec();
    let again = replayed_at_fixed_times().set_aside().to_vec();
    assert_eq!(first, again);

    let opened = saved_and_opened(&[], &first);

    let why_and_when: Vec<_> = opened.set_aside.iter().map(|kept| (kept.why, kept.set_aside_at.duration_since(SystemTime::UNIX_EPOCH).unwrap() - AT)).collect();
    let seconds = Duration::from_secs;
    assert_eq!(why_and_when, [(WhySetAside::CutOff, seconds(3)), (WhySetAside::Rejected, seconds(2)), (WhySetAside::Replaced, seconds(2)), (WhySetAside::Rejected, seconds(1))]);
    assert_eq!(opened.set_aside, first);
}

#[test]
fn every_reason_a_proposal_was_set_aside_comes_back_from_its_file_as_it_went_in() {
    let reasons = [
        (WhySetAside::Rejected, "rejected"),
        (WhySetAside::HandEdit, "hand_edit"),
        (WhySetAside::Undo, "undo"),
        (WhySetAside::Redo, "redo"),
        (WhySetAside::Replaced, "replaced"),
        (WhySetAside::TrackChange, "track_change"),
        (WhySetAside::ClipChange, "clip_change"),
        (WhySetAside::CutOff, "cut_off"),
        (WhySetAside::Saved, "saved"),
    ];
    let one = every_kind_set_aside().swap_remove(0);

    for (why, word) in reasons {
        let kept = SetAside { why, ..one.clone() };
        let text = common::chat_text(&[], std::slice::from_ref(&kept)).unwrap();
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let opened = common::chat_opened_from(&text).unwrap();

        assert_eq!(file["set_aside"][0]["why"], word, "{why:?}");
        assert_eq!(opened.set_aside, [kept], "{why:?}");
    }
}

fn kept_bars_part_of(project: &Project, made_louder: usize, bars_taken: (u64, u64)) -> serde_json::Value {
    let notes = project.timeline_notes();
    let as_file = |n: &TimelineNote, velocity: u8| serde_json::json!({"pitch": n.pitch, "start_tick": n.start_tick, "duration_ticks": n.duration_ticks, "velocity": velocity});
    let louder = |place: usize, n: &TimelineNote| if place == made_louder { n.velocity + 1 } else { n.velocity };
    let paired: Vec<serde_json::Value> = notes
        .iter()
        .enumerate()
        .map(|(place, n)| serde_json::json!({"note": {"clip": n.id.clip.0, "note": n.id.note.0}, "becomes": as_file(n, louder(place, n))}))
        .collect();
    serde_json::json!({
        "track": notes[made_louder].track.0, "start_tick": 0, "end_tick": project.length_ticks(), "takes": "bars",
        "bars_taken": [{"start_tick": bars_taken.0, "end_tick": bars_taken.1}],
        "removed": [], "added": [as_file(&notes[made_louder], notes[made_louder].velocity + 1)], "paired": paired,
        "name": "Synth", "notes": 1, "kinds": [{"kind": "louder", "notes": 1}]
    })
}

fn chat_keeping(part: serde_json::Value) -> Result<storage::SavedChat, storage::StorageError> {
    chat_of_version_keeping(2, vec![part], &Project::demo())
}

fn chat_of_version_keeping(version: u64, parts: Vec<serde_json::Value>, project: &Project) -> Result<storage::SavedChat, storage::StorageError> {
    let kept = serde_json::json!({"id": 1, "why": "rejected", "set_aside_at": 0, "picked": 0, "variations": [{"label": "", "parts": parts}]});
    let file = serde_json::json!({"format": "saw-chat", "version": version, "entries": [], "set_aside": [kept]});
    storage::chat_from_saved_bytes(file.to_string().into_bytes(), SystemTime::UNIX_EPOCH, &project.kit_tracks())
}

const PADS_BEFORE_GENERAL_MIDI: [(u8, Pad); 8] = [
    (36, Pad::Kick),
    (37, Pad::Snare),
    (38, Pad::Clap),
    (39, Pad::LowTom),
    (40, Pad::MidTom),
    (41, Pad::HighTom),
    (42, Pad::ClosedHat),
    (43, Pad::OpenHat),
];

fn synth_and_drums_with_a_kick() -> (Project, TrackId, TrackId, NoteRef) {
    let (mut p, _) = project_with(vec![Note::new(C4, 0, QUARTER, 100)]);
    let synth = p.tracks()[0].id;
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    let clip = p.add_clip(Clip::midi(BAR, vec![Note::new(Pad::Kick.pitch(), 0, QUARTER, 100)]));
    p.place_clip(drums, clip, 0);
    let kick = NoteRef { clip, note: p.clip(clip).unwrap().notes()[0].0 };
    (p, synth, drums, kick)
}

fn kept_part_adding(track: TrackId, pitches: &[u8], pairing: Option<(NoteRef, u8)>) -> serde_json::Value {
    let note = |pitch: u8, start: u64| serde_json::json!({"pitch": pitch, "start_tick": start, "duration_ticks": QUARTER, "velocity": 100});
    let added: Vec<serde_json::Value> = pitches.iter().zip(0..).map(|(pitch, place)| note(*pitch, place * QUARTER)).collect();
    let paired: Vec<serde_json::Value> =
        pairing.iter().map(|(of, pitch)| serde_json::json!({"note": {"clip": of.clip.0, "note": of.note.0}, "becomes": note(*pitch, 0)})).collect();
    serde_json::json!({
        "track": track.0, "start_tick": 0, "end_tick": BAR, "takes": "bars",
        "removed": [], "added": added, "paired": paired,
        "name": "Part", "notes": pitches.len(), "kinds": [{"kind": "new", "notes": pitches.len()}]
    })
}

fn kept_pitches(opened: &storage::SavedChat) -> Vec<(Vec<u8>, Vec<u8>)> {
    opened.set_aside[0].proposal.variations[0]
        .parts
        .iter()
        .map(|part| (part.added.iter().map(|note| note.pitch).collect(), part.paired.iter().map(|(_, note)| note.pitch).collect()))
        .collect()
}

#[test]
fn a_version_1_or_2_chat_file_keeps_its_set_aside_drum_hits_each_on_its_own_pad_at_its_general_midi_note() {
    let (project, synth, drums, kick) = synth_and_drums_with_a_kick();
    let old_pitches: Vec<u8> = PADS_BEFORE_GENERAL_MIDI.iter().map(|(pitch, _)| *pitch).collect();
    let new_pitches: Vec<u8> = PADS_BEFORE_GENERAL_MIDI.iter().map(|(_, pad)| pad.pitch()).collect();
    let synth_notes = [37, 40, 43];
    let parts = vec![kept_part_adding(drums, &old_pitches, Some((kick, 43))), kept_part_adding(synth, &synth_notes, None)];

    for version in [1, 2] {
        let opened = chat_of_version_keeping(version, parts.clone(), &project).unwrap();

        assert_eq!(kept_pitches(&opened), [(new_pitches.clone(), vec![Pad::OpenHat.pitch()]), (synth_notes.to_vec(), vec![])], "version {version}");
    }
}

#[test]
fn a_version_3_chat_file_keeps_its_set_aside_drum_hits_on_the_notes_it_holds() {
    let (project, _, drums, kick) = synth_and_drums_with_a_kick();
    let general_midi: Vec<u8> = PADS.iter().map(|pad| pad.pitch()).collect();

    let opened = chat_of_version_keeping(3, vec![kept_part_adding(drums, &general_midi, Some((kick, Pad::OpenHat.pitch())))], &project).unwrap();

    assert_eq!(kept_pitches(&opened), [(general_midi, vec![Pad::OpenHat.pitch()])]);
}

#[test]
fn a_set_aside_drum_hit_from_a_version_2_chat_file_is_brought_back_on_the_pad_it_was_set_aside_on() {
    let (project, _, drums, _) = synth_and_drums_with_a_kick();
    let old_closed_hat = 42;
    let old_low_tom = 39;
    let opened = chat_of_version_keeping(2, vec![kept_part_adding(drums, &[old_low_tom, old_closed_hat], None)], &project).unwrap();
    let mut session = Session::new(project);
    session.keep_set_aside(opened.set_aside, []);

    let id = session.bring_back(1).unwrap().id;
    session.accept(id).unwrap();

    let pads: Vec<Option<Pad>> = session.project().timeline_notes().iter().filter(|note| note.track == drums).map(|note| Pad::at_pitch(note.pitch)).collect();
    assert_eq!(pads, [Some(Pad::Kick), Some(Pad::LowTom), Some(Pad::ClosedHat)], "the kick that was there, and the two hits brought back");
}

#[test]
fn a_kept_part_brought_back_counts_on_its_card_every_note_its_accept_takes_away_or_changes() {
    let project = Project::demo();
    let before = project.timeline_notes().len();
    let part = kept_bars_part_of(&project, 3, (0, project.length_ticks()));
    let mut session = Session::new(project);
    session.keep_set_aside(chat_keeping(part).unwrap().set_aside, []);

    let id = session.bring_back(1).unwrap().id;
    let card = session.proposal().unwrap();
    let counted: usize = card.picked_ignoring_locks().iter().map(|part| part.changed.notes).sum();
    let in_words = card.picked_in_words(&session.project().locks());
    session.accept(id).unwrap();
    let left = session.project().timeline_notes().len();

    assert_eq!(left, 1);
    assert_eq!(counted, before, "{in_words}");
    assert_eq!(in_words, format!("\"Synth\": {before} note(s) ({} removed, 1 harder)", before - 1));
}

#[test]
fn a_kept_parts_row_and_claudes_list_count_what_bringing_it_back_would_change_not_what_its_file_says() {
    let project = Project::demo();
    let before = project.timeline_notes().len();
    let part = kept_bars_part_of(&project, 3, (0, project.length_ticks()));
    let mut session = Session::new(project);
    session.keep_set_aside(chat_keeping(part).unwrap().set_aside, []);

    let row = session.set_aside_now()[0].card().picked_in_words(&Locks::none());
    let listed = session.set_aside_in_words(SystemTime::UNIX_EPOCH);
    session.bring_back(1).unwrap();
    let opened = session.proposal().unwrap().picked_in_words(&session.project().locks());

    assert_eq!(row, format!("\"Synth\": {before} note(s) ({} removed, 1 harder)", before - 1));
    assert_eq!(row, opened);
    assert!(listed.contains(&format!("the card shows {opened};")), "{listed}");
}

#[test]
fn a_kept_part_taking_bars_past_its_own_end_is_damage_on_open() {
    let project = Project::demo();
    let part = kept_bars_part_of(&project, 3, (0, project.length_ticks() + BAR));

    let error = chat_keeping(part).unwrap_err().to_string();

    assert_eq!(error, "it is damaged: the chat file keeps proposal 1 with a part taking bars outside its own");
}
