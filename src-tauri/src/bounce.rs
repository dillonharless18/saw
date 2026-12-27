use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use saw_core::storage::{self, StorageError};
use saw_core::{BounceSource, NothingToBounce, PickedAudio, Project, TrackId, missing_audio_in_bounce_notice};
use saw_disk as disk;
use saw_engine::{AudioId, AudioPool, MOST_FRAMES_A_FLOAT_WAV_FILE_HOLDS, RENDER_SAMPLE_RATE, Stereo, WavFileWriter, most_frames_a_stem_runs, render_bounce_playing_through_into};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::exporting::{ExportUnderWay, audio_at_the_render_rate, panic_reason, wav_written_into_place};
use crate::files::known_folder;
use crate::importing::decoded_into_the_pool;
use crate::plugin_helpers::{HeldWhileRendering, HelperStart, playing_through};
use crate::plugin_tracks::offline_helper_start;
use crate::view::ProjectView;
use crate::{AppState, lock, play_session, session_taken_now};

const BOUNCE_FINISHED: &str = "bounce-finished";
const SAVE_FIRST: &str = "Save the project first: a bounce is kept in the project's folder.";
const UNDER_WAY: &str = "An export or a bounce is already under way; wait for it to finish, then bounce again.";
const NO_SUCH_TRACK: &str = "That track is no longer in the song, so there is nothing to bounce.";
const SECONDS_AN_HOUR: u64 = 3_600;

#[derive(Serialize)]
pub(crate) struct BounceFinished {
    words: String,
    project: Option<ProjectView>,
}

fn bouncing_words(name: &str) -> String {
    format!("Bouncing “{name}”…")
}

fn bounced_words(name: &str, bounce: &str) -> String {
    format!("Bounced “{name}” to the audio track “{bounce}” and muted “{name}”. ⌘Z takes it back.")
}

fn nothing_words(name: &str, nothing: NothingToBounce) -> String {
    match nothing {
        NothingToBounce::UnknownTrack => NO_SUCH_TRACK.to_string(),
        NothingToBounce::Empty => format!("“{name}” has no notes or audio clips, so there is nothing to bounce."),
    }
}

fn could_not_words(name: &str, why: &str) -> String {
    format!("Could not bounce “{name}”: {why} Nothing was changed.")
}

fn silent_words(name: &str) -> String {
    format!("“{name}” is silent from bar 1 to its end, so there is nothing to bounce. Nothing was changed.")
}

fn too_long_words(name: &str) -> String {
    let hours = MOST_FRAMES_A_FLOAT_WAV_FILE_HOLDS / u64::from(RENDER_SAMPLE_RATE) / SECONDS_AN_HOUR;
    could_not_words(name, &format!("the song lasts longer than a WAV file can hold, about {hours} hours."))
}

fn not_landed_words(name: &str, why: NotLanded) -> String {
    match why {
        NotLanded::SongClosed => format!("The song was closed or saved somewhere else while “{name}” was bouncing, so nothing was added. Bounce it again in the song now open."),
        NotLanded::TrackDeleted => format!("“{name}” was deleted while it was bouncing, so nothing was added."),
        NotLanded::TrackChanged => format!("“{name}” changed while it was bouncing, so nothing was added. Bounce it again to include the change."),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotLanded {
    SongClosed,
    TrackDeleted,
    TrackChanged,
}

fn landing(asked: &BounceSource, folder_asked: &Path, folder_now: Option<&Path>, now: Result<BounceSource, NothingToBounce>) -> Result<(), NotLanded> {
    if folder_now != Some(folder_asked) {
        return Err(NotLanded::SongClosed);
    }
    match now {
        Err(NothingToBounce::UnknownTrack) => Err(NotLanded::TrackDeleted),
        Ok(now) if now == *asked => Ok(()),
        Ok(_) | Err(NothingToBounce::Empty) => Err(NotLanded::TrackChanged),
    }
}

fn is_heard(block: &[Stereo]) -> bool {
    block.iter().any(|frame| *frame != Stereo::SILENCE)
}

pub(crate) struct BounceJob {
    track: TrackId,
    name: String,
    source: BounceSource,
    song: Project,
    project_folder: PathBuf,
    file: String,
    helpers: HelperStart,
    _under_way: ExportUnderWay,
}

fn file_for(project: &Project, project_folder: &Path, pool: &AudioPool, bounce_name: &str) -> String {
    let named: HashSet<&str> = storage::audio_files_named(project).into_iter().collect();
    let taken = |file: &str| named.contains(file) || disk::audio_file_in(project_folder, file).exists() || pool.buffer(&AudioId::new(file)).is_some();
    storage::free_audio_file(&format!("{bounce_name}.wav"), taken)
}

pub(crate) fn take_bounce(state: &AppState, track: TrackId) -> Result<BounceJob, String> {
    let under_way = ExportUnderWay::take(&state.exporting).ok_or_else(|| UNDER_WAY.to_string())?;
    let project_folder = known_folder(state)?.ok_or_else(|| SAVE_FIRST.to_string())?;
    let session = session_taken_now(&state.session)?;
    let song = session.project().clone();
    drop(session);
    let name = song.tracks().iter().find(|t| t.id == track).map(|t| t.name.clone()).ok_or_else(|| NO_SUCH_TRACK.to_string())?;
    let source = song.bounce_source(track).map_err(|nothing| nothing_words(&name, nothing))?;
    let bounce_name = song.bounce_name(track).ok_or_else(|| NO_SUCH_TRACK.to_string())?;
    let pool = lock(&state.audio, "audio")?.clone();
    let file = file_for(&song, &project_folder, &pool, &bounce_name);
    let helpers = offline_helper_start(RENDER_SAMPLE_RATE);
    Ok(BounceJob { track, name, source, song, project_folder, file, helpers, _under_way: under_way })
}

fn written_into(project_folder: &Path, file: &str) -> (PathBuf, String) {
    let (folder, file_name) = file.rsplit_once('/').unwrap_or(("", file));
    (disk::audio_file_in(project_folder, folder), file_name.to_string())
}

pub(crate) fn render_bounce(job: &BounceJob) -> Result<PickedAudio, String> {
    let BounceJob { track, name, song, project_folder, file, helpers, .. } = job;
    if most_frames_a_stem_runs(song) > MOST_FRAMES_A_FLOAT_WAV_FILE_HOLDS {
        return Err(too_long_words(name));
    }
    let alone = song.track_bounced(*track);
    let audio = audio_at_the_render_rate(&alone, Some(project_folder));
    if let Some(missing) = missing_audio_in_bounce_notice(&alone, &audio.missing) {
        return Err(could_not_words(name, &missing));
    }
    let (folder, file_name) = written_into(project_folder, file);
    let mut heard = false;
    let placed = wav_written_into_place(&folder, &file_name, WavFileWriter::create_float, |wav| {
        let HeldWhileRendering { helpers: _held_until_rendered, through } = playing_through(song, &[*track], helpers)?;
        render_bounce_playing_through_into(song, *track, &audio.regions, through, |block| {
            heard |= is_heard(block);
            wav.put(block)
        })
    })
    .map_err(|error: StorageError| could_not_words(name, &error.to_string()))?;
    if !heard {
        let _ = std::fs::remove_file(&placed.path);
        return Err(silent_words(name));
    }
    Ok(PickedAudio { file: file.clone(), frames: placed.frames, rate: RENDER_SAMPLE_RATE })
}

fn removed(job: &BounceJob, words: String) -> String {
    let _ = std::fs::remove_file(disk::audio_file_in(&job.project_folder, &job.file));
    words
}

pub(crate) fn land_bounce(state: &AppState, job: &BounceJob, rendered: &PickedAudio) -> Result<(String, ProjectView), String> {
    decoded_into_the_pool(state, &job.project_folder, &rendered.file).map_err(|why| removed(job, could_not_words(&job.name, &why)))?;
    let mut session = session_taken_now(&state.session)?;
    let folder_now = known_folder(state)?;
    landing(&job.source, &job.project_folder, folder_now.as_deref(), session.project().bounce_source(job.track)).map_err(|why| removed(job, not_landed_words(&job.name, why)))?;
    let bounce = session.project().bounce_name(job.track).unwrap_or_default();
    let placed = session.project().bounce_placed(job.track, rendered).and_then(|commands| session.edit(commands));
    placed.map_err(|refused| removed(job, could_not_words(&job.name, &refused.to_string())))?;
    let session = play_session(state, session)?;
    Ok((bounced_words(&job.name, &bounce), ProjectView::of(&session)))
}

pub(crate) fn bounced(state: &AppState, job: &BounceJob) -> BounceFinished {
    let run = || render_bounce(job).and_then(|rendered| land_bounce(state, job, &rendered));
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok((words, project))) => BounceFinished { words, project: Some(project) },
        Ok(Err(words)) => BounceFinished { words, project: None },
        Err(panic) => BounceFinished { words: removed(job, could_not_words(&job.name, &format!("the bounce stopped unexpectedly: {}.", panic_reason(panic.as_ref())))), project: None },
    }
}

fn tell_the_page(app: &AppHandle, finished: BounceFinished) {
    if let Err(error) = app.emit(BOUNCE_FINISHED, &finished) {
        eprintln!("the end of a bounce was not shown: {error}");
    }
}

#[tauri::command(async)]
pub(crate) fn bounce_track(app: AppHandle, state: tauri::State<'_, AppState>, track_id: u32) -> Result<String, String> {
    let job = take_bounce(&state, TrackId(track_id))?;
    let words = bouncing_words(&job.name);
    let name = job.name.clone();
    std::thread::Builder::new()
        .name("bounce".to_string())
        .spawn(move || {
            let state = app.state::<AppState>();
            tell_the_page(&app, bounced(&state, &job));
        })
        .map_err(|error| could_not_words(&name, &format!("the bounce could not start: {error}.")))?;
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::{AudioSource, Automated, Clip, Command, CurveEdit, Note, Output, Session, Sound, StripKey, TimeSignature, TrackKind, TrackSetting};
    use saw_engine::wav_file;

    use crate::song_wav::{run_song_wav, take_song_wav};
    use crate::testing::{app_state_on_an_engine, saws_filter_at, saws_reverb, with_no_plugin_helper};
    use crate::where_saved::WhereSaved;

    const RATE: u32 = 44_100;
    const BEAT: u64 = 960;
    const BAR: u64 = 4 * BEAT;
    const LOUD: u8 = 110;
    const C4: u8 = 60;
    const A2: u8 = 45;
    const SONG_END: usize = 4 * 2 * 48_000;
    const EDGE_FADE: usize = 144;
    const ONE_24_BIT_STEP: f32 = 1.0 / 8_388_608.0;
    const LOWPASS: u8 = 0;

    fn scratch(test: &str) -> PathBuf {
        saw_test_folders::scratch(&format!("bounce-{test}"))
    }

    fn track_of(project: &mut Project, name: &str, sound: Sound, notes: Vec<Note>) -> TrackId {
        let clip = project.add_clip(Clip::midi(4 * BAR, notes));
        let track = project.add_track_playing(name, sound);
        project.place_clip(track, clip, 0);
        track
    }

    fn phrase(pitch: u8) -> Vec<Note> {
        vec![Note::new(pitch, BEAT, BEAT, LOUD), Note::new(pitch + 4, 3 * BEAT, 2 * BEAT, LOUD), Note::new(pitch + 7, 2 * BAR, BAR, LOUD)]
    }

    struct Song {
        project: Project,
        vocal: TrackId,
    }

    fn a_song_with_a_mixed_vocal() -> Song {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: 4 }).unwrap();
        track_of(&mut project, "Bass", Sound::Bass, phrase(A2));
        let vocal = track_of(&mut project, "Vocal", Sound::Synth, phrase(C4));
        project.apply(Command::AddBus { name: "Verb".to_string() }).unwrap();
        project.apply(Command::AddBus { name: "Vocals".to_string() }).unwrap();
        let (verb, vocals) = (project.buses()[0].id, project.buses()[1].id);
        for command in [
            Command::SetMasterVolume { percent: 60 },
            Command::AddEffect { strip: StripKey::Track(vocal), effect: saws_filter_at(LOWPASS, 60, 900.0) },
            Command::AddEffect { strip: StripKey::Bus(verb), effect: saws_reverb() },
            Command::SetTrackSetting { track: vocal, setting: TrackSetting::Volume(0.6) },
            Command::SetTrackPan { track: vocal, pan: -40 },
            Command::AddSend { strip: StripKey::Track(vocal), place: 0, bus: verb, amount: 50 },
            Command::RouteTrack { track: vocal, output: Output::Bus(vocals) },
            Command::EditCurve { of: Automated::Volume(vocal), edit: CurveEdit::Add { tick: 3 * BAR, value: 0.2 } },
        ] {
            project.apply(command).unwrap();
        }
        Song { project, vocal }
    }

    fn saved_in(session: Session, test: &str) -> (AppState, saw_engine::AudioProcessor, PathBuf) {
        let (state, processor) = app_state_on_an_engine(session, RATE);
        let folder = scratch(test).join("Song.saw");
        std::fs::create_dir_all(&folder).unwrap();
        *state.where_saved.lock().unwrap() = WhereSaved::In(folder.clone());
        (state, processor, folder)
    }

    fn the_song_as_heard(state: &AppState, test: &str) -> Vec<Stereo> {
        let chosen = scratch(test).join("Song.wav");
        run_song_wav(take_song_wav(state, &chosen, "Song").unwrap(), |_| {}).unwrap();
        AudioPool::new(RENDER_SAMPLE_RATE).read(AudioId::new("wav"), chosen).finished().unwrap().frames().to_vec()
    }

    fn bounced_now(state: &AppState, track: TrackId) -> BounceFinished {
        bounced(state, &take_bounce(state, track).unwrap())
    }

    fn furthest_apart(one: &[Stereo], other: &[Stereo]) -> f32 {
        one.iter().zip(other).map(|(a, b)| (a.left - b.left).abs().max((a.right - b.right).abs())).fold(0.0, f32::max)
    }

    fn names(state: &AppState) -> Vec<String> {
        state.session.lock().unwrap().project().tracks().iter().map(|track| track.name.clone()).collect()
    }

    fn audio_files_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder.join("audio")).map(|entries| entries.map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn the_song_as_heard_is_the_same_after_the_bounce_with_effects_volume_pan_a_send_a_bus_and_a_volume_curve() {
        for soloed in [false, true] {
            let mut song = a_song_with_a_mixed_vocal();
            song.project.apply(Command::SetTrackSetting { track: song.vocal, setting: TrackSetting::Soloed(soloed) }).unwrap();
            let test = if soloed { "same-soloed" } else { "same" };
            let (state, _processor, folder) = saved_in(Session::new(song.project), test);
            let before = the_song_as_heard(&state, &format!("{test}-before"));

            let finished = bounced_now(&state, song.vocal);

            assert_eq!(finished.words, "Bounced “Vocal” to the audio track “Vocal (audio)” and muted “Vocal”. ⌘Z takes it back.");
            assert!(finished.project.is_some());
            assert_eq!(names(&state), ["Bass", "Vocal", "Vocal (audio)"]);
            assert_eq!(audio_files_in(&folder), ["Vocal (audio).wav"]);
            let after = the_song_as_heard(&state, &format!("{test}-after"));
            let loudest = before.iter().map(|frame| frame.left.abs().max(frame.right.abs())).fold(0.0, f32::max);
            assert!(loudest > 0.001, "soloed {soloed}: the song is heard, {loudest} over {} frames", before.len());
            let apart = furthest_apart(&before[..SONG_END - EDGE_FADE], &after[..SONG_END - EDGE_FADE]);
            assert!(apart <= ONE_24_BIT_STEP, "soloed {soloed}: within the file's rounding, {apart}");
        }
    }

    #[test]
    fn one_undo_takes_the_bounce_away_and_unmutes_the_original_and_leaves_the_file() {
        let song = a_song_with_a_mixed_vocal();
        let (state, _processor, folder) = saved_in(Session::new(song.project.clone()), "undo");

        bounced_now(&state, song.vocal);
        state.session.lock().unwrap().undo().unwrap();

        assert_eq!(state.session.lock().unwrap().project().tracks(), song.project.tracks());
        assert_eq!(audio_files_in(&folder), ["Vocal (audio).wav"]);
    }

    const IEEE_FLOAT: u16 = 3;
    const EXTENSIBLE: u16 = 0xFFFE;

    fn format_of(wav: &[u8]) -> (u16, u16, u32, u16) {
        let fmt = wav.windows(4).position(|chunk| chunk == b"fmt ").unwrap() + 8;
        let word = |at: usize| u16::from_le_bytes([wav[fmt + at], wav[fmt + at + 1]]);
        let tag = if word(0) == EXTENSIBLE { word(24) } else { word(0) };
        (tag, word(2), u32::from_le_bytes(wav[fmt + 4..fmt + 8].try_into().unwrap()), word(14))
    }

    #[test]
    fn the_file_is_32_bit_float_in_the_projects_audio_folder_and_a_second_bounce_takes_the_next_name() {
        let song = a_song_with_a_mixed_vocal();
        let (state, _processor, folder) = saved_in(Session::new(song.project), "float");

        bounced_now(&state, song.vocal);
        state.session.lock().unwrap().undo().unwrap();
        bounced_now(&state, song.vocal);

        assert_eq!(format_of(&std::fs::read(folder.join("audio/Vocal (audio).wav")).unwrap()), (IEEE_FLOAT, 2, RENDER_SAMPLE_RATE, 32));
        assert_eq!(audio_files_in(&folder), ["Vocal (audio) 2.wav", "Vocal (audio).wav"]);
        assert_eq!(names(&state), ["Bass", "Vocal", "Vocal (audio)"]);
    }

    #[test]
    fn a_change_to_the_mix_while_it_renders_is_kept_and_carried_to_the_bounce() {
        let song = a_song_with_a_mixed_vocal();
        let (state, _processor, _folder) = saved_in(Session::new(song.project), "mix-meanwhile");

        let job = take_bounce(&state, song.vocal).unwrap();
        state.session.lock().unwrap().edit(vec![Command::SetTrackPan { track: song.vocal, pan: 70 }]).unwrap();
        let finished = bounced(&state, &job);

        assert!(finished.project.is_some(), "{}", finished.words);
        let session = state.session.lock().unwrap();
        assert_eq!(session.project().tracks()[2].strip.pan.towards_the_right(), 70);
        assert_eq!(session.project().tracks()[1].strip.pan.towards_the_right(), 70);
    }

    #[test]
    fn a_change_to_what_is_in_the_audio_while_it_renders_adds_nothing_says_so_and_removes_the_file() {
        let song = a_song_with_a_mixed_vocal();
        let (state, _processor, folder) = saved_in(Session::new(song.project), "changed-meanwhile");

        let job = take_bounce(&state, song.vocal).unwrap();
        state.session.lock().unwrap().edit(vec![Command::add_note(song.vocal, Note::new(C4, 0, BEAT, LOUD))]).unwrap();
        let as_edited = state.session.lock().unwrap().project().clone();
        let finished = bounced(&state, &job);

        assert_eq!(finished.words, "“Vocal” changed while it was bouncing, so nothing was added. Bounce it again to include the change.");
        assert!(finished.project.is_none());
        assert_eq!(*state.session.lock().unwrap().project(), as_edited, "the edit is kept");
        assert!(audio_files_in(&folder).is_empty());
        drop(job);

        let finished = bounced_now(&state, song.vocal);
        assert!(finished.project.is_some(), "{}", finished.words);
        let [file] = audio_files_in(&folder).try_into().unwrap();
        let pool = state.audio.lock().unwrap().clone();
        let played = pool.buffer(&AudioId::new(format!("audio/{file}"))).unwrap();
        let written = AudioPool::new(RATE).read(AudioId::new("fresh"), folder.join("audio").join(&file)).finished().unwrap();
        assert_eq!(played.frames(), written.frames(), "bounced again, the new track plays the new render, not the one left out");
    }

    #[test]
    fn a_track_deleted_or_a_song_closed_while_it_renders_gets_nothing_added() {
        let song = a_song_with_a_mixed_vocal();
        let (state, _processor, folder) = saved_in(Session::new(song.project.clone()), "deleted-meanwhile");
        let job = take_bounce(&state, song.vocal).unwrap();
        state.session.lock().unwrap().edit(vec![Command::RemoveTrack { track: song.vocal }]).unwrap();
        assert_eq!(bounced(&state, &job).words, "“Vocal” was deleted while it was bouncing, so nothing was added.");
        assert!(audio_files_in(&folder).is_empty());

        let (state, _processor, _folder) = saved_in(Session::new(song.project), "closed-meanwhile");
        let job = take_bounce(&state, song.vocal).unwrap();
        *state.where_saved.lock().unwrap() = WhereSaved::In(scratch("another").join("Other.saw"));
        assert_eq!(bounced(&state, &job).words, "The song was closed or saved somewhere else while “Vocal” was bouncing, so nothing was added. Bounce it again in the song now open.");
    }

    #[test]
    fn a_plugin_that_cannot_start_stops_it_in_plain_words_and_changes_nothing() {
        let mut song = a_song_with_a_mixed_vocal();
        let lowpass = saw_core::PluginRef { id: "AULowpass".to_string(), state: Vec::new() };
        song.project.apply(Command::AddEffect { strip: StripKey::Track(song.vocal), effect: lowpass }).unwrap();
        let (state, _processor, folder) = saved_in(Session::new(song.project.clone()), "plugin-fails");
        let mut job = take_bounce(&state, song.vocal).unwrap();
        job.helpers = with_no_plugin_helper(RENDER_SAMPLE_RATE);

        let finished = bounced(&state, &job);

        assert!(finished.words.starts_with("Could not bounce “Vocal”: "), "{}", finished.words);
        assert!(finished.words.contains("the plugin “AULowpass” could not start") && finished.words.ends_with("Nothing was changed."), "{}", finished.words);
        assert_eq!(state.session.lock().unwrap().project().tracks(), song.project.tracks());
        assert!(audio_files_in(&folder).is_empty());
    }

    fn an_audio_track_playing(folder: &Path, frames: &[Stereo]) -> (Project, TrackId) {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: 2 }).unwrap();
        let file = "audio/Vox.wav";
        let path = disk::audio_file_in(folder, file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, wav_file(frames, RENDER_SAMPLE_RATE)).unwrap();
        let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
        let take = project.add_clip(Clip::audio(BAR, AudioSource::new(file, 0, frames.len() as u64, RENDER_SAMPLE_RATE)).named("Take 1"));
        project.place_clip(vox, take, 0);
        (project, vox)
    }

    #[test]
    fn missing_audio_stops_it_in_plain_words_and_changes_nothing() {
        let folder = scratch("missing").join("Song.saw");
        let (project, vox) = an_audio_track_playing(&folder, &[Stereo { left: 0.5, right: -0.5 }; 4_800]);
        std::fs::remove_file(disk::audio_file_in(&folder, "audio/Vox.wav")).unwrap();
        let (state, _processor) = app_state_on_an_engine(Session::new(project.clone()), RATE);
        *state.where_saved.lock().unwrap() = WhereSaved::In(folder.clone());

        let finished = bounced_now(&state, vox);

        assert_eq!(
            finished.words,
            "Could not bounce “Vox”: The audio clip “Take 1” is not there to bounce: its file audio/Vox.wav is missing or cannot be read. Put it back in the project folder and bounce again. Nothing was changed."
        );
        assert_eq!(*state.session.lock().unwrap().project(), project);
        assert!(audio_files_in(&folder).is_empty());
    }

    #[test]
    fn a_silent_track_is_refused_and_leaves_no_file_and_an_empty_one_is_refused_before_it_renders() {
        let folder = scratch("silent").join("Song.saw");
        let (mut project, vox) = an_audio_track_playing(&folder, &[Stereo::SILENCE; 4_800]);
        let keys = project.add_track_playing("Keys", Sound::Synth);
        let (state, _processor) = app_state_on_an_engine(Session::new(project.clone()), RATE);
        *state.where_saved.lock().unwrap() = WhereSaved::In(folder.clone());

        assert_eq!(bounced_now(&state, vox).words, "“Vox” is silent from bar 1 to its end, so there is nothing to bounce. Nothing was changed.");
        assert_eq!(audio_files_in(&folder), ["Vox.wav"]);
        assert_eq!(take_bounce(&state, keys).err(), Some("“Keys” has no notes or audio clips, so there is nothing to bounce.".to_string()));
        assert_eq!(*state.session.lock().unwrap().project(), project);
    }

    #[test]
    fn a_song_never_saved_is_refused_and_one_render_at_a_time() {
        let song = a_song_with_a_mixed_vocal();
        let (state, _processor) = app_state_on_an_engine(Session::new(song.project.clone()), RATE);
        assert_eq!(take_bounce(&state, song.vocal).err(), Some(SAVE_FIRST.to_string()));

        let (state, _processor, _folder) = saved_in(Session::new(song.project), "one-at-a-time");
        let first = take_bounce(&state, song.vocal).unwrap();
        assert_eq!(take_bounce(&state, song.vocal).err(), Some(UNDER_WAY.to_string()));
        assert!(take_song_wav(&state, &scratch("one-at-a-time-wav").join("Song.wav"), "Song").is_err(), "an export waits for the bounce");
        drop(first);
        assert!(take_bounce(&state, song.vocal).is_ok());
    }

    #[test]
    fn the_reply_says_which_track_is_bouncing() {
        assert_eq!(bouncing_words("Vocal"), "Bouncing “Vocal”…");
    }
}
