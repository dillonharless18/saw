use crate::common;

use common::{
    BAR, C4, E4, EIGHT_BARS, EIGHTH, FOUR_BARS, TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16, clip_names, four_four, four_four_bars_long, glide_ms_of, gliding_for, new_session, one_beat_clip_of_32_16_looping_to_the_end_of, quarter_note, reopened_with_glide_ms, saved_json,
    saved_track, summary, track_in,
};
use saw_core::storage::{self, StorageError};
use saw_core::{AudioSource, Clip, ClipId, ClipPlacement, Command, Key, Lyric, MASTER_AT_REST, MAX_CLIP_NAME_CHARS, MAX_HEARD_NOTES, MAX_TRACK_NAME_CHARS, Note, NotesWrite, PADS, PADS_BEFORE_THE_RIM_AND_CYMBALS, Pad, Pan, Project, ReverbLeftBehind, SentToTheReverb, Session, StripSending, Sound, StripKey, TimeSignature, TrackColour, TrackId, TrackKind, TrackSetting};
use serde_json::{Value, json};

const NEWEST_PROJECT_VERSION: u64 = 20;
const NEWEST_VERSION_READ: u64 = 21;

fn busy_project() -> Project {
    let mut p = Project::empty_with_track_named("Synth", TimeSignature::new(6, 8));
    let synth = p.tracks()[0].id;
    let bar = p.time_signature().ticks_per_bar();
    let note = |pitch, start_tick| Command::AddNote { track: synth, pitch, start_tick, duration_ticks: EIGHTH, velocity: 96, lyric: Lyric::NONE };
    p.apply(note(C4, 0)).unwrap();
    let deleted_so_the_ids_have_a_gap = p.apply(note(E4, EIGHTH)).unwrap();
    let hidden_beyond_the_shortened_end = 3 * bar + EIGHTH;
    p.apply(note(E4, hidden_beyond_the_shortened_end)).unwrap();
    p.apply(Command::DeleteNotes { notes: deleted_so_the_ids_have_a_gap }).unwrap();
    let bass = p.add_track("Bass");
    let to_the_end_of_bar_3 = 2 * bar;
    let clip = p.add_clip(Clip::midi(to_the_end_of_bar_3, vec![Note::new(36, 0, bar, 110)]).named("Bass"));
    p.place_clip(bass, clip, bar);
    p.apply(Command::SetLength { bars: 3 }).unwrap();
    p.apply(Command::SetLoop { start_tick: bar, end_tick: 2 * bar }).unwrap();
    p.apply(Command::SetTempo { bpm: 97.3 }).unwrap();
    p
}

fn project_with_every_field_set() -> Project {
    let mut p = busy_project();
    let [synth, bass] = [p.tracks()[0].id, p.tracks()[1].id];
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    p.apply(Command::SetKey { key: Some(Key::named(9, "dorian").unwrap()) }).unwrap();
    p.set_track_setting(synth, TrackSetting::Muted(true)).unwrap();
    p.set_track_setting(bass, TrackSetting::Soloed(true)).unwrap();
    p.set_track_setting(bass, TrackSetting::Volume(0.35)).unwrap();
    p.set_track_setting(drums, TrackSetting::ShownOnOthers(false)).unwrap();
    p.set_track_setting(drums, TrackSetting::ShowsOthers(false)).unwrap();
    p.set_others_shown(false);
    p
}

fn saved() -> Value {
    serde_json::from_str(&busy_project().to_file_text()).unwrap()
}

fn refusal(file: &Value) -> String {
    Project::from_file_text(&file.to_string()).unwrap_err().to_string()
}

type Damage = fn(&mut Value);

fn refusal_of(damage: Damage) -> String {
    let mut file = saved();
    damage(&mut file);
    refusal(&file)
}

fn says(from: storage::Speaker, text: &str) -> storage::ChatEntry {
    storage::ChatEntry::said(from, text)
}

#[test]
fn what_is_saved_is_exactly_what_comes_back_even_a_hidden_note() {
    let p = busy_project();
    assert_eq!(p.timeline_notes().len(), 2);
    let back = Project::from_file_text(&p.to_file_text()).unwrap();
    assert_eq!(back, p);
}

#[test]
fn the_demo_saved_is_exactly_what_comes_back() {
    let demo = Project::demo();
    assert_eq!(Project::from_file_text(&demo.to_file_text()).unwrap(), demo);
}

#[test]
fn the_project_file_text_is_unchanged_byte_for_byte() {
    assert_eq!(project_with_every_field_set().to_file_text(), include_str!("../fixtures/project.json"));
}

#[test]
fn the_text_to_save_is_the_project_file_text_and_its_bytes_open_back_in_memory() {
    let p = project_with_every_field_set();

    let text = storage::project_text_to_save(&p).unwrap();

    assert_eq!(text, include_str!("../fixtures/project.json"));
    assert_eq!(storage::project_from_saved_bytes(text.into_bytes()).unwrap(), p);
}

#[test]
fn every_project_fixture_opens_from_its_bytes_in_memory_as_from_its_text() {
    let fixtures = [
        include_str!("../fixtures/project-version-1.json"),
        include_str!("../fixtures/project-version-2.json"),
        include_str!("../fixtures/project-version-3.json"),
        include_str!("../fixtures/project-version-4.json"),
        include_str!("../fixtures/project-version-5.json"),
        include_str!("../fixtures/project-version-6.json"),
        include_str!("../fixtures/project-version-7.json"),
        include_str!("../fixtures/project-version-8.json"),
        include_str!("../fixtures/project-version-9.json"),
        include_str!("../fixtures/project-version-10.json"),
        include_str!("../fixtures/project-version-11.json"),
        include_str!("../fixtures/project-version-12.json"),
        include_str!("../fixtures/project-version-13.json"),
        include_str!("../fixtures/project-version-14.json"),
        include_str!("../fixtures/project-version-15.json"),
        include_str!("../fixtures/project-version-18.json"),
        include_str!("../fixtures/project.json"),
    ];
    for text in fixtures {
        let opened = storage::project_from_saved_bytes(text.as_bytes().to_vec());

        assert!(opened.is_ok(), "{opened:?}");
        assert_eq!(opened, Project::from_file_text(text));
    }
}

#[test]
fn the_master_volume_is_saved_and_comes_back() {
    let mut p = busy_project();
    p.apply(Command::SetMasterVolume { percent: 70 }).unwrap();

    let text = p.to_file_text();

    assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["master_volume"], json!(70));
    assert_eq!(Project::from_file_text(&text).unwrap(), p);
}

#[test]
fn a_file_without_the_master_volume_opens_with_it_at_100_and_it_is_not_written_while_there() {
    let file = saved();

    assert_eq!(file.get("master_volume"), None, "left out while at its default, as ADR 4 asks");
    let opened = Project::from_file_text(&file.to_string()).unwrap();
    assert_eq!(opened.master_volume(), MASTER_AT_REST);
}

#[test]
fn a_version_15_file_with_the_old_reverb_opens_without_it_and_says_what_sent_to_it() {
    let (p, bass) = with_a_bass_track();
    let mut file = saved_json(&p);
    file["version"] = json!(15);
    file["reverb_size"] = json!(80);
    file["reverb_mix"] = json!(101);
    track_in(&mut file, bass)["reverb_send"] = json!(25);
    file["tracks"][0]["reverb_send_curve"] = json!([{ "tick": 0, "value": 40.0 }]);

    let opened = storage::opened_from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.project, p, "the old fields are read and dropped, even one out of range");
    assert_eq!(
        opened.reverb_left_behind.sent,
        [
            SentToTheReverb { strip: StripSending::Track, name: "Synth".into(), amount: 0, changed_over_the_song: true },
            SentToTheReverb { strip: StripSending::Track, name: "Low end".into(), amount: 25, changed_over_the_song: false },
        ]
    );
    let saved_again = opened.project.to_file_text();
    assert!(!saved_again.contains("reverb"), "{saved_again}");
    assert_eq!(storage::opened_from_file_text(&saved_again).unwrap().reverb_left_behind, ReverbLeftBehind::default());
}

#[test]
fn a_file_whose_tracks_sent_nothing_to_the_old_reverb_leaves_nothing_behind() {
    let (p, bass) = with_a_bass_track();
    let mut file = saved_json(&p);
    file["version"] = json!(15);
    file["reverb_size"] = json!(80);
    track_in(&mut file, bass)["reverb_send"] = json!(0);

    let opened = storage::opened_from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.reverb_left_behind.notice(), None);
}

#[test]
fn the_cycle_is_saved_and_opened_under_the_files_old_key_loop() {
    let mut p = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 4 }).unwrap();
    p.apply(Command::SetLoop { start_tick: BAR, end_tick: 3 * BAR }).unwrap();

    let file = saved_json(&p);
    assert_eq!(file["loop"], json!({ "start_tick": BAR, "end_tick": 3 * BAR }));
    assert_eq!(file.get("cycle"), None);

    let mut moved = file.clone();
    moved["loop"] = json!({ "start_tick": 2 * BAR, "end_tick": 4 * BAR });
    assert_eq!(Project::from_file_text(&moved.to_string()).unwrap().loop_range(), (2 * BAR, 4 * BAR));
}

#[test]
fn a_reopened_project_carries_on_as_the_original_would() {
    let mut original = busy_project();
    let mut reopened = Project::from_file_text(&original.to_file_text()).unwrap();
    let track = original.tracks()[0].id;
    let brings_the_hidden_note_back = Command::SetLength { bars: 4 };
    let gets_a_fresh_id_not_the_deleted_ones = Command::AddNote { track, pitch: C4, start_tick: BAR, duration_ticks: EIGHTH, velocity: 80, lyric: Lyric::NONE };
    for p in [&mut original, &mut reopened] {
        p.apply(brings_the_hidden_note_back.clone()).unwrap();
        p.apply(gets_a_fresh_id_not_the_deleted_ones.clone()).unwrap();
    }
    assert_eq!(reopened.timeline_notes().len(), 4);
    assert_eq!(reopened, original);
}

#[test]
fn the_file_is_readable_text_that_names_its_format_and_version() {
    let text = busy_project().to_file_text();
    assert!(text.starts_with(&format!("{{\n  \"format\": \"saw-project\",\n  \"version\": {NEWEST_PROJECT_VERSION},\n")), "{text}");
    assert!(text.contains("\"tempo_bpm\": 97.3"), "{text}");
    assert!(text.contains("\"name\": \"Bass\""), "{text}");
    assert!(text.contains("\"pitch\": 36"), "{text}");
}

#[test]
fn the_undo_history_and_an_open_proposal_are_not_saved() {
    let mut s = new_session();
    let track = s.project().tracks()[0].id;
    s.edit(vec![Command::AddNote { track, pitch: C4, start_tick: 0, duration_ticks: EIGHTH, velocity: 100, lyric: Lyric::NONE }]).unwrap();
    s.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 E4 1/4 v100\n1.2.000 E4 1/4 v100")).unwrap();

    let mut reopened = Session::new(Project::from_file_text(&s.project().to_file_text()).unwrap());
    assert!(reopened.proposal().is_none());
    let as_it_stood_not_as_the_proposal_would_have_made_it = [(C4, 0, EIGHTH, 100)];
    assert_eq!(summary(reopened.project()), as_it_stood_not_as_the_proposal_would_have_made_it);
    assert_eq!(reopened.undo().unwrap(), None);
    assert!(reopened.done_step_ids().is_empty());
}

#[test]
fn a_file_from_a_newer_version_is_refused_as_such_whatever_else_it_holds() {
    let newer = NEWEST_VERSION_READ + 1;
    let mut file = saved();
    file["version"] = json!(newer);
    file["tempo_bpm"] = json!("fast");
    assert_eq!(
        refusal(&file),
        format!("it was made by a newer version of SAW (file format {newer}; this version reads up to {NEWEST_VERSION_READ})")
    );
}

#[test]
fn a_version_1_or_2_file_opens_under_the_newest_version_unchanged() {
    for older in [include_str!("../fixtures/project-version-1.json"), include_str!("../fixtures/project-version-2.json")] {
        let opened = Project::from_file_text(older).unwrap();
        assert_eq!(opened, project_with_every_field_set());
        assert_eq!(opened.to_file_text(), include_str!("../fixtures/project.json"));
    }
}

const FIXTURE_GLIDE_MS: u64 = 180;
const TAKE_RATE: u32 = 44_100;
const TWO_BARS_AT_120_BPM_IN_SECONDS: u64 = 4;
const C2: u8 = C4 - 24;
const E2: u8 = E4 - 24;

fn take_before_the_mixer() -> AudioSource {
    AudioSource::new("audio/take 1.wav", 0, TWO_BARS_AT_120_BPM_IN_SECONDS * u64::from(TAKE_RATE), TAKE_RATE)
}

fn project_from_before_the_mixer() -> Project {
    let mut p = four_four_bars_long(8);
    let bass = p.add_track_playing("Bass", Sound::Bass);
    p.apply(Command::SetGlideTime { track: bass, ms: FIXTURE_GLIDE_MS }).unwrap();
    let riff = p.add_clip(Clip::midi(BAR, vec![quarter_note(C2, 0), quarter_note(E2, BAR / 2)]).named("Riff"));
    p.place(bass, ClipPlacement::at(riff, 0).looping_over(FOUR_BARS));
    let tail = p.add_clip(Clip::midi(2 * BAR, vec![quarter_note(E2, 0), quarter_note(C2, BAR)]).named("Tail"));
    p.place(bass, ClipPlacement { offset_ticks: BAR, ..ClipPlacement::at(tail, FOUR_BARS) });
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    let beat = p.add_clip(Clip::midi(BAR, PADS_BEFORE_THE_RIM_AND_CYMBALS.iter().zip(0..).map(|(pad, i)| Note::new(pad.pitch(), i * EIGHTH, EIGHTH, 100)).collect()).named("Beat"));
    p.place(drums, ClipPlacement::at(beat, 0).looping_over(EIGHT_BARS));
    let vocals = p.add_track_of_kind("Vocals", TrackKind::Audio);
    let take = p.add_clip(Clip::audio(2 * BAR, take_before_the_mixer()).named("Take 1"));
    p.place_clip(vocals, take, 2 * BAR);
    p
}

#[test]
fn a_version_3_file_from_before_the_mixer_opens_under_the_newest_version_unchanged() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-3.json"), 3);

    assert_eq!(opened, project_from_before_the_mixer());
}

#[test]
fn a_version_4_file_from_before_plugins_opens_with_no_instrument_and_no_effects_on_any_track() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-4.json"), 4);

    assert_eq!(opened, project_with_every_field_set());
    for track in opened.tracks() {
        assert_eq!(track.instrument, None, "{}", track.name);
        assert!(track.strip.effects.is_empty(), "{}", track.name);
    }
}

#[test]
fn a_version_5_file_from_before_automation_opens_under_the_newest_version_unchanged() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-5.json"), 5);

    assert_eq!(opened, project_with_every_field_set());
}

#[test]
fn a_version_6_file_from_before_sound_settings_opens_under_the_newest_version_unchanged_with_every_track_at_its_sounds_defaults() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-6.json"), 6);

    assert_eq!(opened, project_with_every_field_set());
    for track in opened.tracks() {
        assert_eq!(track.sound_settings(), track.sound().and_then(Sound::default_settings), "{}", track.name);
    }
}

#[test]
fn a_version_7_file_from_before_folding_opens_under_the_newest_version_unchanged_with_every_track_open() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-7.json"), 7);

    assert_eq!(opened, project_with_every_field_set());
    assert!(opened.tracks().iter().all(|track| !track.folded));
}

#[test]
fn a_version_8_file_from_before_audio_trims_in_frames_opens_under_the_newest_version_unchanged() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-8.json"), 8);

    assert_eq!(opened, project_with_every_field_set());
}

#[test]
fn a_version_9_file_from_before_lyrics_opens_under_the_newest_version_unchanged_with_no_note_sung() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-9.json"), 9);

    assert_eq!(opened, project_with_every_field_set());
    assert!(opened.timeline_notes().iter().all(|note| note.lyric.is_none()));
}

#[test]
fn a_version_10_file_from_before_buses_opens_under_the_newest_version_unchanged() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-10.json"), 10);

    assert_eq!(opened, project_with_every_field_set());
}

#[test]
fn a_version_11_file_from_before_colours_opens_under_the_newest_version_with_colours_in_turn() {
    let opened = opened_saving_again_changed_only_in_its_version_and_colours(include_str!("../fixtures/project-version-11.json"), 11);

    assert_eq!(opened, project_with_every_field_set());
}

#[test]
fn a_version_12_file_from_before_master_effects_opens_under_the_newest_version_unchanged_with_none() {
    let fixture = include_str!("../fixtures/project-version-12.json");
    assert!(fixture.contains("\"version\": 12,"), "{fixture}");
    let opened = Project::from_file_text(fixture).unwrap();
    let mut expected: Value = serde_json::from_str(fixture).unwrap();
    expected["version"] = json!(NEWEST_PROJECT_VERSION);

    assert_eq!(saved_json(&opened), expected);
    assert_eq!(opened, project_with_every_field_set());
    assert_eq!(opened.strip(StripKey::Master).map(|master| master.effects.len()), Some(0));
}

#[test]
fn a_version_13_file_from_before_sends_opens_under_the_newest_version_unchanged_with_none() {
    let fixture = include_str!("../fixtures/project-version-13.json");
    assert!(fixture.contains("\"version\": 13,"), "{fixture}");
    let opened = Project::from_file_text(fixture).unwrap();
    let mut expected: Value = serde_json::from_str(fixture).unwrap();
    expected["version"] = json!(NEWEST_PROJECT_VERSION);

    assert_eq!(saved_json(&opened), expected);
    assert_eq!(opened, project_with_every_field_set());
    assert!(opened.tracks().iter().all(|track| track.strip.sends.is_empty()));
}

#[test]
fn a_version_14_file_from_before_send_curves_opens_under_the_newest_version_unchanged() {
    let fixture = include_str!("../fixtures/project-version-14.json");
    assert!(fixture.contains("\"version\": 14,"), "{fixture}");
    let opened = Project::from_file_text(fixture).unwrap();
    let mut expected: Value = serde_json::from_str(fixture).unwrap();
    expected["version"] = json!(NEWEST_PROJECT_VERSION);

    assert_eq!(saved_json(&opened), expected);
    assert_eq!(opened, project_with_every_field_set());
}

#[test]
fn a_version_15_file_with_the_old_reverb_opens_under_the_newest_version_without_it_and_says_what_sent_to_it() {
    let fixture = include_str!("../fixtures/project-version-15.json");
    assert!(fixture.contains("\"version\": 15,"), "{fixture}");
    let opened = storage::opened_from_saved_bytes(fixture.as_bytes().to_vec()).unwrap();

    assert_eq!(opened.project, project_with_every_field_set());
    assert_eq!(opened.project.to_file_text(), include_str!("../fixtures/project.json"));
    assert_eq!(
        opened.reverb_left_behind.sent,
        [
            SentToTheReverb { strip: StripSending::Track, name: "Synth".into(), amount: 30, changed_over_the_song: false },
            SentToTheReverb { strip: StripSending::Track, name: "Bass".into(), amount: 0, changed_over_the_song: true },
        ]
    );
}

fn opened_saving_again_changed_only_in_its_version_and_colours(fixture: &str, version: u64) -> Project {
    let version_line = format!("\"version\": {version},");
    assert!(fixture.contains(&version_line), "{fixture}");
    let opened = Project::from_file_text(fixture).unwrap();
    let mut saved: Value = serde_json::from_str(&opened.to_file_text()).unwrap();
    for (place, track) in saved["tracks"].as_array_mut().unwrap().iter_mut().enumerate() {
        let colour = track.as_object_mut().unwrap().remove("colour");
        assert_eq!(colour, Some(json!(TrackColour::in_turn(place).word())), "a file from before colours gives its tracks colours in turn");
    }
    let mut fixture: Value = serde_json::from_str(fixture).unwrap();
    fixture["version"] = json!(NEWEST_PROJECT_VERSION);
    assert_eq!(saved, fixture);
    opened
}

const SAVED_PADS: [(u8, Pad); 8] = [
    (36, Pad::Kick),
    (37, Pad::Snare),
    (38, Pad::Clap),
    (39, Pad::LowTom),
    (40, Pad::MidTom),
    (41, Pad::HighTom),
    (42, Pad::ClosedHat),
    (43, Pad::OpenHat),
];
const DRUM_CLIP: u32 = 6;
const DRUM_CLIP_LENGTH: u64 = 2880;
const HIDDEN_HIT: (u8, Pad) = (43, Pad::OpenHat);

fn with_a_hit_on_every_pad_and_one_hidden(fixture: &str) -> String {
    let mut file: Value = serde_json::from_str(fixture).unwrap();
    let hit = |id: usize, pitch: u8, start_tick: u64| json!({ "id": id, "pitch": pitch, "start_tick": start_tick, "duration_ticks": 240, "velocity": 100 });
    let two_a_moment = |i: usize| 240 * (i / 2) as u64;
    let mut hits: Vec<Value> = SAVED_PADS.iter().enumerate().map(|(i, (pitch, _))| hit(i + 1, *pitch, two_a_moment(i))).collect();
    hits.push(hit(SAVED_PADS.len() + 1, HIDDEN_HIT.0, DRUM_CLIP_LENGTH + 240));
    file["clips"].as_array_mut().unwrap().push(json!({ "id": DRUM_CLIP, "length_ticks": DRUM_CLIP_LENGTH, "notes": hits, "next_note_id": SAVED_PADS.len() + 2 }));
    let drums = file["tracks"].as_array_mut().unwrap().iter_mut().find(|t| t["sound"] == "drums").unwrap();
    drums["placements"] = json!([{ "clip": DRUM_CLIP, "start_tick": 0 }]);
    file["next_id"] = json!(DRUM_CLIP + 1);
    file.to_string()
}

fn pads_of_the_drum_clip_opened_from(text: &str) -> Vec<Option<Pad>> {
    let opened = Project::from_file_text(text).unwrap();
    opened.clip(ClipId(DRUM_CLIP)).unwrap().notes().iter().map(|(_, hit)| Pad::at_pitch(hit.pitch)).collect()
}

#[test]
fn a_version_1_or_2_file_opens_with_every_drum_hit_on_the_pad_it_was_saved_on_a_hidden_hit_too() {
    let saved_on: Vec<Option<Pad>> = SAVED_PADS.iter().chain([&HIDDEN_HIT]).map(|(_, pad)| Some(*pad)).collect();
    for (version, fixture) in [(1, include_str!("../fixtures/project-version-1.json")), (2, include_str!("../fixtures/project-version-2.json"))] {
        let text = with_a_hit_on_every_pad_and_one_hidden(fixture);
        assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["version"], version);
        assert_eq!(pads_of_the_drum_clip_opened_from(&text), saved_on, "version {version}");
    }
}

#[test]
fn a_version_1_or_2_file_with_a_beat_opens_into_a_session_marked_as_saved_and_saves_its_hits_on_their_general_midi_notes_as_the_newest_version() {
    let general_midi_notes: Vec<u8> = SAVED_PADS.iter().chain([&HIDDEN_HIT]).map(|(_, pad)| pad.pitch()).collect();
    for fixture in [include_str!("../fixtures/project-version-1.json"), include_str!("../fixtures/project-version-2.json")] {
        let opened = Session::new(Project::from_file_text(&with_a_hit_on_every_pad_and_one_hidden(fixture)).unwrap());
        assert!(!opened.has_unsaved_changes());

        let saved: Value = serde_json::from_str(&opened.project().to_file_text()).unwrap();
        assert_eq!(saved["version"], NEWEST_PROJECT_VERSION);
        let drum_clip = saved["clips"].as_array().unwrap().iter().find(|clip| clip["id"] == DRUM_CLIP).unwrap();
        let pitches: Vec<u64> = drum_clip["notes"].as_array().unwrap().iter().map(|hit| hit["pitch"].as_u64().unwrap()).collect();
        assert_eq!(pitches, general_midi_notes.iter().map(|&pitch| u64::from(pitch)).collect::<Vec<_>>());
    }
}

#[test]
fn a_file_of_the_newest_version_keeps_its_hits_on_the_notes_it_holds() {
    let opened = Project::from_file_text(&project_with_a_hit_on_every_pad().to_file_text()).unwrap();
    assert_eq!(summary(&opened), summary(&project_with_a_hit_on_every_pad()));
}

fn project_with_a_hit_on_every_pad() -> Project {
    let mut p = four_four();
    let drums = p.add_track_playing("Drums", Sound::DrumKit);
    let clip = p.add_clip(Clip::midi(BAR, PADS.iter().zip(0..).map(|(pad, i)| Note::new(pad.pitch(), i * EIGHTH, EIGHTH, 100)).collect()));
    p.place_clip(drums, clip, 0);
    p
}

#[test]
fn clip_names_are_saved_and_come_back_even_names_that_repeat() {
    let mut p = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let bass = p.add_track("Bass");
    for (name, bar) in [("Verse", 0), ("Chorus", 2), ("Verse", 4)] {
        let clip = p.add_clip(Clip::midi(2 * BAR, Vec::new()).named(name));
        p.place_clip(bass, clip, bar * BAR);
    }

    let text = p.to_file_text();
    let back = Project::from_file_text(&text).unwrap();

    assert_eq!(clip_names(&back), [vec!["Synth"], vec!["Verse", "Chorus", "Verse"]]);
    assert_eq!(back, p);
    assert!(text.contains("\"name\": \"Chorus\""), "{text}");
}

#[test]
fn a_version_2_file_without_clip_names_opens_with_each_clip_named_after_its_track() {
    let mut file = saved();
    for clip in file["clips"].as_array_mut().unwrap() {
        clip.as_object_mut().unwrap().remove("name").expect("a clip is saved with its name");
    }

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(clip_names(&opened), [vec!["Synth"], vec!["Bass"]]);
}

#[test]
fn a_clip_whose_saved_name_is_blank_opens_named_after_its_track() {
    let mut file = saved();
    file["clips"][0]["name"] = json!("");
    file["clips"][1]["name"] = json!("   ");

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(clip_names(&opened), [vec!["Synth"], vec!["Bass"]]);
}

#[test]
fn an_over_long_clip_name_is_cut_to_the_longest_a_clip_name_may_be_on_opening() {
    let mut file = saved();
    file["clips"][0]["name"] = json!("ü".repeat(MAX_CLIP_NAME_CHARS + 100));
    file["clips"][1]["name"] = json!("b".repeat(MAX_CLIP_NAME_CHARS));

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(clip_names(&opened), [vec!["ü".repeat(MAX_CLIP_NAME_CHARS)], vec!["b".repeat(MAX_CLIP_NAME_CHARS)]]);
}

#[test]
fn overlapping_placements_a_clip_placed_twice_and_a_clip_placed_on_no_track_are_damaged() {
    let cases: Vec<(&str, Damage, &str)> = vec![
        (
            "overlapping",
            |f| {
                f["next_id"] = json!(7);
                f["clips"].as_array_mut().unwrap().push(json!({"id": 6, "length_ticks": 1000, "notes": [], "next_note_id": 1}));
                f["tracks"][0]["placements"].as_array_mut().unwrap().push(json!({"clip": 6, "start_tick": 5760}));
            },
            "track \"Synth\" has clips that overlap",
        ),
        (
            "placed twice on one track",
            |f| f["tracks"][0]["placements"].as_array_mut().unwrap().push(json!({"clip": 1, "start_tick": 0})),
            "clip 1 is placed twice",
        ),
        (
            "placed twice on two tracks",
            |f| f["tracks"][1]["placements"].as_array_mut().unwrap().push(json!({"clip": 1, "start_tick": 0})),
            "clip 1 is placed twice",
        ),
        ("placed on no track", |f| f["tracks"][1]["placements"] = json!([]), "clip 4 is placed on no track"),
    ];
    for (name, damage, expected) in cases {
        assert_eq!(refusal_of(damage), format!("it is damaged: {expected}"), "{name}");
    }
}

#[test]
fn clips_that_touch_on_one_track_do_not_overlap() {
    let mut file = saved();
    file["next_id"] = json!(7);
    file["clips"].as_array_mut().unwrap().push(json!({"id": 6, "length_ticks": 1000, "notes": [], "next_note_id": 1}));
    file["tracks"][0]["placements"].as_array_mut().unwrap().push(json!({"clip": 6, "start_tick": 11520}));
    assert!(Project::from_file_text(&file.to_string()).is_ok());
}

#[test]
fn text_that_is_not_a_saw_project_is_refused() {
    for text in ["[1, 2, 3]", "{}", "\"a string\"", r#"{"format": "something-else", "version": 1}"#] {
        let error = Project::from_file_text(text).unwrap_err();
        assert_eq!(error, StorageError::NotAProject, "{text}");
    }
    assert_eq!(StorageError::NotAProject.to_string(), "it is not a SAW project");
}

#[test]
fn a_file_cut_short_is_damaged_and_says_at_which_line() {
    let whole = busy_project().to_file_text();
    let cut_short = &whole[..whole.len() / 2];
    let said = Project::from_file_text(cut_short).unwrap_err().to_string();
    assert!(said.starts_with("it is damaged: the project file stops making sense at line "), "{said}");
}

#[test]
fn an_empty_file_is_damaged_and_says_it_is_empty() {
    let said = Project::from_file_text("  \n").unwrap_err().to_string();
    assert_eq!(said, "it is damaged: the project file is empty");
}

#[test]
fn a_field_of_the_wrong_kind_is_damaged_not_laid_out_as_expected() {
    let mut file = saved();
    file["tempo_bpm"] = json!("fast");
    let said = refusal(&file);
    assert!(said.starts_with("it is damaged: the project file is not laid out as expected ("), "{said}");
}

#[test]
fn a_value_saw_does_not_read_must_still_make_sense() {
    let text = serde_json::to_string(&saved()).unwrap();
    let deep = format!("{}1{}", "[".repeat(300), "]".repeat(300));
    for value in [deep.as_str(), r#""\ud800""#, "1e400"] {
        let padded = text.replacen('{', &format!("{{\"padding\":{value},"), 1);
        let said = Project::from_file_text(&padded).unwrap_err().to_string();
        assert!(said.starts_with("it is damaged: the project file stops making sense at line 1, column "), "{value}: {said}");
    }
}

#[test]
fn a_file_naming_a_field_twice_is_damaged_not_laid_out_as_expected() {
    let text = serde_json::to_string(&saved()).unwrap();
    let twice = text.replacen("\"tempo_bpm\":", "\"tempo_bpm\":90.0,\"tempo_bpm\":", 1);
    let said = Project::from_file_text(&twice).unwrap_err().to_string();
    assert_eq!(said, "it is damaged: the project file is not laid out as expected (duplicate field `tempo_bpm`)");
}

#[test]
fn a_file_holding_a_note_past_its_clips_end_opens_with_the_note_hidden_and_saves_it_again_as_it_was() {
    let mut file = saved();
    let clip_length = file["clips"][0]["length_ticks"].as_u64().unwrap();
    file["clips"][0]["notes"][0]["start_tick"] = json!(clip_length + EIGHTH);
    let heard_in_the_file = busy_project().timeline_notes().len();

    let opened = Project::from_file_text(&file.to_string()).expect("a hidden note is no damage");

    let clip = opened.tracks()[0].placements[0].clip;
    assert!(opened.clip(clip).unwrap().notes().iter().any(|(_, n)| n.start_tick == clip_length + EIGHTH));
    assert_eq!(opened.timeline_notes().len(), heard_in_the_file - 1);
    let again: Value = serde_json::from_str(&opened.to_file_text()).unwrap();
    assert_eq!(again, file);
}

#[test]
fn a_damaged_file_is_refused_saying_what_is_wrong() {
    let cases: Vec<(&str, Damage, &str)> = vec![
        ("version", |f| f["version"] = json!(0), "the file format version is not a whole number from 1"),
        ("missing", |f| { f.as_object_mut().unwrap().remove("tracks"); }, "the project file is not laid out as expected (missing field `tracks`)"),
        ("ppq", |f| f["ppq"] = json!(480), "it counts 480 ticks to a quarter note, and SAW counts 960"),
        ("meter", |f| f["time_signature"]["denominator"] = json!(3), "6/3 is not a time signature SAW can use"),
        ("tempo", |f| f["tempo_bpm"] = json!(900.0), "the tempo is 900 bpm; it must be 20 to 300"),
        ("master", |f| f["master_volume"] = json!(101), "the master volume is 101; it must be 0 to 100"),
        ("length", |f| f["length_bars"] = json!(0), "the length is 0 bars; it must be 1 to 999"),
        ("loop", |f| f["loop"]["end_tick"] = json!(1_000_000), "the cycle does not lie inside the project"),
        ("empty loop", |f| f["loop"]["end_tick"] = json!(0), "the cycle does not lie inside the project"),
        ("short loop", |f| f["loop"]["end_tick"] = json!(3_359), "the cycle is 479 ticks long; it must be at least one beat (480 ticks)"),
        ("same id", |f| f["tracks"][1]["id"] = f["tracks"][0]["id"].clone(), "two effects, tracks, buses, clips or sections share the id"),
        ("next id", |f| f["next_id"] = json!(1), "its id counter would give out an id already in use"),
        ("lost clip", |f| f["tracks"][0]["placements"][0]["clip"] = json!(99), "track \"Synth\" places clip 99, which is not in the file"),
        ("pitch", |f| f["clips"][0]["notes"][0]["pitch"] = json!(128), "a note in clip 1 has pitch 128"),
        ("velocity", |f| f["clips"][0]["notes"][0]["velocity"] = json!(200), "a note in clip 1 has velocity 200"),
        ("no length", |f| f["clips"][0]["notes"][0]["duration_ticks"] = json!(0), "a note in clip 1 has no length"),
        ("late note", |f| f["clips"][0]["notes"][0]["start_tick"] = json!(u64::MAX), "a note in clip 1 starts too late"),
        ("note order", |f| f["clips"][0]["notes"][1]["id"] = json!(1), "the notes of clip 1 are not in order of their ids"),
        ("late clip", |f| f["tracks"][0]["placements"][0]["start_tick"] = json!(u64::MAX), "a clip is placed too late or is too long"),
        ("long clip", |f| f["clips"][0]["length_ticks"] = json!(u64::MAX), "a clip is placed too late or is too long"),
        ("far offset", |f| f["tracks"][0]["placements"][0]["offset_ticks"] = json!(u64::MAX), "a clip is placed too late or is too long"),
        ("far loop", |f| f["tracks"][0]["placements"][0]["loop_ticks"] = json!(u64::MAX), "a clip is placed too late or is too long"),
        ("long note", |f| f["clips"][0]["notes"][0]["duration_ticks"] = json!(u64::MAX), "a note in clip 1 has a length that is too long"),
        ("big counter", |f| f["next_id"] = json!(u32::MAX), "its id counter is too large"),
        ("big note counter", |f| f["clips"][0]["next_note_id"] = json!(u32::MAX), "the note counter of clip 1 is too large"),
        ("note counter", |f| f["clips"][0]["next_note_id"] = json!(1), "the note counter of clip 1 would give out an id already in use"),
    ];
    for (name, damage, expected) in cases {
        let said = refusal_of(damage);
        assert!(said.starts_with("it is damaged: "), "{name}: {said}");
        assert!(said.contains(expected), "{name}: {said}");
    }
}

#[test]
fn a_file_with_several_faults_is_refused_for_the_first_rule_checked() {
    let cases: Vec<(&str, Damage, &str)> = vec![
        ("ppq, meter", |f| { f["ppq"] = json!(480); f["time_signature"]["denominator"] = json!(3); }, "it counts 480 ticks to a quarter note, and SAW counts 960"),
        ("meter, tempo", |f| { f["time_signature"]["denominator"] = json!(3); f["tempo_bpm"] = json!(900.0); }, "6/3 is not a time signature SAW can use: 1 to 32 beats of a half, quarter, eighth or sixteenth note"),
        ("tempo, length", |f| { f["tempo_bpm"] = json!(900.0); f["length_bars"] = json!(0); }, "the tempo is 900 bpm; it must be 20 to 300"),
        ("length, loop", |f| { f["length_bars"] = json!(0); f["loop"]["end_tick"] = json!(0); }, "the length is 0 bars; it must be 1 to 999"),
        ("loop, id counter", |f| { f["loop"]["end_tick"] = json!(0); f["next_id"] = json!(u32::MAX); }, "the cycle does not lie inside the project"),
        ("id counter, reach", |f| { f["next_id"] = json!(u32::MAX); f["clips"][0]["length_ticks"] = json!(u64::MAX); }, "its id counter is too large"),
        ("reach, shared id", |f| { f["clips"][0]["length_ticks"] = json!(u64::MAX); f["tracks"][1]["id"] = f["tracks"][0]["id"].clone(); }, "a clip is placed too late or is too long"),
        ("shared id, clip", |f| { f["tracks"][1]["id"] = f["tracks"][0]["id"].clone(); f["clips"][0]["notes"][0]["pitch"] = json!(128); }, "two effects, tracks, buses, clips or sections share the id 2"),
        ("ids in file order", |f| { f["next_id"] = json!(3); f["clips"][1]["id"] = f["tracks"][0]["id"].clone(); }, "its id counter would give out an id already in use"),
        ("clip, track", |f| { f["clips"][0]["notes"][0]["pitch"] = json!(128); f["tracks"][0]["name"] = json!(""); }, "a note in clip 1 has pitch 128"),
        ("note order, pitch", |f| { f["clips"][0]["notes"][1]["id"] = json!(1); f["clips"][0]["notes"][1]["pitch"] = json!(128); }, "the notes of clip 1 are not in order of their ids"),
        ("pitch, velocity", |f| { f["clips"][0]["notes"][0]["pitch"] = json!(128); f["clips"][0]["notes"][0]["velocity"] = json!(200); }, "a note in clip 1 has pitch 128"),
        ("velocity, no length", |f| { f["clips"][0]["notes"][0]["velocity"] = json!(200); f["clips"][0]["notes"][0]["duration_ticks"] = json!(0); }, "a note in clip 1 has velocity 200"),
        ("no length, late note", |f| { f["clips"][0]["notes"][0]["duration_ticks"] = json!(0); f["clips"][0]["notes"][0]["start_tick"] = json!(u64::MAX); }, "a note in clip 1 has no length"),
        ("long note, late note", |f| { f["clips"][0]["notes"][0]["duration_ticks"] = json!(u64::MAX); f["clips"][0]["notes"][0]["start_tick"] = json!(u64::MAX); }, "a note in clip 1 has a length that is too long"),
        ("late note, note counter", |f| { f["clips"][0]["notes"][0]["start_tick"] = json!(u64::MAX); f["clips"][0]["next_note_id"] = json!(u32::MAX); }, "a note in clip 1 starts too late"),
        ("earlier clip, later clip", |f| { f["clips"][0]["next_note_id"] = json!(1); f["clips"][1]["notes"][0]["pitch"] = json!(128); }, "the note counter of clip 1 would give out an id already in use"),
        ("note counter, track", |f| { f["clips"][0]["next_note_id"] = json!(1); f["tracks"][0]["name"] = json!(""); }, "the note counter of clip 1 would give out an id already in use"),
        ("same name, lost clip", |f| { f["tracks"][1]["name"] = json!("Synth"); f["tracks"][1]["placements"][0]["clip"] = json!(99); }, "two tracks are called \"Synth\""),
        ("lost clip, volume", |f| { f["tracks"][0]["placements"][0]["clip"] = json!(99); f["tracks"][0]["volume"] = json!(1.5); }, "track \"Synth\" places clip 99, which is not in the file"),
        ("volume, sound", |f| { f["tracks"][0]["volume"] = json!(1.5); f["tracks"][0]["sound"] = json!("theremin"); }, "track \"Synth\" has a volume of 1.5, which is not from 0 to 1"),
        ("sound, key", |f| { f["tracks"][1]["sound"] = json!("theremin"); f["key"] = json!({ "root": 12, "scale": "major" }); }, "track \"Bass\" has the sound \"theremin\", which this version of SAW does not have"),
        ("pads, key", |f| { f["tracks"][0]["sound"] = json!("drums"); f["clips"][0]["notes"][0]["pitch"] = json!(67); f["key"] = json!({ "root": 12, "scale": "major" }); }, "drum track \"Synth\" has a note of pitch 67, which is none of the kit's pads"),
        ("earlier track, later track", |f| { f["tracks"][0]["volume"] = json!(1.5); f["tracks"][1]["name"] = json!(""); }, "track \"Synth\" has a volume of 1.5, which is not from 0 to 1"),
        ("track, key", |f| { f["tracks"][0]["name"] = json!(""); f["key"] = json!({ "root": 12, "scale": "major" }); }, "track 2 has no name"),
    ];
    for (name, damage, expected) in cases {
        assert_eq!(refusal_of(damage), format!("it is damaged: {expected}"), "{name}");
    }
}

#[test]
fn a_track_and_a_clip_may_not_share_an_id() {
    let mut file = saved();
    file["clips"][0]["id"] = file["tracks"][0]["id"].clone();
    assert_eq!(refusal(&file), "it is damaged: two effects, tracks, buses, clips or sections share the id 2");
}

#[test]
fn a_clips_note_ids_count_from_1() {
    let mut file = saved();
    file["clips"][0]["notes"][0]["id"] = json!(0);
    assert_eq!(refusal(&file), "it is damaged: the notes of clip 1 are not in order of their ids");
}

fn refusal_to_open_a_project_file_holding(contents: &[u8]) -> StorageError {
    storage::project_from_saved_bytes(contents.to_vec()).unwrap_err()
}

#[test]
fn a_project_file_that_is_not_text_is_damaged() {
    assert_eq!(
        refusal_to_open_a_project_file_holding(&[0xff, 0xfe, 0x00]).to_string(),
        "it is damaged: the project file is not text"
    );
}

#[test]
fn a_project_file_from_a_newer_version_is_refused_as_newer() {
    let mut newer = saved();
    newer["version"] = json!(NEWEST_VERSION_READ + 1);
    assert_eq!(refusal_to_open_a_project_file_holding(newer.to_string().as_bytes()), StorageError::NewerVersion { found: NEWEST_VERSION_READ + 1, supported: NEWEST_VERSION_READ });
}

mod chat {
    use super::*;
    use std::time::{Duration, SystemTime};

    use common::QUARTER;
    use saw_core::storage::{ChatEntry, ChatPicture, ChatSummary, ChecklistStepState, Lyrics, LyricsCard, LyricsSection, LyricsVersion, PastChecklist, PastChecklistStep, PastKindOfChange, PastProposal, PastSettingsChange, PastTrackChange, Speaker};
    use saw_core::{SetAside, Transform, TransformTarget};

    fn kind(kind: &str, notes: u32) -> PastKindOfChange {
        PastKindOfChange { kind: kind.to_string(), notes }
    }

    fn rows_of_the_busy_take() -> Vec<PastTrackChange> {
        vec![
            PastTrackChange { name: "Bass “low”".to_string(), notes: 8, kinds: vec![kind("new", 8)], summary: String::new() },
            PastTrackChange { name: "Drums".to_string(), notes: 4, kinds: vec![kind("moved", 3), kind("louder", 2)], summary: String::new() },
        ]
    }

    fn conversation_with_every_kind_of_entry_and_card() -> Vec<ChatEntry> {
        with_the_busy_take_broken_down_as(rows_of_the_busy_take())
    }

    fn as_version_1_saved_it() -> Vec<ChatEntry> {
        with_the_busy_take_broken_down_as(Vec::new())
    }

    fn with_the_busy_take_broken_down_as(tracks: Vec<PastTrackChange>) -> Vec<ChatEntry> {
        vec![
            says(Speaker::User, "make it busier\nand a bit faster"),
            ChatEntry {
                proposal: Some(PastProposal::Accepted { variation: Some("Busy".to_string()), added: 12, undone: false, tracks, left_out: Vec::new(), id: None }),
                settings: vec![
                    PastSettingsChange { changes: vec!["Tempo 120 → 126 bpm".to_string()], undone: false },
                    PastSettingsChange { changes: vec!["Length 4 → 8 bars".to_string()], undone: true },
                ],
                ..says(Speaker::Claude, "Here are two takes; “quoted” text survives.")
            },
            ChatEntry { proposal: Some(PastProposal::Discarded), ..says(Speaker::Claude, "Another go.") },
            ChatEntry {
                proposal: Some(PastProposal::Accepted { variation: None, added: 1, undone: true, tracks: Vec::new(), left_out: Vec::new(), id: None }),
                ..says(Speaker::Claude, "One note.")
            },
            says(Speaker::Notice, "The reply was cut off before it finished."),
        ]
    }

    #[test]
    fn the_chat_file_is_readable_text_that_names_its_format_and_version() {
        let text = common::chat_text(&conversation_with_every_kind_of_entry_and_card(), &[]).unwrap();
        assert!(text.starts_with("{\n  \"format\": \"saw-chat\",\n  \"version\": 5,\n"), "{text}");
        assert!(text.contains("\"from\": \"user\""), "{text}");
        assert!(text.contains("\"outcome\": \"accepted\""), "{text}");
        assert!(text.contains("\"outcome\": \"discarded\""), "{text}");
        assert!(text.contains("Tempo 120 → 126 bpm"), "{text}");
    }

    fn kept_for_the_fixture() -> Vec<SetAside> {
        let (p, _) = common::project_with(vec![Note::new(C4, 0, QUARTER, 100), Note::new(E4, QUARTER, QUARTER, 100)]);
        let mut s = Session::new(p);
        s.transform_notes(TransformTarget::Bars { track: "Synth", start_bar: 3, end_bar: 3, pitches: "" }, Transform::Transpose { semitones: 2 }).unwrap();
        s.reject();
        let busy = NotesWrite { variation: Some("Busy"), ..NotesWrite::new("Synth", 4, 4, "4.1.000 G4 1/8 v100") };
        let id = s.write_notes(busy).unwrap().id;
        s.write_notes(NotesWrite { variation: Some("Sparse"), into: Some(id), ..NotesWrite::new("Synth", 4, 4, "4.3.000 C5 1/4 v80") }).unwrap();
        assert!(s.pick_variation(id, None, 1));
        let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_764_590_400);
        s.set_aside_to_save(when).into_iter().map(|kept| SetAside { set_aside_at: when, ..kept }).collect()
    }

    fn conversation_with_a_card_whose_proposal_is_kept(kept: &[SetAside]) -> Vec<ChatEntry> {
        let mut conversation = conversation_with_every_kind_of_entry_and_card();
        let card = PastProposal::SetAside { id: kept[0].proposal.id };
        conversation.push(ChatEntry { proposal: Some(card), ..says(Speaker::Claude, "Two takes on bar 4.") });
        conversation
    }

    #[test]
    fn an_accepted_cards_track_summaries_are_saved_and_come_back() {
        let mut tracks = rows_of_the_busy_take();
        tracks[0].summary = "Eighth-note roots, low under the chords.".to_string();
        let conversation = with_the_busy_take_broken_down_as(tracks);

        let text = common::chat_text(&conversation, &[]).unwrap();

        assert!(text.contains("\"summary\": \"Eighth-note roots, low under the chords.\""));
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, conversation);
    }

    fn a_reply_that_took_steps() -> ChatEntry {
        let steps = vec!["Read bars 1 to 4".to_string(), "Wrote Drums, bars 1 to 16".to_string()];
        ChatEntry { steps, ..says(Speaker::Claude, "Drums are in.") }
    }

    #[test]
    fn a_replys_steps_are_saved_and_come_back() {
        let mut conversation = conversation_with_every_kind_of_entry_and_card();
        conversation.push(a_reply_that_took_steps());

        let text = common::chat_text(&conversation, &[]).unwrap();

        assert!(text.contains("\"Wrote Drums, bars 1 to 16\""));
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, conversation);
    }

    fn a_question_with_pictures() -> ChatEntry {
        let pictures = vec![
            ChatPicture { media_type: "image/png".to_string(), data: "iVBORw0KGgo=".to_string() },
            ChatPicture { media_type: "image/jpeg".to_string(), data: "/9j/4AAQ".to_string() },
        ];
        ChatEntry { pictures, ..says(Speaker::User, "what plugin is this?") }
    }

    #[test]
    fn a_messages_pictures_are_saved_with_it_and_come_back() {
        let mut conversation = conversation_with_every_kind_of_entry_and_card();
        conversation.push(a_question_with_pictures());

        let text = common::chat_text(&conversation, &[]).unwrap();
        assert!(text.contains("\"mediaType\": \"image/png\""), "{text}");
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, conversation);
    }

    #[test]
    fn a_message_without_pictures_saves_no_pictures_field() {

        let text = common::chat_text(&[says(Speaker::User, "hello")], &[]).unwrap();

        assert!(!text.contains("pictures"));
    }

    fn step(step: &str, state: ChecklistStepState) -> PastChecklistStep {
        PastChecklistStep { step: step.to_string(), state }
    }

    fn a_reply_with_its_checklist() -> ChatEntry {
        let checklist = PastChecklist {
            title: "Building the verse".to_string(),
            steps: vec![step("Drums", ChecklistStepState::Done), step("Bass", ChecklistStepState::NotStarted), step("Chords", ChecklistStepState::NotStarted)],
        };
        ChatEntry { checklist: Some(checklist), ..says(Speaker::Claude, "Drums are in; I stopped before the bass.") }
    }

    #[test]
    fn a_replys_checklist_is_saved_with_it_and_comes_back_as_it_last_stood() {
        let mut conversation = conversation_with_every_kind_of_entry_and_card();
        conversation.push(a_reply_with_its_checklist());

        let text = common::chat_text(&conversation, &[]).unwrap();
        assert!(text.contains("\"state\": \"not_started\""), "{text}");
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, conversation);
    }

    #[test]
    fn a_reply_without_a_checklist_saves_no_checklist_field() {

        let text = common::chat_text(&[says(Speaker::Claude, "Done.")], &[]).unwrap();

        assert!(!text.contains("checklist"));
    }

    fn an_outside_apps_entry() -> ChatEntry {
        let card = PastSettingsChange { changes: vec!["Tempo 120 → 90 bpm".to_string()], undone: false };
        ChatEntry { app: Some("Cursor".to_string()), settings: vec![card], ..says(Speaker::Notice, "From Cursor") }
    }

    #[test]
    fn an_outside_apps_entry_keeps_the_apps_name() {
        let mut conversation = conversation_with_every_kind_of_entry_and_card();
        conversation.push(an_outside_apps_entry());

        let text = common::chat_text(&conversation, &[]).unwrap();

        assert!(text.contains("\"app\": \"Cursor\""));
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, conversation);
    }

    #[test]
    fn a_chat_saved_before_outside_apps_opens_with_no_apps_named() {
        let text = include_str!("../fixtures/chat-v3.json");

        let opened = common::chat_opened_from(text).unwrap();

        assert!(!opened.entries.is_empty());
        assert!(opened.entries.iter().all(|entry| entry.app.is_none()));
    }

    fn lyrics(title: &str, chorus: &[&str]) -> Lyrics {
        let section = |name: &str, lines: &[&str]| LyricsSection { name: name.to_string(), lines: lines.iter().map(|line| line.to_string()).collect() };
        Lyrics { title: title.to_string(), sections: vec![section("Verse", &["Late train home", ""]), section("Chorus", chorus)] }
    }

    fn kept(id: u32, made: u64, claudes: Lyrics, versions: &[(u64, Lyrics)]) -> LyricsCard {
        let versions: Vec<LyricsVersion> = versions.iter().map(|(saved, lyrics)| LyricsVersion { saved: *saved, lyrics: lyrics.clone() }).collect();
        let yours = versions.last().map_or_else(|| claudes.clone(), |version| version.lyrics.clone());
        LyricsCard { id, made, claudes: Some(claudes), yours, versions }
    }

    fn the_users_own(id: u32, made: u64, versions: &[(u64, Lyrics)]) -> LyricsCard {
        let versions: Vec<LyricsVersion> = versions.iter().map(|(saved, lyrics)| LyricsVersion { saved: *saved, lyrics: lyrics.clone() }).collect();
        let yours = versions.last().map_or_else(|| lyrics("Untitled", &[""]), |version| version.lyrics.clone());
        LyricsCard { id, made, claudes: None, yours, versions }
    }

    fn version_written(text: &str) -> Value {
        serde_json::from_str::<Value>(text).unwrap()["version"].clone()
    }

    #[test]
    fn a_card_the_user_started_is_saved_with_no_words_of_claudes_and_comes_back() {
        let lyrics = [lyrics_edited_twice(), the_users_own(8, 1_765_401_000_000, &[(1_765_401_000_000, lyrics("My Own", &["Mine"]))])];

        let text = storage::chat_text_to_save(&[a_reply_showing_lyrics(7)], &lyrics, None, &[]).unwrap();

        let saved: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(saved["lyrics"][1].get("claudes"), None);
        assert!(saved["lyrics"][0].get("claudes").is_some());
        assert_eq!(common::chat_opened_from(&text).unwrap().lyrics, lyrics.to_vec());
    }

    #[test]
    fn a_chat_holding_a_card_the_user_started_is_written_as_version_6_so_an_older_saw_refuses_it_rather_than_call_it_claudes() {
        let users = [the_users_own(1, 0, &[])];

        let text = storage::chat_text_to_save(&[], &users, None, &[]).unwrap();

        assert_eq!(version_written(&text), 6);
    }

    #[test]
    fn a_chat_whose_cards_are_all_claudes_is_still_written_as_version_5_so_an_older_saw_opens_it() {
        let text = storage::chat_text_to_save(&[a_reply_showing_lyrics(7)], &[lyrics_edited_twice()], None, &[]).unwrap();
        assert_eq!(version_written(&text), 5);
        assert_eq!(version_written(&storage::chat_text_to_save(&[], &[], None, &[]).unwrap()), 5);
    }

    fn lyrics_edited_twice() -> LyricsCard {
        let edits = [(1_765_400_000_000, lyrics("Night Line", &["Hold on, “hold” on"])), (1_765_400_060_000, lyrics("Night Line", &["Hold on tight"]))];
        kept(7, 1_765_399_000_000, lyrics("Night Line", &["Hold on"]), &edits)
    }

    fn a_reply_showing_lyrics(id: u32) -> ChatEntry {
        ChatEntry { lyrics: vec![id], ..says(Speaker::Claude, "Here are some words.") }
    }

    #[test]
    fn the_projects_lyrics_are_saved_with_every_version_and_come_back() {
        let mut conversation = conversation_with_every_kind_of_entry_and_card();
        conversation.push(a_reply_showing_lyrics(7));
        let lyrics = [lyrics_edited_twice(), kept(8, 1_765_401_000_000, lyrics("Day Line", &["Let go"]), &[])];

        let text = storage::chat_text_to_save(&conversation, &lyrics, None, &[]).unwrap();

        assert!(text.contains("\"Hold on, “hold” on\""));
        let opened = common::chat_opened_from(&text).unwrap();
        assert_eq!((opened.entries, opened.lyrics), (conversation, lyrics.to_vec()));
    }

    fn a_summary_of(covers: u32) -> ChatSummary {
        ChatSummary { text: "They wrote a bass line in D minor.".to_string(), covers }
    }

    #[test]
    fn the_summary_claude_was_given_is_saved_with_the_conversation_and_comes_back() {
        let conversation = conversation_with_every_kind_of_entry_and_card();

        let text = storage::chat_text_to_save(&conversation, &[], Some(&a_summary_of(2)), &[]).unwrap();

        assert_eq!(common::chat_opened_from(&text).unwrap().summary, Some(a_summary_of(2)));
    }

    #[test]
    fn a_chat_file_saved_before_summaries_opens_with_none() {
        let text = storage::chat_text_to_save(&conversation_with_every_kind_of_entry_and_card(), &[], None, &[]).unwrap();

        assert_eq!(serde_json::from_str::<Value>(&text).unwrap().get("summary"), None);
        assert_eq!(common::chat_opened_from(&text).unwrap().summary, None);
    }

    #[test]
    fn a_summary_standing_for_more_messages_than_were_saved_is_left_out() {
        let conversation = conversation_with_every_kind_of_entry_and_card();
        let more_than_saved = u32::try_from(conversation.len()).unwrap() + 1;

        let text = storage::chat_text_to_save(&conversation, &[], Some(&a_summary_of(more_than_saved)), &[]).unwrap();

        assert_eq!(common::chat_opened_from(&text).unwrap().summary, None);
    }

    #[test]
    fn the_lyrics_stay_when_the_conversation_is_cleared() {
        let text = storage::chat_text_to_save(&[], &[lyrics_edited_twice()], None, &[]).unwrap();

        let opened = common::chat_opened_from(&text).unwrap();
        assert_eq!((opened.entries, opened.lyrics), (Vec::new(), vec![lyrics_edited_twice()]));
    }

    #[test]
    fn two_lyrics_cards_with_one_number_are_not_saved_and_not_opened() {
        let twice = [lyrics_edited_twice(), lyrics_edited_twice()];

        let error = storage::chat_text_to_save(&[], &twice, None, &[]).unwrap_err();
        assert!(error.to_string().contains("two lyrics cards have the same number"), "{error}");

        let file = json!({ "format": "saw-chat", "version": 4, "entries": [], "lyrics": twice });
        let text = serde_json::to_string(&file).unwrap();
        let error = common::chat_opened_from(&text).unwrap_err();
        assert!(error.to_string().contains("two lyrics cards have the same number"), "{error}");
    }

    #[test]
    fn a_chat_saved_before_lyrics_opens_with_none() {
        let text = include_str!("../fixtures/chat-v3.json");

        let opened = common::chat_opened_from(text).unwrap();

        assert!(!opened.entries.is_empty());
        assert!(opened.entries.iter().all(|entry| entry.lyrics.is_empty()));
        assert!(opened.lyrics.is_empty());
    }

    #[test]
    fn each_line_of_every_version_of_the_lyrics_counts_toward_what_a_chat_file_may_hold() {
        let the_card_and_two_sections_three_times = 1 + 2 * 3 + 1;
        let lines_of = |count: usize| {
            let lines: Vec<String> = vec![String::new(); count];
            let words = Lyrics { title: String::new(), sections: vec![LyricsSection { name: String::new(), lines }, LyricsSection { name: String::new(), lines: Vec::new() }] };
            [kept(1, 0, words.clone(), &[(0, words)])]
        };
        let most = (storage::MAX_CHAT_ITEMS - the_card_and_two_sections_three_times) / 3;
        let text = storage::chat_text_to_save(&[], &lines_of(most), None, &[]).unwrap();
        assert!(common::chat_opened_from(&text).is_ok());

        let error = storage::chat_text_to_save(&[], &lines_of(most + 1), None, &[]).unwrap_err();
        assert!(error.to_string().contains("holds more than the 50000"), "{error}");
        let file = json!({ "format": "saw-chat", "version": 4, "entries": [], "lyrics": lines_of(most + 1) });
        let text = serde_json::to_string(&file).unwrap();
        assert_eq!(common::chat_opened_from(&text).unwrap_err().to_string(), HELD);
    }

    #[test]
    fn a_chat_saved_before_step_lists_opens_with_none() {
        let text = include_str!("../fixtures/chat-v2.json");

        let opened = common::chat_opened_from(text).unwrap();

        assert!(!opened.entries.is_empty());
        assert!(opened.entries.iter().all(|entry| entry.steps.is_empty()));
    }

    #[test]
    fn a_checklist_and_each_of_its_steps_count_toward_what_a_chat_file_may_hold() {
        let the_entry_and_its_checklist = 2;
        let steps_of = |count: usize| {
            let checklist = PastChecklist { title: "Long".to_string(), steps: vec![step("", ChecklistStepState::NotStarted); count] };
            vec![ChatEntry { checklist: Some(checklist), ..says(Speaker::Claude, "") }]
        };
        let text = written_by_hand(&steps_of(storage::MAX_CHAT_ITEMS - the_entry_and_its_checklist));
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, steps_of(storage::MAX_CHAT_ITEMS - the_entry_and_its_checklist));

        let text = written_by_hand(&steps_of(storage::MAX_CHAT_ITEMS - the_entry_and_its_checklist + 1));
        assert_eq!(common::chat_opened_from(&text).unwrap_err().to_string(), HELD);
    }

    #[test]
    fn each_step_counts_toward_what_a_chat_file_may_hold() {
        let the_entry = 1;
        let steps_of = |count: usize| vec![ChatEntry { steps: vec![String::new(); count], ..says(Speaker::Claude, "") }];
        let text = written_by_hand(&steps_of(storage::MAX_CHAT_ITEMS - the_entry));
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, steps_of(storage::MAX_CHAT_ITEMS - the_entry));

        let text = written_by_hand(&steps_of(storage::MAX_CHAT_ITEMS - the_entry + 1));
        assert_eq!(common::chat_opened_from(&text).unwrap_err().to_string(), HELD);
    }

    #[test]
    fn a_chat_saved_before_summaries_opens_with_none_on_its_cards_and_its_set_aside_proposals() {
        let text = include_str!("../fixtures/chat-v2.json");

        let opened = common::chat_opened_from(text).unwrap();

        let card_summaries = opened.entries.iter().filter_map(|entry| match &entry.proposal {
            Some(PastProposal::Accepted { tracks, .. }) => Some(tracks.iter().map(|row| row.summary.clone())),
            _ => None,
        });
        let kept_summaries = opened.set_aside.iter().flat_map(|kept| &kept.proposal.variations).flat_map(|variation| variation.parts.iter().map(|part| part.summary.clone()));
        assert!(card_summaries.flatten().chain(kept_summaries).all(|summary| summary.is_empty()));
        assert!(!opened.set_aside.is_empty());
    }

    #[test]
    fn the_chat_file_text_is_unchanged_byte_for_byte() {
        let kept = kept_for_the_fixture();
        let text = storage::chat_text_to_save(&conversation_with_a_card_whose_proposal_is_kept(&kept), &[], None, &kept).unwrap();
        assert_eq!(text, include_str!("../fixtures/chat-v5.json"));
    }

    #[test]
    fn version_2_3_and_4_chat_files_open_as_version_5_holds_them() {
        let [v2, v3, v4, v5] = [
            include_str!("../fixtures/chat-v2.json"),
            include_str!("../fixtures/chat-v3.json"),
            include_str!("../fixtures/chat-v4.json"),
            include_str!("../fixtures/chat-v5.json"),
        ]
        .map(|text| chat_opened_in_memory(text).unwrap());
        assert_eq!(v2, v5);
        assert_eq!(v3, v5);
        assert_eq!(v4, v5);
    }

    const WRITTEN_AT: std::time::SystemTime = std::time::SystemTime::UNIX_EPOCH;

    fn chat_opened_in_memory(text: &str) -> Result<storage::SavedChat, StorageError> {
        storage::chat_from_saved_bytes(text.as_bytes().to_vec(), WRITTEN_AT, &std::collections::HashSet::new())
    }

    fn opened_from(text: &str) -> Result<Vec<ChatEntry>, StorageError> {
        chat_opened_in_memory(text).map(|saved| saved.entries)
    }

    #[test]
    fn a_version_1_chat_file_opens_to_the_same_entries() {
        assert_eq!(opened_from(include_str!("../fixtures/chat.json")).unwrap(), as_version_1_saved_it());
    }

    #[test]
    fn a_version_1_card_reads_without_rows_as_its_total_only() {
        let opened = opened_from(include_str!("../fixtures/chat.json")).unwrap();
        let Some(PastProposal::Accepted { added, tracks, .. }) = &opened[1].proposal else {
            panic!("{opened:?}")
        };
        assert_eq!((*added, tracks.as_slice()), (12, [].as_slice()));
    }

    #[test]
    fn a_version_2_card_keeps_each_tracks_name_as_proposed_and_its_kinds_of_change() {
        let opened = opened_from(include_str!("../fixtures/chat-v2.json")).unwrap();
        let Some(PastProposal::Accepted { tracks, .. }) = &opened[1].proposal else {
            panic!("{opened:?}")
        };
        assert_eq!(tracks, &rows_of_the_busy_take());
    }

    #[test]
    fn a_row_without_its_name_count_or_kinds_is_damage() {
        let card = |row: &str| {
            format!(
                r#"{{"format": "saw-chat", "version": 2, "entries": [
                    {{"from": "claude", "text": "Here.", "proposal": {{"outcome": "accepted", "variation": null, "added": 2, "undone": false, "tracks": [{row}]}}}}
                ]}}"#
            )
        };
        let whole = r#"{"name": "Bass", "notes": 2, "kinds": [{"kind": "new", "notes": 2}]}"#;
        assert!(opened_from(&card(whole)).is_ok());
        for half in [
            r#"{"notes": 2, "kinds": []}"#,
            r#"{"name": "Bass", "kinds": []}"#,
            r#"{"name": "Bass", "notes": 2}"#,
            r#"{"name": "Bass", "notes": 2, "kinds": [{"kind": "new"}]}"#,
        ] {
            let error = opened_from(&card(half)).unwrap_err();
            assert!(error.to_string().starts_with("it is damaged: the chat file is not laid out as expected ("), "{half}: {error}");
        }
    }

    #[test]
    fn a_chat_file_from_a_newer_saw_is_refused_with_the_newer_version_words() {
        let error = opened_from(r#"{"format": "saw-chat", "version": 7, "entries": []}"#).unwrap_err();
        assert_eq!(
            error.to_string(),
            "it was made by a newer version of SAW (file format 7; this version reads up to 6)"
        );
    }

    fn one_card_of(changes: usize) -> Vec<ChatEntry> {
        let card = PastSettingsChange { changes: vec![String::new(); changes], undone: false };
        vec![ChatEntry { settings: vec![card], ..says(Speaker::Claude, "") }]
    }

    fn written_by_hand(entries: &[ChatEntry]) -> String {
        let file = json!({ "format": "saw-chat", "version": 2, "entries": entries });
        serde_json::to_string(&file).unwrap()
    }

    const HELD: &str = "it could not be read: the chat file holds more than the 50000 messages, cards, changes and notes SAW shows";

    #[test]
    fn a_chat_file_holding_more_than_saw_shows_is_refused_and_one_holding_as_much_opens() {
        let the_entry_and_its_card = 2;
        let as_much = one_card_of(storage::MAX_CHAT_ITEMS - the_entry_and_its_card);
        let text = written_by_hand(&as_much);
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, as_much);

        let text = written_by_hand(&one_card_of(storage::MAX_CHAT_ITEMS - the_entry_and_its_card + 1));
        assert_eq!(common::chat_opened_from(&text).unwrap_err().to_string(), HELD);

        let text = written_by_hand(&vec![says(Speaker::User, ""); storage::MAX_CHAT_ITEMS + 1]);
        assert_eq!(common::chat_opened_from(&text).unwrap_err().to_string(), HELD);
    }

    fn one_accepted_card_of(rows: usize, kinds_in_the_first: usize) -> Vec<ChatEntry> {
        let row = PastTrackChange { name: String::new(), notes: 0, kinds: Vec::new(), summary: String::new() };
        let mut tracks = vec![row; rows];
        tracks[0].kinds = vec![kind("new", 0); kinds_in_the_first];
        let proposal = PastProposal::Accepted { variation: None, added: 0, undone: false, tracks, left_out: Vec::new(), id: None };
        vec![ChatEntry { proposal: Some(proposal), ..says(Speaker::Claude, "") }]
    }

    #[test]
    fn each_row_of_a_card_and_each_kind_in_it_counts_toward_what_saw_shows() {
        let the_entry = 1;
        let as_much_in_rows = one_accepted_card_of(storage::MAX_CHAT_ITEMS - the_entry, 0);
        let text = written_by_hand(&as_much_in_rows);
        assert_eq!(common::chat_opened_from(&text).unwrap().entries, as_much_in_rows);

        let text = written_by_hand(&one_accepted_card_of(storage::MAX_CHAT_ITEMS - the_entry + 1, 0));
        assert_eq!(common::chat_opened_from(&text).unwrap_err().to_string(), HELD);

        let the_entry_and_its_row = 2;
        let text = written_by_hand(&one_accepted_card_of(1, storage::MAX_CHAT_ITEMS - the_entry_and_its_row + 1));
        assert_eq!(common::chat_opened_from(&text).unwrap_err().to_string(), HELD);
    }

    #[test]
    fn a_chat_file_that_cannot_be_understood_is_refused_saying_why() {
        let with_file = |contents: &str| common::chat_opened_from(contents).unwrap_err();

        let cut_short = with_file("{\n  \"format\": \"saw-chat\",\n  \"vers");
        assert!(cut_short.to_string().starts_with("it is damaged: the chat file stops making sense at line "), "{cut_short}");
        assert_eq!(
            with_file(r#"{"format": "saw-project", "version": 1}"#).to_string(),
            "it is damaged: the chat file is not a SAW chat file"
        );
        assert_eq!(
            with_file(r#"{"format": "saw-chat", "version": 7, "entries": "whatever"}"#),
            StorageError::NewerVersion { found: 7, supported: 6 }
        );
        let odd = with_file(r#"{"format": "saw-chat", "version": 1, "entries": [{"from": "nobody", "text": "hi"}]}"#);
        assert!(odd.to_string().starts_with("it is damaged: the chat file is not laid out as expected ("), "{odd}");
    }

    #[test]
    fn an_accepted_proposal_saved_before_undo_was_recorded_opens_as_not_undone() {
        let before_undone = r#"{"format": "saw-chat", "version": 1, "entries": [
            {"from": "claude", "text": "Here.", "proposal": {"outcome": "accepted", "variation": null, "added": 2}}
        ]}"#;
        assert_eq!(
            common::chat_opened_from(before_undone).unwrap().entries,
            vec![ChatEntry {
                proposal: Some(PastProposal::Accepted { variation: None, added: 2, undone: false, tracks: Vec::new(), left_out: Vec::new(), id: None }),
                ..says(Speaker::Claude, "Here.")
            }]
        );
    }

    #[test]
    fn a_chat_file_that_is_not_text_is_damaged() {
        let refused = storage::chat_from_saved_bytes(vec![0xff, 0xfe, 0x00], WRITTEN_AT, &std::collections::HashSet::new()).unwrap_err();
        assert_eq!(refused.to_string(), "it is damaged: the chat file is not text");
    }

}

fn saved_with_tracks(count: u32) -> Value {
    let mut file = saved();
    let first_id = file["next_id"].as_u64().unwrap() as u32;
    let tracks = file["tracks"].as_array_mut().unwrap();
    let mut template = tracks[0].clone();
    template["placements"] = json!([]);
    let extra = count - tracks.len() as u32;
    for n in 0..extra {
        let mut track = template.clone();
        track["id"] = json!(first_id + n);
        track["name"] = json!(format!("Extra {n}"));
        tracks.push(track);
    }
    file["next_id"] = json!(first_id + extra);
    file
}

#[test]
fn a_file_of_more_tracks_than_a_project_holds_is_damaged_and_one_at_the_limit_opens() {
    assert_eq!(refusal(&saved_with_tracks(1001)), "it is damaged: it has 1001 tracks, and a project holds at most 1000");

    let at_the_limit = Project::from_file_text(&saved_with_tracks(1000).to_string()).unwrap();
    assert_eq!(at_the_limit.tracks().len(), 1000);
    assert_eq!(Project::from_file_text(&at_the_limit.to_file_text()).unwrap(), at_the_limit);
}

#[test]
fn a_project_that_would_not_open_again_has_no_text_to_save_in_memory() {
    let error = storage::project_text_to_save(&a_project_with_a_note_too_long_to_open_again()).unwrap_err();

    assert_eq!(error.to_string(), REFUSED_AS_WOULD_NOT_OPEN_AGAIN);
}

const REFUSED_AS_WOULD_NOT_OPEN_AGAIN: &str =
    "it could not be written: it would not open again, as it is damaged: a note in clip 2 has a length that is too long";

fn a_project_with_a_note_too_long_to_open_again() -> Project {
    let mut unopenable = four_four();
    let track = unopenable.add_track("Synth");
    let clip = unopenable.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, (1 << 40) + 1, 96)]));
    unopenable.place_clip(track, clip, 0);
    unopenable
}

fn saved_with_an_empty_clip_inside_the_first() -> Value {
    let mut file = saved();
    file["clips"].as_array_mut().unwrap().push(json!({"id": 5, "length_ticks": 0, "notes": [], "next_note_id": 1}));
    file["tracks"][0]["placements"].as_array_mut().unwrap().push(json!({"clip": 5, "start_tick": 960}));
    file["next_id"] = json!(6);
    file
}

#[test]
fn a_clip_with_no_length_is_damaged() {
    assert_eq!(refusal(&saved_with_an_empty_clip_inside_the_first()), "it is damaged: clip 5 has no length");
}

type Edit = fn(&Project) -> Command;

fn add_a_note(p: &Project) -> Command {
    Command::AddNote { track: p.tracks()[0].id, pitch: C4, start_tick: 240, duration_ticks: EIGHTH, velocity: 96, lyric: Lyric::NONE }
}

fn add_a_track(_: &Project) -> Command {
    Command::AddTrack { name: "Keys".to_string(), kind: TrackKind::Instrument(Sound::Synth) }
}

fn duplicate_the_first_track(p: &Project) -> Command {
    Command::DuplicateTrack { track: p.tracks()[0].id, name: "Synth again".to_string() }
}

#[test]
fn a_duplicate_needs_an_id_for_the_track_and_one_for_each_clip_it_plays() {
    let ceiling = 1u64 << 31;
    let file = saved();
    let first = Project::from_file_text(&file.to_string()).unwrap();
    let clips: std::collections::HashSet<_> = first.tracks()[0].placements.iter().map(|p| p.clip).collect();
    let needed = 1 + clips.len() as u64;
    for (left, allowed) in [(needed, true), (needed - 1, false)] {
        let mut near_the_ceiling = file.clone();
        near_the_ceiling["next_id"] = json!(ceiling - left);
        let mut p = Project::from_file_text(&near_the_ceiling.to_string()).unwrap();

        let duplicated = p.apply(duplicate_the_first_track(&p));

        assert_eq!(duplicated.is_ok(), allowed, "{left} ids left: {duplicated:?}");
    }
}

#[test]
fn a_file_at_a_counters_ceiling_opens_refuses_the_edit_past_it_and_opens_again_once_saved() {
    let ceiling = 1u64 << 31;
    let cases: [(&str, Damage, Edit); 4] = [
        ("note-counter", |f| f["clips"][0]["next_note_id"] = json!(1u64 << 31), add_a_note),
        ("id-counter", |f| f["next_id"] = json!(1u64 << 31), add_a_track),
        ("id-counter-one-left", |f| f["next_id"] = json!((1u64 << 31) - 1), add_a_track),
        ("id-counter-duplicate", |f| f["next_id"] = json!(1u64 << 31), duplicate_the_first_track),
    ];
    for (name, damage, edit) in cases {
        let mut file = saved();
        damage(&mut file);
        let mut p = Project::from_file_text(&file.to_string()).unwrap();
        let before = p.clone();

        let refused = p.apply(edit(&p));

        assert_eq!(refused, Err(saw_core::CommandError::NoIdsLeft), "{name}");
        assert_eq!(p, before, "{name}");
        let saved = storage::project_text_to_save(&p).unwrap();
        assert_eq!(storage::project_from_saved_bytes(saved.into_bytes()).unwrap(), p, "{name}");
    }
    let mut room_for_two = saved();
    room_for_two["next_id"] = json!(ceiling - 2);
    let mut p = Project::from_file_text(&room_for_two.to_string()).unwrap();
    p.apply(add_a_track(&p)).unwrap();
    assert_eq!(Project::from_file_text(&p.to_file_text()).unwrap(), p);
    assert_eq!(
        saw_core::CommandError::NoIdsLeft.to_string(),
        "there are no ids left to number it with: the clip has numbered as many notes as it can, or the project as many tracks and clips"
    );
}

fn compact_with_hidden_notes(count: u32) -> String {
    let mut file = saved();
    let clip = &mut file["clips"][0];
    let first = clip["next_note_id"].as_u64().unwrap() as u32;
    let past_the_end = clip["length_ticks"].as_u64().unwrap();
    clip["next_note_id"] = json!(first + count);
    clip["notes"] = json!("NOTES");
    let notes: Vec<String> = (first..first + count)
        .map(|id| format!(r#"{{"id":{id},"pitch":60,"start_tick":{past_the_end},"duration_ticks":1,"velocity":100}}"#))
        .collect();
    serde_json::to_string(&file).unwrap().replace(r#""NOTES""#, &format!("[{}]", notes.join(",")))
}

#[test]
fn a_project_file_that_would_save_larger_than_saw_reads_is_refused_when_opened() {
    let compact = compact_with_hidden_notes(470_000);
    assert!(compact.len() < 64 << 20);

    let refused = storage::project_from_saved_bytes(compact.into_bytes()).err().map(|e| e.to_string());

    assert_eq!(refused.as_deref(), Some("it could not be read: the project file, saved again, would be larger than the 64 MiB SAW reads"));
}

#[test]
fn a_chat_file_that_would_save_larger_than_saw_reads_is_refused_when_opened() {
    let mut entries = vec![says(storage::Speaker::User, &"a".repeat((64 << 20) - (3 << 19)))];
    entries.extend((0..40_000).map(|_| says(storage::Speaker::User, "")));
    let compact = serde_json::to_string(&json!({ "format": "saw-chat", "version": 1, "entries": entries })).unwrap();
    assert!(compact.len() < 64 << 20);

    let refused = storage::chat_from_saved_bytes(compact.into_bytes(), std::time::SystemTime::UNIX_EPOCH, &std::collections::HashSet::new()).err().map(|e| e.to_string());

    assert_eq!(refused.as_deref(), Some("it could not be read: the chat file, saved again, would be larger than the 64 MiB SAW reads"));
}

fn with_a_bass_track() -> (Project, TrackId) {
    let mut p = busy_project();
    let bass = p.add_track_playing("Low end", Sound::Bass);
    (p, bass)
}

#[test]
fn a_tracks_glide_time_is_saved_and_opens_again_as_saved_even_on_a_track_that_plays_chords() {
    let (p, bass) = with_a_bass_track();
    let synth = p.tracks()[0].id;
    let p = gliding_for(&gliding_for(&p, bass, 0), synth, 1000);

    let back = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!((glide_ms_of(&back, bass), glide_ms_of(&back, synth)), (0, 1000));
    assert_eq!(back, p);
    assert_eq!(saved_track(&p, bass)["glide_ms"], json!(0));
}

#[test]
fn a_track_saved_without_a_glide_time_opens_gliding_for_50_ms() {
    let (p, bass) = with_a_bass_track();
    let mut file: Value = serde_json::from_str(&gliding_for(&p, bass, 200).to_file_text()).unwrap();
    for track in file["tracks"].as_array_mut().unwrap() {
        track.as_object_mut().unwrap().remove("glide_ms");
    }

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(opened.tracks().iter().all(|t| t.glide_time.ms() == 50));
}

#[test]
fn a_glide_time_of_50_ms_is_not_written_so_a_file_from_before_it_saves_the_same() {
    let (p, bass) = with_a_bass_track();

    assert_eq!(saved_track(&p, bass).get("glide_ms"), None);
    assert_eq!(saved_track(&gliding_for(&p, bass, 51), bass)["glide_ms"], json!(51));
}

#[test]
fn a_glide_time_outside_0_to_1000_ms_is_refused_as_damaged() {
    let (p, bass) = with_a_bass_track();

    assert_eq!(
        reopened_with_glide_ms(&p, bass, json!(1001)).unwrap_err(),
        "it is damaged: track \"Low end\" has a glide time of 1001 ms, which is not from 0 to 1000 ms"
    );
    for not_a_whole_number_of_ms in [json!(-1), json!(1.5), json!("50 ms")] {
        let said = reopened_with_glide_ms(&p, bass, not_a_whole_number_of_ms.clone()).unwrap_err();
        assert!(said.starts_with("it is damaged: the project file is not laid out as expected ("), "{not_a_whole_number_of_ms}: {said}");
    }
}

fn panned(p: &Project, track: TrackId, towards_the_right: i8) -> Project {
    let mut panned = p.clone();
    panned.apply(Command::SetTrackPan { track, pan: towards_the_right }).unwrap();
    panned
}

fn reopened_with_pan(p: &Project, track: TrackId, pan: Value) -> Result<Project, String> {
    let mut file = saved_json(p);
    track_in(&mut file, track)["pan"] = pan;
    Project::from_file_text(&file.to_string()).map_err(|refused| refused.to_string())
}

#[test]
fn a_tracks_pan_is_saved_and_opens_again_as_saved() {
    let (p, bass) = with_a_bass_track();
    let synth = p.tracks()[0].id;
    let p = panned(&panned(&p, bass, -30), synth, 100);

    let back = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!(back, p);
    assert_eq!(saved_track(&p, bass)["pan"], json!(-30));
    assert_eq!(saved_track(&p, synth)["pan"], json!(100));
}

#[test]
fn a_track_saved_without_a_pan_opens_centred_and_a_centred_pan_is_not_written() {
    let (p, bass) = with_a_bass_track();
    assert_eq!(saved_track(&p, bass).get("pan"), None, "left out while centred, as ADR 4 asks");
    let mut file = saved_json(&panned(&p, bass, 40));
    for track in file["tracks"].as_array_mut().unwrap() {
        track.as_object_mut().unwrap().remove("pan");
    }

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(opened.tracks().iter().all(|t| t.strip.pan == Pan::CENTRE));
}

#[test]
fn a_pan_past_a_hard_side_is_refused_as_damaged() {
    let (p, bass) = with_a_bass_track();

    assert_eq!(
        reopened_with_pan(&p, bass, json!(101)).unwrap_err(),
        "it is damaged: track \"Low end\" has a pan of 101, which is not from -100 to 100"
    );
    for not_a_pan in [json!(1.5), json!(300), json!("L30")] {
        let said = reopened_with_pan(&p, bass, not_a_pan.clone()).unwrap_err();
        assert!(said.starts_with("it is damaged: the project file is not laid out as expected ("), "{not_a_pan}: {said}");
    }
}

#[test]
fn a_file_whose_cycle_is_one_beat_long_opens_with_that_cycle() {
    let mut file = saved();
    let beat = busy_project().time_signature().ticks_per_beat();
    file["loop"]["end_tick"] = json!(2_880 + beat);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.loop_range(), (2_880, 2_880 + beat));
}

#[test]
fn an_over_long_track_name_is_cut_to_the_longest_a_track_name_may_be_on_opening_and_claude_reads_it_cut() {
    let mut file = saved();
    file["tracks"][1]["name"] = json!("<".repeat(1 << 20));
    let cut = "<".repeat(MAX_TRACK_NAME_CHARS);

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert_eq!(opened.tracks()[1].name, cut);
    let told = Session::new(opened.clone()).chat_context(&[], Some(opened.tracks()[1].id));
    assert!(told.len() < 4_096, "the context is {} bytes", told.len());
}

#[test]
fn a_file_of_two_tracks_whose_names_are_the_same_once_cut_opens_with_the_later_one_kept_apart_and_saves_again() {
    let mut file = saved();
    let same_start = "n".repeat(MAX_TRACK_NAME_CHARS);
    file["tracks"][0]["name"] = json!(format!("{same_start}1"));
    file["tracks"][1]["name"] = json!(format!("{same_start} and more"));

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    let kept_apart = format!("{} 2", "n".repeat(MAX_TRACK_NAME_CHARS - 2));
    assert_eq!(opened.tracks().iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), [same_start.as_str(), kept_apart.as_str()]);
    assert_eq!(Project::from_file_text(&opened.to_file_text()).unwrap(), opened);
}

fn with_a_clip_trimmed_by_a_bar() -> (Project, TrackId) {
    let mut p = Project::empty_with_track_named("Synth", TimeSignature::new(4, 4));
    p.apply(Command::SetLength { bars: 8 }).unwrap();
    let keys = p.add_track("Keys");
    let verse = p.add_clip(Clip::midi(2 * BAR, vec![Note::new(C4, 0, EIGHTH, 90)]).named("Verse"));
    let chorus = p.add_clip(Clip::midi(4 * BAR, vec![Note::new(C4, 0, EIGHTH, 90), Note::new(E4, 3 * BAR, EIGHTH, 90)]).named("Chorus"));
    p.place_clip(keys, verse, 0);
    p.place_clip(keys, chorus, 4 * BAR);
    p.apply(Command::MoveClip { clip: verse, start_tick: 3 * BAR, to_track: None }).unwrap();
    (p, keys)
}

#[test]
fn a_placements_offset_is_saved_and_comes_back() {
    let (p, keys) = with_a_clip_trimmed_by_a_bar();

    let back = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!(back, p);
    assert_eq!(saved_track(&p, keys)["placements"][1]["offset_ticks"], json!(BAR));
    assert_eq!(back.timeline_notes().iter().map(|n| n.start_tick).collect::<Vec<_>>(), [3 * BAR, 7 * BAR]);
}

#[test]
fn a_placement_playing_its_clip_from_the_start_is_saved_without_an_offset() {
    let (p, keys) = with_a_clip_trimmed_by_a_bar();

    assert_eq!(saved_track(&p, keys)["placements"][0].get("offset_ticks"), None);
    assert_eq!(p.to_file_text().matches("offset_ticks").count(), 1);
}

#[test]
fn a_version_2_file_without_offsets_opens_with_every_placement_playing_its_clip_from_its_start() {
    let (p, _) = with_a_clip_trimmed_by_a_bar();
    let mut file = saved_json(&p);
    for track in file["tracks"].as_array_mut().unwrap() {
        for placement in track["placements"].as_array_mut().unwrap() {
            placement.as_object_mut().unwrap().remove("offset_ticks");
        }
    }

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(opened.tracks().iter().flat_map(|t| &t.placements).all(|placed| placed.offset_ticks == 0));
    assert_eq!(opened.timeline_notes().iter().map(|n| n.start_tick).collect::<Vec<_>>(), [3 * BAR, 5 * BAR]);
}

fn with_a_verse_looping_up_to_the_chorus() -> (Project, TrackId) {
    let mut p = four_four();
    let keys = p.add_track("Keys");
    let verse = p.add_clip(Clip::midi(BAR, vec![Note::new(C4, 0, EIGHTH, 90)]).named("Verse"));
    let chorus = p.add_clip(Clip::midi(BAR, vec![Note::new(E4, 0, EIGHTH, 90)]).named("Chorus"));
    p.place(keys, ClipPlacement::at(verse, 0).looping_over(3 * BAR));
    p.place_clip(keys, chorus, 3 * BAR);
    (p, keys)
}

fn repeats_heard(p: &Project) -> Vec<u64> {
    p.heard_notes().iter().filter(|heard| heard.repeat).map(|heard| heard.note.start_tick).collect()
}

#[test]
fn a_looping_placement_is_saved_with_its_loop_and_comes_back_looping() {
    let (p, keys) = with_a_verse_looping_up_to_the_chorus();

    let back = Project::from_file_text(&p.to_file_text()).unwrap();

    assert_eq!(back, p);
    assert_eq!(saved_track(&p, keys)["placements"][0]["loop_ticks"], json!(3 * BAR));
    assert_eq!(repeats_heard(&back), [BAR, 2 * BAR]);
}

#[test]
fn a_placement_that_does_not_loop_is_saved_without_a_loop() {
    let (p, keys) = with_a_verse_looping_up_to_the_chorus();

    assert_eq!(saved_track(&p, keys)["placements"][1].get("loop_ticks"), None);
    assert_eq!(p.to_file_text().matches("loop_ticks").count(), 1);
}

#[test]
fn a_version_2_file_without_loops_opens_with_no_placement_looping() {
    let (p, keys) = with_a_verse_looping_up_to_the_chorus();
    let mut file = saved_json(&p);
    track_in(&mut file, keys)["placements"][0].as_object_mut().unwrap().remove("loop_ticks");

    let opened = Project::from_file_text(&file.to_string()).unwrap();

    assert!(opened.tracks().iter().flat_map(|t| &t.placements).all(|placed| placed.loop_ticks == 0));
    assert!(repeats_heard(&opened).is_empty());
}

#[test]
fn a_looping_clip_shorter_than_a_beat_is_damaged_and_one_a_beat_long_opens() {
    let (p, keys) = with_a_verse_looping_up_to_the_chorus();
    let beat = p.time_signature().ticks_per_beat();
    let verse = saved_track(&p, keys)["placements"][0]["clip"].clone();
    let opened_with_the_verse = |length_ticks: u64| {
        let mut file = saved_json(&p);
        let clips = file["clips"].as_array_mut().unwrap();
        clips.iter_mut().find(|clip| clip["id"] == verse).unwrap()["length_ticks"] = json!(length_ticks);
        Project::from_file_text(&file.to_string()).map_err(|refused| refused.to_string())
    };

    assert_eq!(opened_with_the_verse(beat - 1), Err(format!("it is damaged: clip {verse} loops, and is shorter than a beat")));
    assert!(opened_with_the_verse(beat).is_ok());
}

#[test]
fn a_loop_that_runs_over_the_next_clip_is_damaged() {
    let (p, keys) = with_a_verse_looping_up_to_the_chorus();
    let mut file = saved_json(&p);
    track_in(&mut file, keys)["placements"][0]["loop_ticks"] = json!(3 * BAR + 1);

    let refused = Project::from_file_text(&file.to_string()).unwrap_err();

    assert_eq!(refused.to_string(), "it is damaged: track \"Keys\" has clips that overlap");
}

#[test]
fn a_file_whose_loops_play_more_notes_than_a_project_plays_is_damaged_and_one_at_the_limit_opens() {
    let (over, _) = one_beat_clip_of_32_16_looping_to_the_end_of(999, 32);
    let (at_the_limit, _) = one_beat_clip_of_32_16_looping_to_the_end_of(999, 31);

    let said = Project::from_file_text(&over.to_file_text()).unwrap_err().to_string();

    assert_eq!(said, format!("it is damaged: its clips play {} notes, counting every repeat, and a project plays at most {MAX_HEARD_NOTES}", 32 * TIMES_A_ONE_BEAT_CLIP_PLAYS_IN_MAX_BARS_OF_32_16));
    assert_eq!(Project::from_file_text(&at_the_limit.to_file_text()).unwrap(), at_the_limit);
}

