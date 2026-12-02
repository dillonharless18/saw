mod common;

use common::{saved_json, track_in, BAR, C4, QUARTER};
use saw_core::{
    BarsCopy, ClipChange, Command, NotesWrite, Project, Session, Sound, TimeSignature, TrackChange, TrackId, TrackKind, Transform, TransformTarget,
};

const VOCALS: &str = "Vocals";
const SYNTH: &str = "Synth";
const AUDIO_REFUSAL: &str = "\"Vocals\" is an audio track: it holds no notes, so it stays empty until audio is imported";

fn a_synth_and_an_audio_track() -> (Session, TrackId) {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    s.edit(vec![Command::AddTrack { name: VOCALS.to_string(), kind: TrackKind::Audio }]).expect("an audio track can be added");
    let vocals = track_named(&s, VOCALS);
    (s, vocals)
}

fn track_named(s: &Session, name: &str) -> TrackId {
    s.project().tracks().iter().find(|t| t.name == name).expect("the track is there").id
}

fn kind_of(p: &Project, track: TrackId) -> TrackKind {
    p.tracks().iter().find(|t| t.id == track).expect("the track is there").kind
}

fn clips_on(p: &Project, track: TrackId) -> usize {
    let track = p.tracks().iter().find(|t| t.id == track).expect("the track is there");
    p.clips_on(track).len()
}

fn refused(s: &mut Session, command: Command) -> String {
    let before = s.project().to_file_text();
    let refusal = s.edit(vec![command]).expect_err("refused on an audio track").to_string();
    assert_eq!(s.project().to_file_text(), before, "nothing changed");
    refusal
}

#[test]
fn an_audio_track_is_added_with_no_clip_and_undo_takes_it_away() {
    let (mut s, vocals) = a_synth_and_an_audio_track();

    assert_eq!(kind_of(s.project(), vocals), TrackKind::Audio);
    assert_eq!(clips_on(s.project(), vocals), 0);
    assert_eq!(s.project().tracks().iter().find(|t| t.id == vocals).unwrap().sound(), None);

    s.undo().unwrap();
    assert_eq!(s.project().tracks().len(), 1);
    s.redo().unwrap();
    assert_eq!(kind_of(s.project(), vocals), TrackKind::Audio);
}

#[test]
fn an_instrument_track_is_still_added_with_one_clip_over_the_whole_project() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));
    s.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) }]).unwrap();
    let bass = track_named(&s, "Bass");

    assert_eq!(kind_of(s.project(), bass), TrackKind::Instrument(Sound::Bass));
    assert_eq!(clips_on(s.project(), bass), 1);
}

#[test]
fn an_audio_track_round_trips_through_the_saved_file_with_no_clip_and_no_sound() {
    let (s, vocals) = a_synth_and_an_audio_track();
    let mut file = saved_json(s.project());
    let saved = track_in(&mut file, vocals).clone();

    assert_eq!(saved["kind"], "audio");
    assert!(saved.get("sound").is_none(), "{saved}");
    let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();
    assert_eq!(kind_of(&reopened, vocals), TrackKind::Audio);
    assert_eq!(clips_on(&reopened, vocals), 0);
    assert_eq!(reopened.to_file_text(), s.project().to_file_text());
}

#[test]
fn an_instrument_track_is_saved_as_before_with_no_kind_written() {
    let (s, _) = a_synth_and_an_audio_track();
    let synth = track_named(&s, SYNTH);
    let mut file = saved_json(s.project());
    let saved = track_in(&mut file, synth).clone();

    assert!(saved.get("kind").is_none(), "{saved}");
    assert_eq!(saved["sound"], "synth");
}

fn reopened_with(s: &Session, track: TrackId, change: impl FnOnce(&mut serde_json::Value)) -> Result<Project, String> {
    let mut file = saved_json(s.project());
    change(track_in(&mut file, track));
    Project::from_file_text(&file.to_string()).map_err(|refused| refused.to_string())
}

#[test]
fn a_file_with_an_audio_track_that_has_a_sound_places_a_clip_or_is_of_an_unknown_kind_is_damaged() {
    let (s, vocals) = a_synth_and_an_audio_track();
    let synth = track_named(&s, SYNTH);

    let with_a_sound = reopened_with(&s, vocals, |t| t["sound"] = "bass".into());
    let placing_a_clip = reopened_with(&s, synth, |t| {
        t["kind"] = "audio".into();
        t.as_object_mut().unwrap().remove("sound");
    });
    let of_another_kind = reopened_with(&s, vocals, |t| t["kind"] = "video".into());

    assert_eq!(with_a_sound.unwrap_err(), "it is damaged: track \"Vocals\" is an audio track, so it has no sound, but the file gives it \"bass\"");
    assert_eq!(placing_a_clip.unwrap_err(), "it is damaged: audio track \"Synth\" places a clip of notes");
    assert!(of_another_kind.unwrap_err().starts_with("it is damaged"));
}

#[test]
fn a_file_saved_before_there_were_kinds_opens_every_track_as_an_instrument() {
    let (s, _) = a_synth_and_an_audio_track();
    let synth = track_named(&s, SYNTH);

    let reopened = Project::from_file_text(&s.project().to_file_text()).unwrap();

    assert_eq!(kind_of(&reopened, synth), TrackKind::Instrument(Sound::Synth));
}

#[test]
fn an_audio_tracks_sound_cannot_be_set() {
    let (mut s, vocals) = a_synth_and_an_audio_track();

    let refusal = refused(&mut s, Command::SetTrackSound { track: vocals, sound: Sound::Bass });

    assert_eq!(refusal, "\"Vocals\" is an audio track, so it has no sound to change");
}

#[test]
fn no_gap_on_an_audio_track_is_filled_with_a_clip() {
    let (mut s, vocals) = a_synth_and_an_audio_track();

    let refusal = refused(&mut s, Command::FillGaps { track: vocals, start_tick: 0, end_tick: BAR });

    assert_eq!(refusal, AUDIO_REFUSAL);
}

#[test]
fn no_empty_clip_is_made_on_an_audio_track() {
    let (mut s, vocals) = a_synth_and_an_audio_track();

    let refusal = refused(&mut s, Command::CreateClip { track: vocals, start_tick: 0, end_tick: BAR, name: String::new() });

    assert_eq!(refusal, AUDIO_REFUSAL);
}

#[test]
fn no_note_is_added_on_an_audio_track() {
    let (mut s, vocals) = a_synth_and_an_audio_track();
    let add = Command::AddNote { track: vocals, pitch: C4, start_tick: 0, duration_ticks: QUARTER, velocity: 100 };

    assert_eq!(refused(&mut s, add.clone()), AUDIO_REFUSAL);
    let fill_then_add = vec![Command::FillGaps { track: vocals, start_tick: 0, end_tick: QUARTER }, add];
    assert_eq!(s.edit(fill_then_add).unwrap_err().to_string(), AUDIO_REFUSAL);
    assert_eq!(clips_on(s.project(), vocals), 0);
}

fn write_on(track: &str) -> NotesWrite<'_> {
    NotesWrite::new(track, 1, 1, "1.1.000 C4 1/4 v100")
}

#[test]
fn claude_writing_notes_on_an_audio_track_is_refused_in_words_and_nothing_is_proposed() {
    let (mut s, _) = a_synth_and_an_audio_track();

    let refusal = s.write_notes(write_on(VOCALS)).unwrap_err().to_string();

    assert_eq!(refusal, format!("nothing was written: {AUDIO_REFUSAL}; write the notes on another track, or add one"));
    assert!(s.proposal().is_none());
}

fn copy_bar_1_to_2(track: Option<&str>) -> BarsCopy<'_> {
    BarsCopy { track, from_start_bar: 1, from_end_bar: 1, to_start_bar: 2, times: 1, variation: None, into: None, summary: "" }
}

#[test]
fn claude_copying_bars_on_an_audio_track_is_refused_in_words() {
    let (mut s, _) = a_synth_and_an_audio_track();

    let refusal = s.copy_bars(copy_bar_1_to_2(Some(VOCALS))).unwrap_err().to_string();

    assert_eq!(refusal, format!("nothing was copied: {AUDIO_REFUSAL}"));
    assert!(s.proposal().is_none());
}

#[test]
fn claude_copying_bars_on_every_track_leaves_an_audio_track_out() {
    let (mut s, vocals) = a_synth_and_an_audio_track();
    s.write_notes(write_on(SYNTH)).unwrap();
    let id = s.proposal().unwrap().id;
    s.accept(id).unwrap();

    s.copy_bars(copy_bar_1_to_2(None)).unwrap();
    let id = s.proposal().unwrap().id;
    s.accept(id).unwrap();

    assert_eq!(clips_on(s.project(), vocals), 0);
    assert_eq!(s.project().timeline_notes().len(), 2);
}

#[test]
fn claude_transforming_an_audio_tracks_bars_is_refused_in_words() {
    let (mut s, _) = a_synth_and_an_audio_track();
    let bars = TransformTarget::Bars { track: VOCALS, start_bar: 1, end_bar: 1 };

    let refusal = s.transform_notes(bars, Transform::Transpose { semitones: 12 }).unwrap_err().to_string();

    assert_eq!(refusal, format!("nothing was proposed: {AUDIO_REFUSAL}"));
}

#[test]
fn claude_making_an_empty_clip_on_an_audio_track_is_refused_in_words() {
    let (mut s, vocals) = a_synth_and_an_audio_track();

    let refusal = s.change_clip(ClipChange::Create { track: VOCALS, start_bar: 1, end_bar: 2, name: "" }).unwrap_err().to_string();

    assert_eq!(refusal, format!("nothing was changed: {AUDIO_REFUSAL}"));
    assert_eq!(clips_on(s.project(), vocals), 0);
}

#[test]
fn claude_adds_an_audio_track_with_the_sound_word_audio() {
    let mut s = Session::new(Project::empty(TimeSignature::new(4, 4)));

    let added = s.change_track(TrackChange::Add { name: None, sound: "audio" }).unwrap();

    assert_eq!(added.changes, ["Added the track \"Audio\" (an audio track)"]);
    let audio = track_named(&s, "Audio");
    assert_eq!(kind_of(s.project(), audio), TrackKind::Audio);
    assert_eq!(clips_on(s.project(), audio), 0);
}

#[test]
fn claude_setting_an_audio_tracks_sound_or_setting_a_sound_to_audio_is_refused_in_words() {
    let (mut s, _) = a_synth_and_an_audio_track();

    let on_audio = s.change_track(TrackChange::SetSound { track: VOCALS, sound: "bass" }).unwrap_err().to_string();
    let to_audio = s.change_track(TrackChange::SetSound { track: SYNTH, sound: "audio" }).unwrap_err().to_string();

    assert_eq!(on_audio, "nothing was changed: \"Vocals\" is an audio track, so it has no sound to change");
    assert_eq!(to_audio, "nothing was changed: a track cannot be turned into an audio track; add an audio track instead");
}

#[test]
fn claude_is_told_which_track_is_an_audio_track() {
    let (s, _) = a_synth_and_an_audio_track();

    let context = s.chat_context(&[], None);
    let region = s.project().read_region(1, 1).unwrap();

    assert!(context.contains("\"Vocals\" (an audio track: it holds no notes and stays empty until audio is imported): no clips; no notes"), "{context}");
    assert!(region.contains("\"Vocals\" (an audio track): no clips\n"), "{region}");
}

#[test]
fn a_duplicated_audio_track_is_an_audio_track_with_no_clip() {
    let (mut s, vocals) = a_synth_and_an_audio_track();

    s.edit(vec![Command::DuplicateTrack { track: vocals, name: "Vocals copy".to_string() }]).unwrap();

    let copy = track_named(&s, "Vocals copy");
    assert_eq!(kind_of(s.project(), copy), TrackKind::Audio);
    assert_eq!(clips_on(s.project(), copy), 0);
}
