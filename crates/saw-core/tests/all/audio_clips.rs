use crate::common;

use common::{BAR, four_four_bars_long, quarter_note, saved_json, track_in, C4};
use saw_core::{AudioSource, Clip, ClipId, Command, FrameClock, MissingAudio, Project, Session, Sound, TrackId, TrackKind, missing_audio_in_export_notice, missing_audio_in_song_wav_notice, missing_audio_notice};
use serde_json::Value;

const TAKE: &str = "take 2";
const TAKE_FILE: &str = "audio/take 2.wav";
const BAR_17: u64 = 16 * BAR;
const EIGHT_BARS: u64 = 8 * BAR;

struct WithATake {
    project: Project,
    vocals: TrackId,
    synth: TrackId,
    take: ClipId,
}

fn take_source() -> AudioSource {
    AudioSource::new(TAKE_FILE, 4_410, 705_600, 44_100)
}

fn a_take_on_an_audio_track() -> WithATake {
    let mut project = four_four_bars_long(24);
    let synth = project.add_track_playing("Synth", Sound::Synth);
    let notes = project.add_clip(Clip::midi(BAR, vec![quarter_note(C4, 0)]).named("Synth"));
    project.place_clip(synth, notes, 0);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let take = project.add_clip(Clip::audio(EIGHT_BARS, take_source()).named(TAKE));
    project.place_clip(vocals, take, BAR_17);
    WithATake { project, vocals, synth, take }
}

fn clip_record(file: &mut Value, clip: ClipId) -> &mut Value {
    let clips = file["clips"].as_array_mut().expect("a project file lists its clips");
    clips.iter_mut().find(|c| c["id"] == clip.0).expect("the clip is saved")
}

fn opened_after(project: &Project, change: impl FnOnce(&mut Value)) -> Result<Project, String> {
    let mut file = saved_json(project);
    change(&mut file);
    Project::from_file_text(&file.to_string()).map_err(|refused| refused.to_string())
}

fn take_record_changed(with: &WithATake, change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Result<Project, String> {
    opened_after(&with.project, |file| change(clip_record(file, with.take).as_object_mut().unwrap()))
}

#[test]
fn an_audio_clip_round_trips_through_the_saved_file() {
    let with = a_take_on_an_audio_track();

    let reopened = Project::from_file_text(&with.project.to_file_text()).unwrap();

    let clip = reopened.clip(with.take).expect("the take is there");
    assert_eq!(clip.audio_source(), Some(&take_source()));
    assert_eq!(clip.name(), TAKE);
    assert_eq!(clip.length_ticks, EIGHT_BARS);
    assert!(clip.notes().is_empty());
    assert_eq!(reopened.to_file_text(), with.project.to_file_text());
}

#[test]
fn an_audio_clip_is_saved_with_its_kind_and_source_and_no_notes() {
    let with = a_take_on_an_audio_track();
    let mut file = saved_json(&with.project);
    let saved = clip_record(&mut file, with.take).clone();

    assert_eq!(saved["kind"], "audio");
    assert_eq!(saved["file"], TAKE_FILE);
    assert_eq!(saved["start_frame"], 4_410);
    assert_eq!(saved["frames"], 705_600);
    assert_eq!(saved["rate"], 44_100);
    assert!(saved.get("notes").is_none(), "{saved}");
    assert!(saved.get("next_note_id").is_none(), "{saved}");
}

#[test]
fn a_clip_of_notes_is_saved_as_before_with_no_kind_and_no_audio_fields() {
    let with = a_take_on_an_audio_track();
    let notes = with.project.clips_on(&with.project.tracks()[0])[0].placement.clip;
    let mut file = saved_json(&with.project);
    let saved = clip_record(&mut file, notes).clone();

    for field in ["kind", "file", "start_frame", "frames", "rate"] {
        assert!(saved.get(field).is_none(), "{field} in {saved}");
    }
    assert_eq!(saved["notes"].as_array().unwrap().len(), 1);
    assert_eq!(saved["next_note_id"], 2);
}

#[test]
fn a_clip_saved_with_no_kind_opens_as_a_clip_of_notes() {
    let with = a_take_on_an_audio_track();
    let notes = with.project.clips_on(&with.project.tracks()[0])[0].placement.clip;

    let reopened = opened_after(&with.project, |file| {
        assert!(clip_record(file, notes).get("kind").is_none());
    })
    .unwrap();

    let clip = reopened.clip(notes).unwrap();
    assert_eq!(clip.audio_source(), None);
    assert_eq!(clip.notes().len(), 1);
}

#[test]
fn a_clip_saved_as_midi_by_name_opens_as_a_clip_of_notes() {
    let with = a_take_on_an_audio_track();
    let notes = with.project.clips_on(&with.project.tracks()[0])[0].placement.clip;

    let reopened = opened_after(&with.project, |file| clip_record(file, notes)["kind"] = "midi".into()).unwrap();

    assert_eq!(reopened.clip(notes).unwrap().notes().len(), 1);
}

#[test]
fn an_audio_clip_on_an_instrument_track_is_refused_on_open() {
    let mut project = four_four_bars_long(24);
    let synth = project.add_track_playing("Synth", Sound::Synth);
    let take = project.add_clip(Clip::audio(EIGHT_BARS, take_source()).named(TAKE));
    project.place_clip(synth, take, 0);

    let refusal = Project::from_file_text(&project.to_file_text()).unwrap_err().to_string();

    assert_eq!(refusal, "it is damaged: instrument track \"Synth\" places the audio clip \"take 2\"");
}

#[test]
fn an_audio_clip_on_a_drum_track_is_refused_as_audio_not_for_its_pads() {
    let mut project = four_four_bars_long(24);
    let drums = project.add_track_playing("Drums", Sound::DrumKit);
    let take = project.add_clip(Clip::audio(EIGHT_BARS, take_source()).named(TAKE));
    project.place_clip(drums, take, 0);

    let refusal = Project::from_file_text(&project.to_file_text()).unwrap_err().to_string();

    assert_eq!(refusal, "it is damaged: instrument track \"Drums\" places the audio clip \"take 2\"");
}

#[test]
fn a_clip_of_notes_on_an_audio_track_is_still_refused_on_open() {
    let with = a_take_on_an_audio_track();

    let refused = opened_after(&with.project, |file| {
        let notes = file["tracks"][0]["placements"][0].clone();
        file["tracks"][0]["placements"] = Value::Array(vec![]);
        file["tracks"][1]["placements"].as_array_mut().unwrap().insert(0, notes);
    });

    assert_eq!(refused.unwrap_err(), "it is damaged: audio track \"Vocals\" places a clip of notes");
}

#[test]
fn an_audio_clip_missing_any_of_its_source_is_damaged() {
    let with = a_take_on_an_audio_track();

    for field in ["file", "start_frame", "frames", "rate"] {
        let refused = take_record_changed(&with, |take| {
            take.remove(field);
        });

        assert_eq!(refused.unwrap_err(), format!("it is damaged: audio clip {} has no {field}", with.take.0), "{field}");
    }
}

#[test]
fn an_audio_clip_holding_notes_or_a_clip_of_notes_holding_audio_is_damaged() {
    let with = a_take_on_an_audio_track();
    let notes = with.project.clips_on(&with.project.tracks()[0])[0].placement.clip;

    let audio_with_notes = take_record_changed(&with, |take| {
        take.insert("notes".to_string(), Value::Array(vec![]));
    });
    let audio_with_a_counter = take_record_changed(&with, |take| {
        take.insert("next_note_id".to_string(), 1.into());
    });
    let notes_with_a_file = opened_after(&with.project, |file| clip_record(file, notes)["file"] = TAKE_FILE.into());
    let notes_without_notes = opened_after(&with.project, |file| {
        clip_record(file, notes).as_object_mut().unwrap().remove("notes");
    });

    let take = with.take.0;
    assert_eq!(audio_with_notes.unwrap_err(), format!("it is damaged: audio clip {take} holds notes"));
    assert_eq!(audio_with_a_counter.unwrap_err(), format!("it is damaged: audio clip {take} holds notes"));
    assert_eq!(notes_with_a_file.unwrap_err(), format!("it is damaged: clip {} holds notes and also says where its audio is", notes.0));
    assert_eq!(notes_without_notes.unwrap_err(), format!("it is damaged: clip {} has no notes list", notes.0));
}

const TWO_BARS_OF_THE_TAKE_AT_120_BPM: u64 = 4 * 44_100;

#[test]
fn an_audio_clip_trimmed_by_hand_saves_its_trim_in_frames_of_its_file_and_reopens_with_it() {
    let mut with = a_take_on_an_audio_track();
    with.project.apply(Command::ResizeClip { clip: with.take, start_tick: BAR_17 + 2 * BAR, end_tick: BAR_17 + EIGHT_BARS }).unwrap();
    let mut file = saved_json(&with.project);

    let reopened = Project::from_file_text(&with.project.to_file_text()).unwrap();

    assert_eq!(clip_record(&mut file, with.take)["trimmed_frames"], TWO_BARS_OF_THE_TAKE_AT_120_BPM);
    assert_eq!(track_in(&mut file, with.vocals)["placements"][0].get("offset_ticks"), None);
    assert_eq!(reopened, with.project);
}

#[test]
fn an_audio_clip_trimmed_past_the_last_frame_there_can_be_or_a_clip_of_notes_with_a_trim_is_damaged() {
    let with = a_take_on_an_audio_track();
    let notes = with.project.clips_on(&with.project.tracks()[0])[0].placement.clip;

    let past_reach = take_record_changed(&with, |take| {
        take.insert("trimmed_frames".to_string(), u64::MAX.into());
    });
    let past_its_audio = take_record_changed(&with, |take| {
        take.insert("trimmed_frames".to_string(), (take_source().frames + 1).into());
    });
    let notes_trimmed = opened_after(&with.project, |file| clip_record(file, notes)["trimmed_frames"] = 1.into());

    assert_eq!(past_reach.unwrap_err(), format!("it is damaged: audio clip {} is trimmed past the last frame there can be", with.take.0));
    assert_eq!(past_its_audio.unwrap().clip(with.take).unwrap().audio_source().unwrap().frames_heard(), 0);
    assert_eq!(notes_trimmed.unwrap_err(), format!("it is damaged: clip {} holds notes and also says where its audio is", notes.0));
}

fn opened_as_version_8_with_the_take_played_from(with: &WithATake, offset_ticks: u64) -> Project {
    let opened = opened_after(&with.project, |file| {
        file["version"] = 8.into();
        track_in(file, with.vocals)["placements"][0]["offset_ticks"] = offset_ticks.into();
    });
    opened.unwrap()
}

#[test]
fn a_file_from_before_version_9_opens_with_an_audio_clips_trim_in_ticks_turned_into_frames_at_its_own_tempo() {
    let mut with = a_take_on_an_audio_track();
    with.project.apply(Command::SetTempo { bpm: 100.0 }).unwrap();

    let opened = opened_as_version_8_with_the_take_played_from(&with, 2 * BAR);

    let on = &opened.clips_on(opened.tracks().iter().find(|track| track.id == with.vocals).unwrap())[0];
    assert_eq!(on.placement.offset_ticks, 0);
    assert_eq!(on.clip.audio_source().unwrap().trimmed_frames, FrameClock::new(100.0, 44_100).frame_at(2 * BAR));
    assert_eq!(on.clip.audio_source().unwrap().trimmed_frames, 211_680);
}

#[test]
fn a_file_from_before_version_9_whose_audio_clip_was_trimmed_past_its_audio_opens_with_all_that_trim_and_none_of_it_heard() {
    let with = a_take_on_an_audio_track();

    let opened = opened_as_version_8_with_the_take_played_from(&with, EIGHT_BARS);

    let source = opened.clip(with.take).unwrap().audio_source().unwrap().clone();
    assert_eq!((source.trimmed_frames, source.frames_heard()), (FrameClock::new(120.0, 44_100).frame_at(EIGHT_BARS), 0));
}

#[test]
fn an_audio_clip_of_an_unknown_kind_is_damaged() {
    let with = a_take_on_an_audio_track();

    let refused = take_record_changed(&with, |take| {
        take.insert("kind".to_string(), "video".into());
    });

    assert!(refused.unwrap_err().starts_with("it is damaged: the project file is not laid out as expected"));
}

#[test]
fn an_audio_clip_must_name_a_file_inside_the_project_folder() {
    let with = a_take_on_an_audio_track();

    for outside in ["", "/Users/someone/take.wav", "../take.wav", "audio/../../take.wav", "C:/take.wav", "audio//take.wav", "./take.wav"] {
        let refused = take_record_changed(&with, |take| {
            take.insert("file".to_string(), outside.into());
        });

        assert_eq!(
            refused.unwrap_err(),
            format!("it is damaged: audio clip {} names a file that is not inside the project folder", with.take.0),
            "{outside:?}"
        );
    }
}

#[test]
fn an_audio_clip_with_no_frames_or_an_impossible_rate_is_damaged() {
    let with = a_take_on_an_audio_track();
    let take = with.take.0;

    let no_frames = take_record_changed(&with, |t| {
        t.insert("frames".to_string(), 0.into());
    });
    let no_rate = take_record_changed(&with, |t| {
        t.insert("rate".to_string(), 0.into());
    });
    let too_fast = take_record_changed(&with, |t| {
        t.insert("rate".to_string(), 768_001.into());
    });
    let past_reach = take_record_changed(&with, |t| {
        t.insert("start_frame".to_string(), u64::MAX.into());
    });

    assert_eq!(no_frames.unwrap_err(), format!("it is damaged: audio clip {take} has no frames"));
    assert_eq!(no_rate.unwrap_err(), format!("it is damaged: audio clip {take} has a rate of 0, which is not from 1 to 768000 a second"));
    assert_eq!(too_fast.unwrap_err(), format!("it is damaged: audio clip {take} has a rate of 768001, which is not from 1 to 768000 a second"));
    assert_eq!(past_reach.unwrap_err(), format!("it is damaged: audio clip {take} ends past the last frame there can be"));
}

#[test]
fn an_audio_clip_claiming_more_frames_than_the_slowest_tempo_can_place_is_damaged() {
    let with = a_take_on_an_audio_track();
    let take = with.take.0;
    let claiming = |start_frame: u64, frames: u64, rate: u32| {
        take_record_changed(&with, |t| {
            t.insert("start_frame".to_string(), start_frame.into());
            t.insert("frames".to_string(), frames.into());
            t.insert("rate".to_string(), rate.into());
        })
    };
    let a_week_at_48_khz = 7 * 24 * 60 * 60 * 48_000;

    assert_eq!(claiming(0, u64::MAX, 1).unwrap_err(), format!("it is damaged: audio clip {take} ends past the last frame there can be"));
    assert_eq!(claiming(1 << 40, 1, 1).unwrap_err(), format!("it is damaged: audio clip {take} ends past the last frame there can be"));
    assert!(claiming(0, a_week_at_48_khz, 48_000).is_ok());
}

#[test]
fn an_audio_clip_cannot_be_moved_onto_an_instrument_track() {
    let with = a_take_on_an_audio_track();
    let mut s = Session::new(with.project);
    let before = s.project().to_file_text();

    let refusal = s.edit(vec![Command::MoveClip { clip: with.take, start_tick: BAR_17, to_track: Some(with.synth) }]).unwrap_err().to_string();

    assert_eq!(refusal, "the clip \"take 2\" is audio, and \"Synth\" is an instrument track, which holds notes alone; put it on an audio track");
    assert_eq!(s.project().to_file_text(), before);
}

#[test]
fn duplicating_an_audio_track_copies_its_audio_clips() {
    let with = a_take_on_an_audio_track();
    let mut s = Session::new(with.project);

    s.edit(vec![Command::DuplicateTrack { track: with.vocals, name: "Vocals copy".to_string() }]).unwrap();

    let p = s.project();
    let copy = p.tracks().iter().find(|t| t.name == "Vocals copy").unwrap();
    assert_eq!(p.clips_on(copy)[0].clip.audio_source(), Some(&take_source()));
    assert!(Project::from_file_text(&p.to_file_text()).is_ok());
}

#[test]
fn claude_is_told_an_audio_clip_by_name_and_bars_and_never_its_file() {
    let with = a_take_on_an_audio_track();
    let take = with.take;
    let s = Session::new(with.project);

    let context = s.chat_context(&[], None);
    let read = s.project().read_region(17, 24).unwrap();
    let selected = s.clip_chat_context(take, None);

    let said = "audio clip \"take 2\" plays bars 17 to 24 (you cannot hear or read audio)";
    assert!(context.contains(&format!("\"Vocals\" (an audio track: it holds no notes): one clip, {said}; no notes\n")), "{context}");
    assert!(read.contains(&format!("\"Vocals\" (an audio track): one clip, {said}\n")), "{read}");
    assert!(selected.contains("Selected: audio clip \"take 2\" on \"Vocals\", bars 17 to 24 (you cannot hear or read audio)\n"), "{selected}");
    for text in [&context, &read, &selected] {
        assert!(!text.contains("take 2.wav") && !text.contains("audio/"), "{text}");
    }
}

fn take_missing() -> MissingAudio {
    MissingAudio::of([TAKE_FILE.to_string()])
}

#[test]
fn claude_is_told_an_audio_clip_whose_file_is_missing_is_silent() {
    let with = a_take_on_an_audio_track();
    let take = with.take;
    let s = Session::new(with.project).with_audio_missing(take_missing());

    let context = s.chat_context(&[], None);
    let read = s.project().read_region_with(17, 24, s.audio_missing()).unwrap();
    let selected = s.clip_chat_context(take, None);

    let said = "audio clip \"take 2\", bars 17 to 24: its file is missing, so it is silent";
    assert!(context.contains(&format!("\"Vocals\" (an audio track: it holds no notes): one clip, {said}; no notes\n")), "{context}");
    assert!(read.contains(&format!("\"Vocals\" (an audio track): one clip, {said}\n")), "{read}");
    assert!(selected.contains("Selected: audio clip \"take 2\" on \"Vocals\", bars 17 to 24: its file is missing, so it is silent\n"), "{selected}");
    for text in [&context, &read, &selected] {
        assert!(!text.contains("cannot hear or read") && !text.contains("audio/"), "{text}");
    }
}

#[test]
fn an_audio_clip_is_heard_when_only_another_file_is_missing() {
    let with = a_take_on_an_audio_track();
    let s = Session::new(with.project).with_audio_missing(MissingAudio::of(["audio/other.wav".to_string()]));

    assert!(s.chat_context(&[], None).contains("audio clip \"take 2\" plays bars 17 to 24 (you cannot hear or read audio)"));
}

#[test]
fn a_session_starts_with_no_audio_missing() {
    assert_eq!(Session::new(a_take_on_an_audio_track().project).audio_missing(), &MissingAudio::none());
}

#[test]
fn the_notice_names_the_silent_clip_and_its_file() {
    let with = a_take_on_an_audio_track();

    assert_eq!(
        missing_audio_notice(&with.project, &take_missing()).as_deref(),
        Some("The audio clip “take 2” is silent: its file audio/take 2.wav is missing or cannot be read. Put it back in the project folder and open the project again.")
    );
}

#[test]
fn the_notice_names_every_silent_clip_in_track_order() {
    let mut with = a_take_on_an_audio_track();
    let other = AudioSource { file: "audio/vox.wav".to_string(), ..take_source() };
    let vox = with.project.add_clip(Clip::audio(BAR, other).named("Vox"));
    with.project.place_clip(with.vocals, vox, 0);
    let missing = MissingAudio::of([TAKE_FILE.to_string(), "audio/vox.wav".to_string()]);

    assert_eq!(
        missing_audio_notice(&with.project, &missing).as_deref(),
        Some("2 audio clips are silent because their files are missing or cannot be read: “Vox” (audio/vox.wav), “take 2” (audio/take 2.wav). Put them back in the project folder and open the project again.")
    );
}

#[test]
fn the_export_notice_names_the_clip_silent_in_its_stem_and_the_mix_and_its_file() {
    let with = a_take_on_an_audio_track();

    assert_eq!(
        missing_audio_in_export_notice(&with.project, &take_missing()).as_deref(),
        Some("The audio clip “take 2” is silent in its stem and in the mix: its file audio/take 2.wav is missing or cannot be read. Put it back in the project folder and export again.")
    );
}

#[test]
fn the_export_notice_names_every_silent_clip_in_track_order() {
    let mut with = a_take_on_an_audio_track();
    let other = AudioSource { file: "audio/vox.wav".to_string(), ..take_source() };
    let vox = with.project.add_clip(Clip::audio(BAR, other).named("Vox"));
    with.project.place_clip(with.vocals, vox, 0);
    let missing = MissingAudio::of([TAKE_FILE.to_string(), "audio/vox.wav".to_string()]);

    assert_eq!(
        missing_audio_in_export_notice(&with.project, &missing).as_deref(),
        Some("2 audio clips are silent in their stems and in the mix because their files are missing or cannot be read: “Vox” (audio/vox.wav), “take 2” (audio/take 2.wav). Put them back in the project folder and export again.")
    );
}

#[test]
fn the_song_wav_notice_names_the_clip_silent_in_the_songs_wav() {
    let mut with = a_take_on_an_audio_track();

    assert_eq!(
        missing_audio_in_song_wav_notice(&with.project, &take_missing()).as_deref(),
        Some("The audio clip “take 2” is silent in the song's WAV: its file audio/take 2.wav is missing or cannot be read. Put it back in the project folder and export again.")
    );
    let other = AudioSource { file: "audio/vox.wav".to_string(), ..take_source() };
    let vox = with.project.add_clip(Clip::audio(BAR, other).named("Vox"));
    with.project.place_clip(with.vocals, vox, 0);
    let missing = MissingAudio::of([TAKE_FILE.to_string(), "audio/vox.wav".to_string()]);
    assert!(missing_audio_in_song_wav_notice(&with.project, &missing).unwrap().starts_with("2 audio clips are silent in the song's WAV because"));
    assert_eq!(missing_audio_in_song_wav_notice(&with.project, &MissingAudio::none()), None);
}

#[test]
fn a_silent_clip_placed_twice_is_named_once_in_either_notice() {
    let mut with = a_take_on_an_audio_track();
    with.project.place_clip(with.vocals, with.take, 0);

    assert_eq!(
        missing_audio_in_export_notice(&with.project, &take_missing()).as_deref(),
        Some("The audio clip “take 2” is silent in its stem and in the mix: its file audio/take 2.wav is missing or cannot be read. Put it back in the project folder and export again.")
    );
    assert!(missing_audio_notice(&with.project, &take_missing()).unwrap().starts_with("The audio clip “take 2” is silent:"));
}

#[test]
fn no_export_notice_when_no_clip_names_a_missing_file() {
    let with = a_take_on_an_audio_track();

    assert_eq!(missing_audio_in_export_notice(&with.project, &MissingAudio::none()), None);
    assert_eq!(missing_audio_in_export_notice(&with.project, &MissingAudio::of(["audio/gone.wav".to_string()])), None);
}

#[test]
fn no_notice_when_no_clip_names_a_missing_file() {
    let with = a_take_on_an_audio_track();

    assert_eq!(missing_audio_notice(&with.project, &MissingAudio::none()), None);
    assert_eq!(missing_audio_notice(&with.project, &MissingAudio::of(["audio/gone.wav".to_string()])), None);
}

#[test]
fn claude_is_told_an_audio_clip_of_one_bar_plays_that_bar() {
    let mut project = four_four_bars_long(24);
    let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
    let take = project.add_clip(Clip::audio(BAR, take_source()).named(TAKE));
    project.place_clip(vocals, take, BAR_17);

    let read = project.read_region(17, 17).unwrap();

    assert!(read.contains("one clip, audio clip \"take 2\" plays bar 17 (you cannot hear or read audio)\n"), "{read}");
}

#[test]
fn an_empty_audio_track_is_still_said_to_stay_empty_until_audio_is_imported() {
    let mut project = four_four_bars_long(24);
    project.add_track_of_kind("Vocals", TrackKind::Audio);

    let context = Session::new(project).chat_context(&[], None);

    assert!(context.contains("\"Vocals\" (an audio track: it holds no notes and stays empty until audio is imported): no clips; no notes\n"), "{context}");
}
