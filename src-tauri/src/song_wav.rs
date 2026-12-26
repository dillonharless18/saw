use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use saw_core::export::{SilentSong, WAV_ENDING, song_wav_file_name, song_wav_of};
use saw_core::storage::StorageError;
use saw_core::{Project, missing_audio_in_song_wav_notice};
use saw_engine::{MOST_FRAMES_A_WAV_FILE_HOLDS, RENDER_SAMPLE_RATE, most_frames_a_stem_runs, render_to_the_end_playing_through_into};
use tauri::AppHandle;

use crate::exporting::{
    ALREADY_UNDER_WAY, ExportProgress, ExportUnderWay, audio_at_the_render_rate, could_not_export_words, could_not_start_words, export_starts_in, exported_project_name,
    finished_words, tell_export_end, tell_export_progress, too_long_words, wav_rendered_into_place,
};
use crate::files::{known_folder, projects_folder};
use crate::plugin_helpers::{HeldWhileRendering, HelperStart, playing_the_mix_through};
use crate::plugin_tracks::offline_helper_start;
use crate::track_export::{OneFilePanel, ask_for_one_file};
use crate::{AppState, session_taken_now};

const PANEL_TITLE: &str = "Export Song as WAV";
const WAV_FILTER: &str = "WAV file";
const NO_FOLDER: &str = "the save panel gave no folder";

#[derive(Debug, PartialEq)]
struct SongWavPanel {
    title: String,
    file_name: String,
    start_in: Option<PathBuf>,
}

impl SongWavPanel {
    fn asked(&self) -> OneFilePanel<'_> {
        OneFilePanel { title: self.title.clone(), file_name: &self.file_name, filter: WAV_FILTER, ending: WAV_ENDING, start_in: self.start_in.clone() }
    }
}

fn song_wav_panel(known: Option<&Path>, projects: Option<PathBuf>, project_name: &str) -> SongWavPanel {
    SongWavPanel {
        title: format!("{PANEL_TITLE}: “{project_name}” as you hear it, in one stereo file."),
        file_name: song_wav_file_name(project_name),
        start_in: export_starts_in(known, projects),
    }
}

fn silent_words(project_name: &str, silent: SilentSong) -> String {
    match silent {
        SilentSong::NoTracks => format!("“{project_name}” has no tracks, so its WAV would be silent; nothing was exported."),
        SilentSong::NoneHeard => format!("Every track in “{project_name}” is muted or silenced by a solo, so its WAV would be silent; nothing was exported."),
    }
}

fn exporting_words(file_name: &str) -> String {
    format!("Exporting “{file_name}”…")
}

fn song_wav_progress(file_name: &str) -> ExportProgress {
    ExportProgress { now: exporting_words(file_name), still: format!("Still exporting “{file_name}”…") }
}

fn exported_words(file_name: &str) -> String {
    format!("Exported “{file_name}”: the whole song as you hear it.")
}

fn file_name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

pub(crate) struct SongWavJob {
    song: Project,
    project_folder: Option<PathBuf>,
    chosen: PathBuf,
    project_name: String,
    helpers: HelperStart,
    _under_way: ExportUnderWay,
}

fn song_now(state: &AppState, project_name: &str) -> Result<Project, String> {
    song_wav_of(session_taken_now(&state.session)?.project()).map_err(|silent| silent_words(project_name, silent))
}

pub(crate) fn take_song_wav(state: &AppState, chosen: &Path, project_name: &str) -> Result<SongWavJob, String> {
    let under_way = ExportUnderWay::take(&state.exporting).ok_or_else(|| ALREADY_UNDER_WAY.to_string())?;
    let project_folder = known_folder(state)?;
    let song = song_now(state, project_name)?;
    let helpers = offline_helper_start(RENDER_SAMPLE_RATE);
    Ok(SongWavJob { song, project_folder, chosen: chosen.to_path_buf(), project_name: project_name.to_string(), helpers, _under_way: under_way })
}

pub(crate) fn run_song_wav(job: SongWavJob, starting: impl FnOnce(&str)) -> Result<String, String> {
    let SongWavJob { song, project_folder, chosen, project_name, helpers, .. } = &job;
    let failed = |error: StorageError| could_not_export_words(project_name, &error);
    if most_frames_a_stem_runs(song) > MOST_FRAMES_A_WAV_FILE_HOLDS {
        return Err(too_long_words(project_name));
    }
    let folder = chosen.parent().ok_or_else(|| failed(StorageError::NotWritten(NO_FOLDER.to_string())))?;
    let file_name = file_name_of(chosen);
    starting(&file_name);
    let audio = audio_at_the_render_rate(song, project_folder.as_deref());
    wav_rendered_into_place(folder, &file_name, |wav| {
        let HeldWhileRendering { helpers: _held_until_rendered, through } = playing_the_mix_through(song, helpers)?;
        render_to_the_end_playing_through_into(song, &audio.regions, through, |block| wav.put(block))
    })
    .map_err(failed)?;
    Ok(finished_words(exported_words(&file_name), missing_audio_in_song_wav_notice(song, &audio.missing)))
}

fn song_wav_then_say_so(app: &AppHandle, job: SongWavJob) {
    let shown = job.chosen.clone();
    let project_name = job.project_name.clone();
    tell_export_end(app, &project_name, &shown, || run_song_wav(job, |file_name| tell_export_progress(app, song_wav_progress(file_name))));
}

#[tauri::command(async)]
pub(crate) fn export_song_wav(app: AppHandle, window: tauri::WebviewWindow, state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    if state.exporting.load(Ordering::Acquire) {
        return Err(ALREADY_UNDER_WAY.to_string());
    }
    let known = known_folder(&state)?;
    let project_name = exported_project_name(known.as_deref());
    song_now(&state, &project_name)?;
    let panel = song_wav_panel(known.as_deref(), projects_folder(&app), &project_name);
    let Some(chosen) = ask_for_one_file(&app, &window, panel.asked()) else {
        return Ok(None);
    };
    let job = take_song_wav(&state, &chosen, &project_name)?;
    std::thread::Builder::new()
        .name("export".to_string())
        .spawn(move || song_wav_then_say_so(&app, job))
        .map_err(|error| could_not_start_words(&project_name, &error))?;
    Ok(Some(exporting_words(&file_name_of(&chosen))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_core::export::{SilentTracks, export_of};
    use saw_core::{AudioSource, Clip, Command, Hearing, Note, Session, Sound, StripKey, TimeSignature, TrackKind, TrackSetting};
    use saw_disk as disk;
    use saw_engine::{AudioId, AudioPool, Stereo, render_to_the_end, wav_file};

    use crate::exporting::{put_stem, run_export, take_export};
    use crate::files::audio_read_for;
    use crate::testing::{app_state_on_an_engine, demo_session, rewrite_bar_1};
    use crate::where_saved::WhereSaved;

    const RATE: u32 = 44_100;
    const BAR: u64 = 3_840;
    const MODERATE: u8 = 64;
    const A1: u8 = 33;
    const A4: u8 = 69;
    const KICK: u8 = 36;
    const HALF_THE_MASTER: u8 = 50;
    const EXPORTED: &str = "Exported “Song.wav”: the whole song as you hear it.";

    fn scratch(test: &str) -> PathBuf {
        saw_test_folders::scratch(&format!("song-wav-{test}"))
    }

    fn two_bars() -> Project {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: 2 }).unwrap();
        project
    }

    fn add_instrument_track(project: &mut Project, name: &str, sound: Sound, notes: Vec<Note>) {
        let clip = project.add_clip(Clip::midi(2 * BAR, notes));
        let track = project.add_track_playing(name, sound);
        project.place_clip(track, clip, 0);
    }

    fn keys_bass_and_kit_with(settings: &[(usize, TrackSetting)]) -> Session {
        let mut project = two_bars();
        add_instrument_track(&mut project, "Keys", Sound::Synth, vec![Note::new(A4, 0, BAR, MODERATE)]);
        add_instrument_track(&mut project, "Bass", Sound::Bass, vec![Note::new(A1, BAR, 4 * BAR, MODERATE)]);
        add_instrument_track(&mut project, "Kit", Sound::DrumKit, vec![Note::new(KICK, 0, BAR / 4, MODERATE)]);
        project.apply(Command::SetMasterVolume { percent: HALF_THE_MASTER }).unwrap();
        let tracks: Vec<_> = project.tracks().iter().map(|track| track.id).collect();
        for &(place, setting) in settings {
            project.apply(Command::SetTrackSetting { track: tracks[place], setting }).unwrap();
        }
        Session::new(project)
    }

    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    fn song_wav_into(state: &AppState, chosen: &Path) -> Result<String, String> {
        run_song_wav(take_song_wav(state, chosen, "Song")?, |_| {})
    }

    fn rendered_as_a_wav(song: &Project) -> Vec<u8> {
        wav_file(&render_to_the_end(song, &[]).frames, RENDER_SAMPLE_RATE)
    }

    fn frames_read_back(wav: &Path) -> Vec<Stereo> {
        let read = AudioPool::new(RENDER_SAMPLE_RATE);
        read.read(AudioId::new("wav"), wav.to_path_buf()).finished().unwrap().frames().to_vec()
    }

    #[test]
    fn the_wav_is_the_mix_file_export_to_logic_writes_with_silent_tracks_left_out_sample_for_sample() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit_with(&[(1, TrackSetting::Muted(true))]), RATE);
        let (logic, chosen) = (scratch("as-logic").join("Song Export"), scratch("as-logic-wav").join("Song.wav"));

        run_export(take_export(&state, &logic, "Song", SilentTracks::LeaveOut).unwrap(), put_stem, |_| {}).unwrap();
        let notice = song_wav_into(&state, &chosen).unwrap();

        assert_eq!(notice, EXPORTED);
        let (song, mix) = (frames_read_back(&chosen), frames_read_back(&logic.join("Song Mix.wav")));
        assert!(song.iter().any(|frame| *frame != Stereo::SILENCE), "the song is heard");
        assert_eq!(song[..], mix[..song.len()]);
        assert!(mix[song.len()..].iter().all(|frame| *frame == Stereo::SILENCE), "the Mix file differs only by its padding");
    }

    #[test]
    fn it_is_the_song_as_playback_sounds_it_with_a_muted_track_and_tracks_a_solo_silences_left_out() {
        for (named, settings) in [("muted", vec![(1, TrackSetting::Muted(true))]), ("soloed", vec![(0, TrackSetting::Soloed(true))])] {
            let session = keys_bass_and_kit_with(&settings);
            let project = session.project().clone();
            let (state, _processor) = app_state_on_an_engine(session, RATE);
            let chosen = scratch(named).join("Song.wav");

            song_wav_into(&state, &chosen).unwrap();

            assert_eq!(std::fs::read(&chosen).unwrap(), rendered_as_a_wav(&project), "{named}: as playback sounds it");
            assert_eq!(std::fs::read(&chosen).unwrap(), rendered_as_a_wav(&export_of(&project, SilentTracks::LeaveOut).project), "{named}");
            let every_track_heard = project.with_no_track_muted_or_soloed();
            assert_ne!(std::fs::read(&chosen).unwrap(), rendered_as_a_wav(&every_track_heard), "{named}: a silent track would change it");
        }
    }

    #[test]
    fn it_is_written_under_the_name_and_in_the_folder_chosen_and_the_words_name_that_file() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit_with(&[]), RATE);
        let folder = scratch("chosen");
        let mut told = Vec::new();

        let notice = run_song_wav(take_song_wav(&state, &folder.join("Take 2.wav"), "Song").unwrap(), |file_name| told.push(file_name.to_string())).unwrap();

        assert_eq!(notice, "Exported “Take 2.wav”: the whole song as you hear it.");
        assert_eq!(told, ["Take 2.wav"]);
        assert_eq!(names_in(&folder), ["Take 2.wav"]);
    }

    #[test]
    fn a_song_never_saved_exports_and_saving_undo_and_the_open_proposal_are_left_as_they_were() {
        let mut session = demo_session();
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let proposal = rewrite_bar_1(&mut session);
        session.hear(Hearing::Proposal);
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let as_it_was = |state: &AppState| {
            let session = state.session.lock().unwrap();
            (session.has_unsaved_changes(), session.done_step_ids(), session.redo_step_id(), session.proposal().map(|open| open.id), session.project().clone())
        };
        let before = as_it_was(&state);
        let chosen = scratch("never-saved").join("Untitled.wav");

        run_song_wav(take_song_wav(&state, &chosen, "Untitled").unwrap(), |_| {}).unwrap();

        assert_eq!(as_it_was(&state), before);
        assert_eq!(before.3, Some(proposal));
        assert_eq!(*state.where_saved.lock().unwrap(), WhereSaved::NotYet);
        assert_eq!(std::fs::read(&chosen).unwrap(), rendered_as_a_wav(&before.4), "the song without the proposal's notes");
        state.session.lock().unwrap().accept(proposal).unwrap();
        assert_ne!(std::fs::read(&chosen).unwrap(), rendered_as_a_wav(state.session.lock().unwrap().project()));
    }

    #[test]
    fn an_edit_made_while_it_renders_is_not_in_it() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit_with(&[]), RATE);
        let as_taken = state.session.lock().unwrap().project().clone();
        let chosen = scratch("edit-meanwhile").join("Song.wav");

        let job = take_song_wav(&state, &chosen, "Song").unwrap();
        state.session.lock().unwrap().edit(vec![Command::SetTempo { bpm: 60.0 }]).unwrap();
        run_song_wav(job, |_| {}).unwrap();

        assert_eq!(std::fs::read(&chosen).unwrap(), rendered_as_a_wav(&as_taken));
        assert_ne!(rendered_as_a_wav(&as_taken), rendered_as_a_wav(state.session.lock().unwrap().project()));
    }

    #[test]
    fn one_export_at_a_time_whichever_kind() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit_with(&[]), RATE);
        let (logic, chosen) = (scratch("one-at-a-time").join("Song Export"), scratch("one-at-a-time-wav").join("Song.wav"));

        let to_logic = take_export(&state, &logic, "Song", SilentTracks::LeaveOut).unwrap();
        assert_eq!(take_song_wav(&state, &chosen, "Song").err(), Some(ALREADY_UNDER_WAY.to_string()));
        drop(to_logic);
        let song = take_song_wav(&state, &chosen, "Song").unwrap();
        assert_eq!(take_song_wav(&state, &chosen, "Song").err(), Some(ALREADY_UNDER_WAY.to_string()));
        assert_eq!(take_export(&state, &logic, "Song", SilentTracks::LeaveOut).err(), Some(ALREADY_UNDER_WAY.to_string()));
        run_song_wav(song, |_| {}).unwrap();
        assert!(take_song_wav(&state, &chosen, "Song").is_ok(), "a finished export is no longer under way");
    }

    const VOX: &str = "audio/Vox.wav";

    #[test]
    fn missing_audio_is_silent_in_it_and_the_notice_names_the_clip() {
        let project_folder = scratch("missing-project").join("Song.saw");
        let mut project = two_bars();
        let path = disk::audio_file_in(&project_folder, VOX);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, wav_file(&vec![Stereo { left: 0.5, right: -0.5 }; RATE as usize], RATE)).unwrap();
        let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
        let take = project.add_clip(Clip::audio(BAR, AudioSource::new(VOX, 0, u64::from(RATE), RATE)).named("Take 1"));
        project.place_clip(vox, take, 0);
        let (state, _processor) = app_state_on_an_engine(Session::new(project.clone()), RATE);
        *state.where_saved.lock().unwrap() = WhereSaved::In(project_folder.clone());
        let files = audio_read_for(&project, &project_folder, RENDER_SAMPLE_RATE);
        let heard = saw_engine::audio_regions(&project, RENDER_SAMPLE_RATE, |id| files.buffer(id));
        assert!(render_to_the_end(&project, &heard).frames.iter().any(|frame| *frame != Stereo::SILENCE), "the take is heard while its file is there");
        std::fs::remove_file(&path).unwrap();
        let chosen = scratch("missing").join("Song.wav");

        let notice = song_wav_into(&state, &chosen).unwrap();

        assert_eq!(
            notice,
            format!("{EXPORTED} The audio clip “Take 1” is silent in the song's WAV: its file audio/Vox.wav is missing or cannot be read. Put it back in the project folder and export again.")
        );
        assert!(frames_read_back(&chosen).iter().all(|frame| *frame == Stereo::SILENCE));
    }

    #[test]
    fn a_plugin_that_cannot_start_stops_it_naming_the_plugin_and_leaves_the_file_it_was_to_replace_as_it_was() {
        let mut session = keys_bass_and_kit_with(&[]);
        let lowpass = saw_core::PluginRef { id: "AULowpass".to_string(), state: Vec::new() };
        session.edit(vec![Command::AddEffect { strip: StripKey::Master, effect: lowpass }]).unwrap();
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let folder = scratch("plugin-fails");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Song.wav"), b"the song as exported yesterday").unwrap();
        let mut job = take_song_wav(&state, &folder.join("Song.wav"), "Song").unwrap();
        job.helpers.program = PathBuf::from("/no/such/saw-plugin-helper");

        let failed = run_song_wav(job, |_| {}).unwrap_err();

        assert!(failed.starts_with("Could not export “Song”: "), "{failed}");
        assert!(failed.contains("the plugin “AULowpass” could not start"), "{failed}");
        assert_eq!(names_in(&folder), ["Song.wav"]);
        assert_eq!(std::fs::read(folder.join("Song.wav")).unwrap(), b"the song as exported yesterday");
        assert!(take_song_wav(&state, &folder.join("Song.wav"), "Song").is_ok(), "a failed export is no longer under way");
    }

    #[test]
    fn a_song_longer_than_a_wav_file_holds_is_refused_in_export_to_logics_words_writing_nothing() {
        let mut project = Project::new(20.0, TimeSignature::new(32, 2));
        project.apply(Command::SetLength { bars: 999 }).unwrap();
        project.add_track_playing("Keys", Sound::Synth);
        let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
        let folder = scratch("too-long");

        let refused = song_wav_into(&state, &folder.join("Song.wav"));

        assert_eq!(refused, Err(too_long_words("Song")));
        assert!(refused.unwrap_err().contains("longer than a WAV file can hold"));
        assert!(!folder.exists());
    }

    #[test]
    fn a_song_that_would_be_silent_says_so_and_writes_nothing() {
        let all_muted = keys_bass_and_kit_with(&[(0, TrackSetting::Muted(true)), (1, TrackSetting::Muted(true)), (2, TrackSetting::Muted(true))]);
        for (session, words) in [
            (Session::new(two_bars()), "“Song” has no tracks, so its WAV would be silent; nothing was exported."),
            (all_muted, "Every track in “Song” is muted or silenced by a solo, so its WAV would be silent; nothing was exported."),
        ] {
            let (state, _processor) = app_state_on_an_engine(session, RATE);
            let folder = scratch("silent");

            assert_eq!(take_song_wav(&state, &folder.join("Song.wav"), "Song").err(), Some(words.to_string()));
            assert_eq!(song_now(&state, "Song").err(), Some(words.to_string()));
            assert!(!folder.exists());
            assert!(take_song_wav(&state, &folder.join("Song.wav"), "Song").is_err(), "a refused export is no longer under way, and refused again");
        }
    }

    #[test]
    fn the_panel_asks_for_one_wav_named_for_the_song_where_export_to_logic_starts() {
        assert_eq!(
            song_wav_panel(Some(Path::new("/Music/SAW/Song.saw")), Some(PathBuf::from("/Music/SAW")), "Song"),
            SongWavPanel {
                title: "Export Song as WAV: “Song” as you hear it, in one stereo file.".to_string(),
                file_name: "Song.wav".to_string(),
                start_in: Some(PathBuf::from("/Music/SAW")),
            }
        );
        let never_saved = song_wav_panel(None, Some(PathBuf::from("/Music/SAW")), &exported_project_name(None));
        assert_eq!((never_saved.file_name.as_str(), never_saved.start_in), ("Untitled.wav", Some(PathBuf::from("/Music/SAW"))));
        let asked = song_wav_panel(None, None, "Song");
        let asked = asked.asked();
        assert_eq!((asked.filter, asked.ending), ("WAV file", "wav"));
    }

    #[test]
    fn the_notice_says_which_file_it_is_exporting_and_after_a_long_while_that_it_still_is() {
        assert_eq!(song_wav_progress("Song.wav"), ExportProgress { now: "Exporting “Song.wav”…".to_string(), still: "Still exporting “Song.wav”…".to_string() });
    }
}
