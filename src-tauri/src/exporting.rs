use std::any::Any;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use saw_core::export::{Export, SilentTracks, export_of, midi_file_name, mix_file_name};
use saw_disk::export::{export_file, export_midi};
use saw_core::storage::{self, StorageError, UNTITLED};
use saw_core::{MissingAudio, Project, missing_audio_in_export_notice};
use saw_engine::{
    AudioPool, AudioRegion, MOST_FRAMES_A_WAV_FILE_HOLDS, RENDER_SAMPLE_RATE, WavFileWriter, audio_missing, audio_regions,
    most_frames_a_stem_runs, render_stem_playing_through_into, render_to_the_end_playing_through_into,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

use crate::files::{audio_read_for, known_folder, projects_folder};
use crate::plugin_helpers::{HeldWhileRendering, HelperStart, playing_the_mix_through, playing_through};
use crate::plugin_tracks::offline_helper_start;
use crate::{AppState, session_taken_now};

const EXPORT_FOLDER_SUFFIX: &str = " Export";
const PANEL_TITLE: &str = "Export to Logic";
const EXPORT_FINISHED: &str = "export-finished";
const EXPORT_PROGRESS: &str = "export-progress";
const NO_REASON_GIVEN: &str = "no reason was given";
const NOT_SHOWN: &str = "Could not show the export in Finder.";
pub(crate) const ALREADY_UNDER_WAY: &str = "An export is already under way; wait for it to finish.";
const RENDERING_SUFFIX: &str = ".rendering";
const SECONDS_AN_HOUR: u64 = 3_600;

#[derive(Debug, PartialEq)]
struct ExportPanel {
    project_name: String,
    title: String,
    folder_name: String,
    start_in: Option<PathBuf>,
}

pub(crate) fn exported_project_name(known: Option<&Path>) -> String {
    known.map(storage::project_name).unwrap_or_else(|| UNTITLED.to_string())
}

pub(crate) fn export_starts_in(known: Option<&Path>, projects: Option<PathBuf>) -> Option<PathBuf> {
    known.and_then(Path::parent).map(Path::to_path_buf).or(projects)
}

fn export_panel(known: Option<&Path>, projects: Option<PathBuf>, export: &Export) -> ExportPanel {
    let project_name = exported_project_name(known);
    ExportPanel {
        title: panel_title_words(&project_name, export.stems.len(), export.mix.is_some()),
        folder_name: format!("{project_name}{EXPORT_FOLDER_SUFFIX}"),
        start_in: export_starts_in(known, projects),
        project_name,
    }
}

fn panel_title_words(project_name: &str, track_stems: usize, mix: bool) -> String {
    let midi = midi_file_name(project_name);
    let wavs = match track_stems {
        0 => return format!("{PANEL_TITLE}: a folder with only “{midi}”."),
        1 => "a WAV for its 1 track".to_string(),
        many => format!("a WAV for each of its {many} tracks"),
    };
    let and_the_mix = if mix { format!(", and the whole mix as “{}”", mix_file_name(project_name)) } else { String::new() };
    format!("{PANEL_TITLE}: a folder with “{midi}” and {wavs}{and_the_mix}.")
}

fn folder_name(folder: &Path) -> String {
    folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy().into_owned()
}

fn exporting_words(folder: &Path) -> String {
    format!("Exporting to “{}”…", folder_name(folder))
}

fn stems_words(count: usize) -> String {
    match count {
        0 => "no stems".to_string(),
        1 => "1 stem".to_string(),
        many => format!("{many} stems"),
    }
}

fn exported_words(folder: &Path, project_name: &str, stems: usize, mix: bool) -> String {
    let midi = midi_file_name(project_name);
    let files = if mix { format!("“{midi}”, {} and “{}”", stems_words(stems), mix_file_name(project_name)) } else { format!("“{midi}” and {}", stems_words(stems)) };
    format!("Exported {files} to “{}”: drag them into Logic at bar 1.", folder_name(folder))
}

pub(crate) fn could_not_export_words(project_name: &str, error: &StorageError) -> String {
    format!("Could not export “{project_name}”: {error}")
}

pub(crate) fn too_long_words(project_name: &str) -> String {
    let hours = MOST_FRAMES_A_WAV_FILE_HOLDS / u64::from(RENDER_SAMPLE_RATE) / SECONDS_AN_HOUR;
    format!("Could not export “{project_name}”: it lasts longer than a WAV file can hold, about {hours} hours; shorten the song or raise its tempo, then export again.")
}

fn stopped_unexpectedly_words(project_name: &str, reason: &str) -> String {
    format!("Could not export “{project_name}”: the export stopped unexpectedly: {reason}")
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExportStep {
    file_name: String,
    step: usize,
    of: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct ExportProgress {
    pub(crate) now: String,
    pub(crate) still: String,
}

fn export_progress(folder: &Path, step: &ExportStep) -> ExportProgress {
    let ExportStep { file_name, step, of } = step;
    let folder = folder_name(folder);
    ExportProgress {
        now: format!("Exporting to “{folder}”: “{file_name}”, {step} of {of}…"),
        still: format!("Still exporting to “{folder}”, on “{file_name}”, {step} of {of}…"),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportFinished {
    words: String,
    in_finder: Option<String>,
}

pub(crate) fn panic_reason(panic: &(dyn Any + Send)) -> &str {
    panic.downcast_ref::<&str>().copied().or_else(|| panic.downcast_ref::<String>().map(String::as_str)).unwrap_or(NO_REASON_GIVEN)
}

fn export_end(project_name: &str, shown: &Path, run: impl FnOnce() -> Result<String, String>) -> ExportFinished {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(words)) => ExportFinished { words, in_finder: Some(shown.to_string_lossy().into_owned()) },
        Ok(Err(words)) => ExportFinished { words, in_finder: None },
        Err(panic) => ExportFinished { words: stopped_unexpectedly_words(project_name, panic_reason(panic.as_ref())), in_finder: None },
    }
}

pub(crate) fn could_not_start_words(project_name: &str, error: &io::Error) -> String {
    format!("Could not export “{project_name}”: the export could not start: {error}")
}

pub(crate) struct ExportUnderWay(Arc<AtomicBool>);

impl ExportUnderWay {
    pub(crate) fn take(exporting: &Arc<AtomicBool>) -> Option<Self> {
        exporting.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).ok().map(|_| Self(Arc::clone(exporting)))
    }
}

impl Drop for ExportUnderWay {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(crate) struct ExportJob {
    export: Export,
    project_folder: Option<PathBuf>,
    folder: PathBuf,
    project_name: String,
    helpers: HelperStart,
    _under_way: ExportUnderWay,
}

fn export_now(state: &AppState, silent: SilentTracks) -> Result<Export, String> {
    Ok(export_of(session_taken_now(&state.session)?.project(), silent))
}

pub(crate) fn take_export(state: &AppState, folder: &Path, project_name: &str, silent: SilentTracks) -> Result<ExportJob, String> {
    let under_way = ExportUnderWay::take(&state.exporting).ok_or_else(|| ALREADY_UNDER_WAY.to_string())?;
    let project_folder = known_folder(state)?;
    let export = export_now(state, silent)?;
    let helpers = offline_helper_start(RENDER_SAMPLE_RATE);
    Ok(ExportJob { export, project_folder, folder: folder.to_path_buf(), project_name: project_name.to_string(), helpers, _under_way: under_way })
}

struct RenderedWav {
    file_name: String,
    rendered: PathBuf,
    frames: u64,
}

struct RenderedWavs(Vec<RenderedWav>);

impl RenderedWavs {
    fn each(&self) -> &[RenderedWav] {
        &self.0
    }

    fn longest(&self) -> u64 {
        self.each().iter().map(|stem| stem.frames).max().unwrap_or(0)
    }
}

impl Drop for RenderedWavs {
    fn drop(&mut self) {
        for wav in self.each() {
            let _ = std::fs::remove_file(&wav.rendered);
        }
    }
}

struct RemovedUnlessWhole<'a> {
    unfinished: &'a Path,
    whole: bool,
}

impl Drop for RemovedUnlessWhole<'_> {
    fn drop(&mut self) {
        if !self.whole {
            let _ = std::fs::remove_file(self.unfinished);
        }
    }
}

pub(crate) struct PlacedWav {
    pub(crate) path: PathBuf,
    pub(crate) frames: u64,
}

pub(crate) fn wav_rendered_into_place(folder: &Path, file_name: &str, render: impl FnOnce(&mut WavFileWriter) -> io::Result<u64>) -> Result<PlacedWav, StorageError> {
    wav_written_into_place(folder, file_name, WavFileWriter::create, render)
}

pub(crate) fn wav_written_into_place(
    folder: &Path,
    file_name: &str,
    create: impl FnOnce(&Path, u32) -> io::Result<WavFileWriter>,
    render: impl FnOnce(&mut WavFileWriter) -> io::Result<u64>,
) -> Result<PlacedWav, StorageError> {
    let mut frames = 0;
    let path = export_file(folder, file_name, |unfinished| {
        let mut left_behind = RemovedUnlessWhole { unfinished, whole: false };
        let mut wav = create(unfinished, RENDER_SAMPLE_RATE)?;
        frames = render(&mut wav)?;
        wav.finish()?;
        left_behind.whole = true;
        Ok(())
    })?;
    Ok(PlacedWav { path, frames })
}

fn rendered_beside(folder: &Path, file_name: String, render: impl FnOnce(&mut WavFileWriter) -> io::Result<u64>) -> Result<RenderedWav, StorageError> {
    let PlacedWav { path: rendered, frames } = wav_rendered_into_place(folder, &format!("{file_name}{RENDERING_SUFFIX}"), render)?;
    Ok(RenderedWav { file_name, rendered, frames })
}

fn rendered_wavs(
    folder: &Path,
    export: &Export,
    project_name: &str,
    regions: &[AudioRegion],
    helpers: &HelperStart,
    mut starting: impl FnMut(&str),
) -> Result<RenderedWavs, StorageError> {
    let Export { project, stems, mix } = export;
    let mut rendered = RenderedWavs(Vec::new());
    for stem in stems.iter().cloned() {
        let track_stem = |wav: &mut WavFileWriter| {
            let HeldWhileRendering { helpers: _held_until_rendered, through } = playing_through(project, &[stem.track], helpers)?;
            render_stem_playing_through_into(project, stem.track, regions, through, |block| wav.put(block))
        };
        starting(&stem.file_name);
        rendered.0.push(rendered_beside(folder, stem.file_name, track_stem)?);
    }
    if let Some(mix) = mix {
        let whole_mix = |wav: &mut WavFileWriter| {
            let HeldWhileRendering { helpers: _held_until_rendered, through } = playing_the_mix_through(mix, helpers)?;
            render_to_the_end_playing_through_into(mix, regions, through, |block| wav.put(block))
        };
        let file_name = mix_file_name(project_name);
        starting(&file_name);
        rendered.0.push(rendered_beside(folder, file_name, whole_mix)?);
    }
    Ok(rendered)
}

pub(crate) fn lasts_longer_than_a_wav_holds(project: &Project) -> bool {
    most_frames_a_stem_runs(project) > MOST_FRAMES_A_WAV_FILE_HOLDS
}

fn too_long_for_a_wav(export: &Export) -> bool {
    !export.stems.is_empty() && lasts_longer_than_a_wav_holds(&export.project)
}

pub(crate) struct AudioToRender {
    pub(crate) regions: Vec<AudioRegion>,
    pub(crate) missing: MissingAudio,
}

pub(crate) fn audio_at_the_render_rate(project: &Project, project_folder: Option<&Path>) -> AudioToRender {
    let files = project_folder.map_or_else(|| AudioPool::new(RENDER_SAMPLE_RATE), |project_folder| audio_read_for(project, project_folder, RENDER_SAMPLE_RATE));
    AudioToRender {
        regions: audio_regions(project, RENDER_SAMPLE_RATE, |id| files.buffer(id)),
        missing: audio_missing(project, |id| files.buffer(id).is_some()),
    }
}

pub(crate) fn finished_words(exported: String, missing_audio: Option<String>) -> String {
    match missing_audio {
        Some(missing_audio) => format!("{exported} {missing_audio}"),
        None => exported,
    }
}

pub(crate) fn put_stem(rendered: &Path, silence_after: u64, unfinished: &Path) -> io::Result<()> {
    std::fs::rename(rendered, unfinished)?;
    let mut padding = WavFileWriter::append_to(unfinished)?;
    padding.put_silence(silence_after)?;
    padding.finish()
}

fn files_of(export: &Export, project_name: &str) -> Vec<String> {
    let midi = std::iter::once(midi_file_name(project_name));
    let stems = export.stems.iter().map(|stem| stem.file_name.clone());
    let mix = export.mix.iter().map(|_| mix_file_name(project_name));
    midi.chain(stems).chain(mix).collect()
}

pub(crate) fn run_export(job: ExportJob, put: impl Fn(&Path, u64, &Path) -> io::Result<()>, mut on_step: impl FnMut(ExportStep)) -> Result<String, String> {
    let ExportJob { export, project_folder, folder, project_name, helpers, .. } = &job;
    let project = &export.project;
    let failed = |error: StorageError| could_not_export_words(project_name, &error);
    if too_long_for_a_wav(export) {
        return Err(too_long_words(project_name));
    }
    let of = files_of(export, project_name).len();
    let mut step = 0;
    let mut starting = |file_name: &str| {
        step += 1;
        on_step(ExportStep { file_name: file_name.to_string(), step, of });
    };
    starting(&midi_file_name(project_name));
    export_midi(folder, project, project_name).map_err(failed)?;
    let audio = audio_at_the_render_rate(project, project_folder.as_deref());
    let rendered = rendered_wavs(folder, export, project_name, &audio.regions, helpers, starting).map_err(failed)?;
    let longest = rendered.longest();
    for wav in rendered.each() {
        export_file(folder, &wav.file_name, |unfinished| put(&wav.rendered, longest - wav.frames, unfinished)).map_err(failed)?;
    }
    let stems = export.stems.len();
    Ok(finished_words(exported_words(folder, project_name, stems, export.mix.is_some()), missing_audio_in_export_notice(project, &audio.missing)))
}

#[tauri::command(async)]
pub(crate) fn export_to_logic(app: AppHandle, window: tauri::WebviewWindow, state: tauri::State<'_, AppState>, include_silent: bool) -> Result<Option<String>, String> {
    if state.exporting.load(Ordering::Acquire) {
        return Err(ALREADY_UNDER_WAY.to_string());
    }
    let silent = silent_tracks(include_silent);
    let panel = export_panel(known_folder(&state)?.as_deref(), projects_folder(&app), &export_now(&state, silent)?);
    let Some(folder) = ask_where_to_export(&app, &window, &panel) else {
        return Ok(None);
    };
    let job = take_export(&state, &folder, &panel.project_name, silent)?;
    std::thread::Builder::new()
        .name("export".to_string())
        .spawn(move || export_then_say_so(&app, job))
        .map_err(|error| could_not_start_words(&panel.project_name, &error))?;
    Ok(Some(exporting_words(&folder)))
}

fn emit_or_say_why(app: &AppHandle, event: &str, payload: impl Serialize + Clone) {
    if let Err(error) = app.emit(event, payload) {
        eprintln!("the “{event}” event was not delivered: {error}");
    }
}

pub(crate) fn say_export_finished(app: &AppHandle, words: String, written: &Path) {
    emit_or_say_why(app, EXPORT_FINISHED, ExportFinished { words, in_finder: Some(written.to_string_lossy().into_owned()) });
}

pub(crate) fn tell_export_progress(app: &AppHandle, progress: ExportProgress) {
    emit_or_say_why(app, EXPORT_PROGRESS, progress);
}

pub(crate) fn tell_export_end(app: &AppHandle, project_name: &str, shown: &Path, run: impl FnOnce() -> Result<String, String>) {
    emit_or_say_why(app, EXPORT_FINISHED, export_end(project_name, shown, run));
}

fn export_then_say_so(app: &AppHandle, job: ExportJob) {
    let midi = job.folder.join(midi_file_name(&job.project_name));
    let project_name = job.project_name.clone();
    let folder = job.folder.clone();
    tell_export_end(app, &project_name, &midi, || run_export(job, put_stem, |step| tell_export_progress(app, export_progress(&folder, &step))));
}

#[tauri::command(async)]
pub(crate) fn show_in_finder(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !path.is_absolute() {
        return Err(NOT_SHOWN.to_string());
    }
    let shown = Command::new("open").arg("-R").arg(&path).status().map_err(|_| NOT_SHOWN.to_string())?;
    if shown.success() { Ok(()) } else { Err(NOT_SHOWN.to_string()) }
}

fn silent_tracks(include: bool) -> SilentTracks {
    if include { SilentTracks::Include } else { SilentTracks::LeaveOut }
}

pub(crate) struct OneFilePanel<'a> {
    pub(crate) title: String,
    pub(crate) file_name: &'a str,
    pub(crate) filter: &'a str,
    pub(crate) ending: &'a str,
    pub(crate) start_in: Option<PathBuf>,
}

pub(crate) fn ask_for_one_file(app: &AppHandle, window: &tauri::WebviewWindow, asked: OneFilePanel) -> Option<PathBuf> {
    let OneFilePanel { title, file_name, filter, ending, start_in } = asked;
    let mut panel = app.dialog().file().set_parent(window).set_title(title).set_file_name(file_name).add_filter(filter, &[ending]);
    if let Some(start_in) = start_in.filter(|folder| folder.is_dir()) {
        panel = panel.set_directory(start_in);
    }
    panel.blocking_save_file().and_then(|chosen| chosen.into_path().ok())
}

fn ask_where_to_export(app: &AppHandle, window: &tauri::WebviewWindow, panel: &ExportPanel) -> Option<PathBuf> {
    let mut dialog = app.dialog().file().set_parent(window).set_title(&panel.title).set_file_name(&panel.folder_name);
    if let Some(start_in) = panel.start_in.as_ref().filter(|folder| folder.is_dir()) {
        dialog = dialog.set_directory(start_in);
    }
    dialog.blocking_save_file().and_then(|chosen| chosen.into_path().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use saw_disk as disk;
    use saw_core::{AudioSource, Clip, Command, Fades, Hearing, Note, Session, Sound, TimeSignature, TrackId, TrackKind, TrackSetting, midi_file};
    use saw_engine::{AudioId, AudioPool, EDGE_FADE_SECONDS, Render, Stereo, audio_regions, render_stems, render_to_the_end, wav_file, wav_shape};

    use crate::testing::{app_state_on_an_engine, demo_session, rewrite_bar_1, saws_filter_at, saws_reverb};
    use crate::where_saved::WhereSaved;

    const RATE: u32 = 44_100;
    const BAR: u64 = 3_840;
    const QUARTER: u64 = BAR / 4;
    const MODERATE: u8 = 64;
    const A1: u8 = 33;
    const A4: u8 = 69;
    const KICK: u8 = 36;

    fn export_into(state: &AppState, folder: &Path, name: &str) -> Result<String, String> {
        run_export(take_export(state, folder, name, SilentTracks::Include)?, put_stem, |_| {})
    }

    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    fn keys_bass_and_kit() -> Session {
        let mut project = two_bars();
        add_instrument_track(&mut project, "Keys", Sound::Synth, vec![Note::new(A4, 0, BAR, MODERATE)]);
        add_instrument_track(&mut project, "Bass", Sound::Bass, vec![Note::new(A1, BAR, 4 * BAR, MODERATE)]);
        add_instrument_track(&mut project, "Kit", Sound::DrumKit, vec![Note::new(KICK, 0, QUARTER, MODERATE)]);
        Session::new(project)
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

    fn stems_of(project: &Project) -> Vec<Render> {
        let tracks: Vec<TrackId> = project.tracks().iter().map(|track| track.id).collect();
        render_stems(project, &tracks, &[])
    }

    fn frames_in(file: &Path) -> u64 {
        wav_shape(std::fs::File::open(file).unwrap()).unwrap().frames
    }

    const STEMS: [&str; 3] = ["01 Keys.wav", "02 Bass.wav", "03 Kit.wav"];

    #[test]
    fn an_export_writes_the_midi_file_and_a_stem_for_each_instrument_track_numbered_named_and_one_length() {
        let session = keys_bass_and_kit();
        let project = session.project().clone();
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let folder = scratch("three-stems");

        let notice = export_into(&state, &folder, "Song").unwrap();

        assert_eq!(notice, "Exported “Song.mid”, 3 stems and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1.");
        assert_eq!(names_in(&folder), ["01 Keys.wav", "02 Bass.wav", "03 Kit.wav", "Song Mix.wav", "Song.mid"]);
        let lengths: Vec<u64> = STEMS.iter().map(|stem| frames_in(&folder.join(stem))).collect();
        assert!(lengths.iter().all(|&frames| frames == lengths[0]), "every stem is {} frames: {lengths:?}", lengths[0]);
        for (stem, render) in STEMS.iter().zip(stems_of(&project)) {
            assert_eq!(std::fs::read(folder.join(stem)).unwrap(), wav_file(&render.frames, render.sample_rate), "{stem}");
        }
    }

    fn keys_bass_and_kit_with(settings: &[(usize, TrackSetting)]) -> Session {
        let mut project = keys_bass_and_kit().project().clone();
        let tracks: Vec<TrackId> = project.tracks().iter().map(|track| track.id).collect();
        for &(place, setting) in settings {
            project.apply(Command::SetTrackSetting { track: tracks[place], setting }).unwrap();
        }
        Session::new(project)
    }

    fn export_choosing(session: Session, folder: &Path, silent: SilentTracks) -> (String, Project) {
        let project = session.project().clone();
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let notice = run_export(take_export(&state, folder, "Song", silent).unwrap(), put_stem, |_| {}).unwrap();
        (notice, project)
    }

    fn holds(bytes: &[u8], words: &str) -> bool {
        bytes.windows(words.len()).any(|window| window == words.as_bytes())
    }

    fn assert_stems_are(folder: &Path, project: &Project, written: &[(&str, usize)]) {
        let tracks: Vec<TrackId> = written.iter().map(|&(_, place)| project.tracks()[place].id).collect();
        for (&(stem, _), render) in written.iter().zip(render_stems(project, &tracks, &[])) {
            assert_eq!(std::fs::read(folder.join(stem)).unwrap(), wav_file(&render.frames, render.sample_rate), "{stem}");
        }
    }

    #[test]
    fn a_muted_track_left_out_has_no_midi_track_and_no_stem_and_the_stems_left_keep_their_numbers() {
        let folder = scratch("muted-left-out");

        let (notice, project) = export_choosing(keys_bass_and_kit_with(&[(1, TrackSetting::Muted(true))]), &folder, SilentTracks::LeaveOut);

        assert_eq!(notice, "Exported “Song.mid”, 2 stems and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1.");
        assert_eq!(names_in(&folder), ["01 Keys.wav", "03 Kit.wav", "Song Mix.wav", "Song.mid"]);
        let midi = std::fs::read(folder.join("Song.mid")).unwrap();
        assert_eq!(midi, midi_file(&export_of(&project, SilentTracks::LeaveOut).project, "Song"));
        assert!(holds(&midi, "Keys") && holds(&midi, "Kit") && !holds(&midi, "Bass"), "the MIDI file has no track for Bass");
        assert_stems_are(&folder, &project, &[("01 Keys.wav", 0), ("03 Kit.wav", 2)]);
    }

    #[test]
    fn tracks_silenced_by_another_tracks_solo_are_left_out_in_the_same_way() {
        let folder = scratch("solo-left-out");

        let (_, project) = export_choosing(keys_bass_and_kit_with(&[(1, TrackSetting::Soloed(true))]), &folder, SilentTracks::LeaveOut);

        assert_eq!(names_in(&folder), ["02 Bass.wav", "Song Mix.wav", "Song.mid"]);
        let midi = std::fs::read(folder.join("Song.mid")).unwrap();
        assert!(holds(&midi, "Bass") && !holds(&midi, "Keys") && !holds(&midi, "Kit"), "the MIDI file holds only Bass");
        assert_stems_are(&folder, &project, &[("02 Bass.wav", 1)]);
    }

    #[test]
    fn with_silent_tracks_included_every_track_is_exported_as_before() {
        let folder = scratch("silent-included");
        let settings = [(0, TrackSetting::Muted(true)), (1, TrackSetting::Soloed(true))];

        let (notice, project) = export_choosing(keys_bass_and_kit_with(&settings), &folder, SilentTracks::Include);

        assert_eq!(notice, "Exported “Song.mid”, 3 stems and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1.");
        assert_eq!(names_in(&folder), ["01 Keys.wav", "02 Bass.wav", "03 Kit.wav", "Song Mix.wav", "Song.mid"]);
        assert_eq!(std::fs::read(folder.join("Song.mid")).unwrap(), midi_file(&project, "Song"));
        assert_stems_are(&folder, &project, &[("01 Keys.wav", 0), ("02 Bass.wav", 1), ("03 Kit.wav", 2)]);
    }

    #[test]
    fn an_edit_made_while_the_stems_render_is_not_in_them() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit(), RATE);
        let as_taken = state.session.lock().unwrap().project().clone();
        let folder = scratch("edit-meanwhile");

        let job = take_export(&state, &folder, "Song", SilentTracks::Include).unwrap();
        state.session.lock().unwrap().edit(vec![Command::SetTempo { bpm: 60.0 }]).unwrap();
        run_export(job, put_stem, |_| {}).unwrap();

        let rendered = stems_of(&as_taken);
        let slower = stems_of(state.session.lock().unwrap().project());
        assert_ne!(rendered[0].frames.len(), slower[0].frames.len(), "the edit changes the stems");
        for (stem, render) in STEMS.iter().zip(rendered) {
            assert_eq!(std::fs::read(folder.join(stem)).unwrap(), wav_file(&render.frames, render.sample_rate), "{stem}");
        }
        assert_eq!(std::fs::read(folder.join("Song.mid")).unwrap(), midi_file(&as_taken, "Song"));
    }

    #[test]
    fn a_second_export_while_one_is_rendering_is_refused_and_one_after_it_is_taken() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit(), RATE);
        let folder = scratch("twice");

        let rendering = take_export(&state, &folder, "Song", SilentTracks::Include).unwrap();

        assert_eq!(take_export(&state, &folder, "Song", SilentTracks::Include).err(), Some(ALREADY_UNDER_WAY.to_string()));
        run_export(rendering, put_stem, |_| {}).unwrap();
        assert!(take_export(&state, &folder, "Song", SilentTracks::Include).is_ok());
    }

    #[test]
    fn a_failure_on_the_second_stem_leaves_no_file_of_its_name_and_writes_no_stem_after_it() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit(), RATE);
        let folder = scratch("second-stem-fails");
        let stems_put = std::cell::Cell::new(0);
        let second_fails_half_written = |rendered: &Path, silence_after: u64, unfinished: &Path| {
            stems_put.set(stems_put.get() + 1);
            if stems_put.get() < 2 {
                return put_stem(rendered, silence_after, unfinished);
            }
            let bytes = std::fs::read(rendered)?;
            std::fs::write(unfinished, &bytes[..bytes.len() / 2])?;
            Err(io::Error::other("the disk is full"))
        };

        let failed = run_export(take_export(&state, &folder, "Song", SilentTracks::Include).unwrap(), second_fails_half_written, |_| {});

        assert_eq!(failed, Err("Could not export “Song”: it could not be written: the disk is full".to_string()));
        assert_eq!(names_in(&folder), ["01 Keys.wav", "Song.mid"]);
        assert!(take_export(&state, &folder, "Song", SilentTracks::Include).is_ok(), "a failed export is no longer under way");
    }

    const VOX: &str = "audio/Vox.wav";
    const GTR: &str = "audio/Gtr.wav";
    const A_SECOND_AT_CD_RATE: usize = RATE as usize;
    const TAKE_LEVEL: f32 = 0.5;
    const BAR_FRAMES_AT_90_BPM: usize = RENDER_SAMPLE_RATE as usize * 4 * 2 / 3;
    const A_FADE_AT_EITHER_EDGE: usize = (EDGE_FADE_SECONDS * RENDER_SAMPLE_RATE as f32) as usize;
    const ONE_SILENT_BLOCK_OF_RING_OUT: usize = 256;

    fn a_second_of_audio_at_cd_rate(project_folder: &Path, file: &str) -> AudioSource {
        let level = vec![Stereo { left: TAKE_LEVEL, right: -TAKE_LEVEL }; A_SECOND_AT_CD_RATE];
        let path = disk::audio_file_in(project_folder, file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, wav_file(&level, RATE)).unwrap();
        AudioSource::new(file, 0, A_SECOND_AT_CD_RATE as u64, RATE)
    }

    fn add_audio_track_from_bar_2(project: &mut Project, name: &str, source: AudioSource) {
        let track = project.add_track_of_kind(name, TrackKind::Audio);
        let take = project.add_clip(Clip::audio(BAR, source));
        project.place_clip(track, take, BAR);
    }

    fn saved_in(state: &AppState, project_folder: &Path) {
        *state.where_saved.lock().unwrap() = WhereSaved::In(project_folder.to_path_buf());
    }

    fn stems_decoded_at_48_khz_from(project_folder: &Path, project: &Project) -> Vec<Render> {
        let files = audio_read_for(project, project_folder, RENDER_SAMPLE_RATE);
        let regions = audio_regions(project, RENDER_SAMPLE_RATE, |id| files.buffer(id));
        let tracks: Vec<TrackId> = project.tracks().iter().map(|track| track.id).collect();
        render_stems(project, &tracks, &regions)
    }

    fn frames_read_back(stem: &Path) -> Vec<Stereo> {
        let read = AudioPool::new(RENDER_SAMPLE_RATE);
        read.read(AudioId::new("stem"), stem.to_path_buf()).finished().unwrap().frames().to_vec()
    }

    #[test]
    fn with_the_device_at_44_1_khz_and_at_90_bpm_an_audio_tracks_stem_is_48_khz_and_its_take_lasts_a_second_at_48_khz() {
        let project_folder = scratch("cd-rate-project").with_file_name("Song.saw");
        let mut project = Project::new(90.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: 4 }).unwrap();
        let source = a_second_of_audio_at_cd_rate(&project_folder, VOX);
        add_audio_track_from_bar_2(&mut project, "Vox", source);
        let (state, _processor) = app_state_on_an_engine(Session::new(project.clone()), RATE);
        saved_in(&state, &project_folder);
        let folder = scratch("cd-rate");

        let notice = export_into(&state, &folder, "Song").unwrap();

        assert_eq!(notice, "Exported “Song.mid”, 1 stem and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1.");
        let stem = folder.join("01 Vox.wav");
        assert_eq!(wav_shape(std::fs::File::open(&stem).unwrap()).unwrap().rate, RENDER_SAMPLE_RATE);
        let frames = frames_read_back(&stem);
        assert_eq!(frames.len(), 4 * BAR_FRAMES_AT_90_BPM + ONE_SILENT_BLOCK_OF_RING_OUT);
        let (take_starts, take_ends) = (BAR_FRAMES_AT_90_BPM, BAR_FRAMES_AT_90_BPM + RENDER_SAMPLE_RATE as usize);
        let heard = |range: std::ops::Range<usize>| frames[range].iter().all(|frame| frame.left > TAKE_LEVEL / 2.0);
        let silent = |range: std::ops::Range<usize>| frames[range].iter().all(|frame| *frame == Stereo::SILENCE);
        assert!(silent(0..take_starts));
        assert!(heard(take_starts + A_FADE_AT_EITHER_EDGE..take_ends - A_FADE_AT_EITHER_EDGE));
        assert!(silent(take_ends..frames.len()));
        assert_eq!(std::fs::read(&stem).unwrap(), {
            let render = &stems_decoded_at_48_khz_from(&project_folder, &project)[0];
            wav_file(&render.frames, render.sample_rate)
        });
    }

    #[test]
    fn an_audio_clips_fade_in_is_in_its_stem_and_the_mix_as_it_is_heard() {
        let project_folder = scratch("faded-project").with_file_name("Song.saw");
        let mut project = Project::new(90.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: 4 }).unwrap();
        let half_a_second_at_cd_rate = A_SECOND_AT_CD_RATE as u64 / 2;
        let source = a_second_of_audio_at_cd_rate(&project_folder, VOX).faded(Fades { in_frames: half_a_second_at_cd_rate, out_frames: 0 });
        add_audio_track_from_bar_2(&mut project, "Vox", source);
        let (state, _processor) = app_state_on_an_engine(Session::new(project.clone()), RATE);
        saved_in(&state, &project_folder);
        let folder = scratch("faded");

        export_into(&state, &folder, "Song").unwrap();

        let stem = frames_read_back(&folder.join("01 Vox.wav"));
        let mix = frames_read_back(&folder.join("Song Mix.wav"));
        let a_quarter_second = RENDER_SAMPLE_RATE as usize / 4;
        let take_starts = BAR_FRAMES_AT_90_BPM;
        for heard in [&stem, &mix] {
            let steady = heard[take_starts + 3 * a_quarter_second].left;
            let half_way_in = heard[take_starts + a_quarter_second].left;
            assert!(steady.abs() > TAKE_LEVEL / 4.0);
            assert!((half_way_in / steady - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3, "half way into the fade: {half_way_in} of {steady}");
        }
        assert_eq!(std::fs::read(folder.join("01 Vox.wav")).unwrap(), {
            let render = &stems_decoded_at_48_khz_from(&project_folder, &project)[0];
            wav_file(&render.frames, render.sample_rate)
        });
    }

    #[test]
    fn two_audio_tracks_give_two_stems_numbered_among_the_instrument_tracks_stems() {
        let project_folder = scratch("two-audio-project").with_file_name("Song.saw");
        let mut project = two_bars();
        add_instrument_track(&mut project, "Keys", Sound::Synth, vec![Note::new(A4, 0, BAR, MODERATE)]);
        add_audio_track_from_bar_2(&mut project, "Vox", a_second_of_audio_at_cd_rate(&project_folder, VOX));
        add_instrument_track(&mut project, "Bass", Sound::Bass, vec![Note::new(A1, BAR, 4 * BAR, MODERATE)]);
        add_instrument_track(&mut project, "Kit", Sound::DrumKit, vec![Note::new(KICK, 0, QUARTER, MODERATE)]);
        add_audio_track_from_bar_2(&mut project, "Gtr", a_second_of_audio_at_cd_rate(&project_folder, GTR));
        let (state, _processor) = app_state_on_an_engine(Session::new(project.clone()), RATE);
        saved_in(&state, &project_folder);
        let folder = scratch("two-audio");

        let notice = export_into(&state, &folder, "Song").unwrap();

        assert_eq!(notice, "Exported “Song.mid”, 5 stems and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1.");
        let stems = ["01 Keys.wav", "02 Vox.wav", "03 Bass.wav", "04 Kit.wav", "05 Gtr.wav"];
        assert_eq!(names_in(&folder), [&stems[..], &["Song Mix.wav", "Song.mid"]].concat());
        for (stem, render) in stems.iter().zip(stems_decoded_at_48_khz_from(&project_folder, &project)) {
            assert_eq!(std::fs::read(folder.join(stem)).unwrap(), wav_file(&render.frames, render.sample_rate), "{stem}");
        }
        for audio in ["02 Vox.wav", "05 Gtr.wav"] {
            assert!(frames_read_back(&folder.join(audio)).iter().any(|frame| frame.left > TAKE_LEVEL / 2.0), "{audio} is heard");
        }
    }

    const TAKE_1: &str = "audio/Take 1.wav";
    const BAR_FRAMES_AT_120_BPM: usize = RENDER_SAMPLE_RATE as usize * 2;

    #[test]
    fn an_audio_file_gone_from_the_project_folder_silences_its_clips_bars_writes_every_stem_and_the_notice_names_the_clip() {
        let project_folder = scratch("gone-project").with_file_name("Song.saw");
        let mut project = two_bars();
        let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
        let take_1 = project.add_clip(Clip::audio(BAR, a_second_of_audio_at_cd_rate(&project_folder, TAKE_1)).named("Take 1"));
        project.place_clip(vox, take_1, 0);
        let take_2 = project.add_clip(Clip::audio(BAR, a_second_of_audio_at_cd_rate(&project_folder, VOX)).named("Take 2"));
        project.place_clip(vox, take_2, BAR);
        add_audio_track_from_bar_2(&mut project, "Gtr", a_second_of_audio_at_cd_rate(&project_folder, GTR));
        let (state, _processor) = app_state_on_an_engine(Session::new(project.clone()), RATE);
        saved_in(&state, &project_folder);
        let as_it_was = stems_decoded_at_48_khz_from(&project_folder, &project);
        std::fs::remove_file(disk::audio_file_in(&project_folder, VOX)).unwrap();
        let folder = scratch("gone");

        let notice = export_into(&state, &folder, "Song").unwrap();

        assert_eq!(
            notice,
            "Exported “Song.mid”, 2 stems and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1. The audio clip “Take 2” is silent in its stem and in the mix: its file audio/Vox.wav is missing or cannot be read. Put it back in the project folder and export again."
        );
        assert_eq!(names_in(&folder), ["01 Vox.wav", "02 Gtr.wav", "Song Mix.wav", "Song.mid"]);
        let vox_stem = frames_read_back(&folder.join("01 Vox.wav"));
        assert!(vox_stem[..BAR_FRAMES_AT_120_BPM].iter().any(|frame| frame.left > TAKE_LEVEL / 2.0), "bar 1 is heard");
        assert!(vox_stem[BAR_FRAMES_AT_120_BPM..].iter().all(|frame| *frame == Stereo::SILENCE), "the missing clip's bar is silent");
        assert_eq!(std::fs::read(folder.join("02 Gtr.wav")).unwrap(), wav_file(&as_it_was[1].frames, as_it_was[1].sample_rate));
    }

    #[test]
    fn an_audio_file_that_cannot_be_decoded_leaves_its_stem_silent_and_the_notice_names_its_clip() {
        let project_folder = scratch("undecodable-project").with_file_name("Song.saw");
        let mut project = two_bars();
        add_audio_track_from_bar_2(&mut project, "Vox", a_second_of_audio_at_cd_rate(&project_folder, VOX));
        let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
        saved_in(&state, &project_folder);
        std::fs::write(disk::audio_file_in(&project_folder, VOX), b"not a wav").unwrap();
        let folder = scratch("undecodable");

        let notice = export_into(&state, &folder, "Song").unwrap();

        assert!(notice.ends_with("is silent in its stem and in the mix: its file audio/Vox.wav is missing or cannot be read. Put it back in the project folder and export again."), "{notice}");
        assert!(frames_read_back(&folder.join("01 Vox.wav")).iter().all(|frame| *frame == Stereo::SILENCE));
    }

    #[test]
    fn a_project_with_no_folder_names_every_audio_clip_as_silent() {
        let mut project = two_bars();
        let source = AudioSource::new(VOX, 0, A_SECOND_AT_CD_RATE as u64, RATE);
        let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
        let take = project.add_clip(Clip::audio(BAR, source).named("Take 1"));
        project.place_clip(vox, take, 0);
        let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);

        let notice = export_into(&state, &scratch("no-folder"), "Untitled").unwrap();

        assert!(notice.ends_with("The audio clip “Take 1” is silent in its stem and in the mix: its file audio/Vox.wav is missing or cannot be read. Put it back in the project folder and export again."), "{notice}");
    }

    #[test]
    fn a_left_out_audio_tracks_missing_file_is_not_named_since_it_has_no_stem() {
        let mut project = two_bars();
        let source = AudioSource::new(VOX, 0, A_SECOND_AT_CD_RATE as u64, RATE);
        let vox = project.add_track_of_kind("Vox", TrackKind::Audio);
        let take = project.add_clip(Clip::audio(BAR, source).named("Take 1"));
        project.place_clip(vox, take, 0);
        project.apply(Command::SetTrackSetting { track: vox, setting: TrackSetting::Muted(true) }).unwrap();
        let folder = scratch("left-out-audio");

        let (notice, _) = export_choosing(Session::new(project), &folder, SilentTracks::LeaveOut);

        assert_eq!(notice, "Exported “Song.mid” and no stems to “Song Export”: drag them into Logic at bar 1.");
        assert_eq!(names_in(&folder), ["Song.mid"]);
    }

    #[test]
    fn with_every_audio_file_present_the_notice_says_nothing_of_missing_audio() {
        let project_folder = scratch("present-project").with_file_name("Song.saw");
        let mut project = two_bars();
        add_audio_track_from_bar_2(&mut project, "Vox", a_second_of_audio_at_cd_rate(&project_folder, VOX));
        let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
        saved_in(&state, &project_folder);

        let notice = export_into(&state, &scratch("present"), "Song").unwrap();

        assert_eq!(notice, "Exported “Song.mid”, 1 stem and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1.");
    }

    fn mix_in(folder: &Path) -> Vec<u8> {
        std::fs::read(folder.join("Song Mix.wav")).unwrap()
    }

    fn mixdown_padded_to(project: &Project, frames: u64) -> Vec<u8> {
        let mut mixdown = render_to_the_end(project, &[]).frames;
        mixdown.resize(frames as usize, Stereo::SILENCE);
        wav_file(&mixdown, RENDER_SAMPLE_RATE)
    }

    const HALF_THE_MASTER: u8 = 50;

    #[test]
    fn an_export_writes_the_whole_mix_beside_the_stems_as_the_engine_mixes_it_through_the_master_and_as_long_as_the_stems() {
        let mut session = keys_bass_and_kit();
        session.edit(vec![Command::SetMasterVolume { percent: HALF_THE_MASTER }]).unwrap();
        let project = session.project().clone();
        let folder = scratch("mix");

        let (notice, _) = export_choosing(session, &folder, SilentTracks::Include);

        assert_eq!(notice, "Exported “Song.mid”, 3 stems and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1.");
        assert_eq!(names_in(&folder), ["01 Keys.wav", "02 Bass.wav", "03 Kit.wav", "Song Mix.wav", "Song.mid"]);
        let stem_length = frames_in(&folder.join("01 Keys.wav"));
        assert_eq!(frames_in(&folder.join("Song Mix.wav")), stem_length);
        assert_eq!(wav_shape(std::fs::File::open(folder.join("Song Mix.wav")).unwrap()).unwrap().rate, RENDER_SAMPLE_RATE);
        assert_eq!(mix_in(&folder), mixdown_padded_to(&project, stem_length));
        let mut at_full = project.clone();
        at_full.apply(Command::SetMasterVolume { percent: saw_core::MASTER_AT_REST }).unwrap();
        assert_ne!(mix_in(&folder), mixdown_padded_to(&at_full, stem_length), "the master volume is heard in the mix");
        assert_stems_are(&folder, &project, &[("01 Keys.wav", 0), ("02 Bass.wav", 1), ("03 Kit.wav", 2)]);
    }

    #[test]
    fn a_muted_track_left_out_is_not_in_the_mix() {
        let folder = scratch("mix-left-out");

        let (_, project) = export_choosing(keys_bass_and_kit_with(&[(1, TrackSetting::Muted(true))]), &folder, SilentTracks::LeaveOut);

        let without_bass = export_of(&project, SilentTracks::LeaveOut).project;
        assert_eq!(mix_in(&folder), mixdown_padded_to(&without_bass, frames_in(&folder.join("01 Keys.wav"))));
    }

    #[test]
    fn a_muted_track_included_is_heard_in_the_mix_as_in_its_stem() {
        let folder = scratch("mix-included");

        let (_, project) = export_choosing(keys_bass_and_kit_with(&[(1, TrackSetting::Muted(true))]), &folder, SilentTracks::Include);

        let length = frames_in(&folder.join("01 Keys.wav"));
        assert_eq!(mix_in(&folder), mixdown_padded_to(&project.with_no_track_muted_or_soloed(), length));
        assert_ne!(mix_in(&folder), mixdown_padded_to(&project, length), "with its mute, Bass would be silent in the mix");
    }

    fn lowpass() -> saw_core::PluginRef {
        saw_core::PluginRef { id: "AULowpass".to_string(), state: Vec::new() }
    }

    fn with_an_effect_on_a_bus(mut session: Session) -> Session {
        session.edit(vec![Command::AddBus { name: "Drums".to_string() }]).unwrap();
        let bus = session.project().buses()[0].id;
        let kit = session.project().tracks()[2].id;
        session
            .edit(vec![
                Command::AddEffect { strip: saw_core::StripKey::Bus(bus), effect: lowpass() },
                Command::RouteTrack { track: kit, output: saw_core::Output::Bus(bus) },
            ])
            .unwrap();
        session
    }

    fn export_with_no_plugin_helper(session: Session, folder: &Path) -> Result<String, String> {
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let mut job = take_export(&state, folder, "Song", SilentTracks::Include).unwrap();
        job.helpers.program = PathBuf::from("/no/such/saw-plugin-helper");
        run_export(job, put_stem, |_| {})
    }

    fn assert_stopped_naming_the_plugin(failed: Result<String, String>, folder: &Path) {
        let failed = failed.unwrap_err();
        assert!(failed.starts_with("Could not export “Song”: "), "{failed}");
        assert!(failed.contains("the plugin “AULowpass” could not start"), "{failed}");
        assert_eq!(names_in(folder), ["Song.mid"]);
    }

    #[test]
    fn a_plugin_effect_on_a_bus_is_started_for_the_mix_and_one_that_cannot_start_stops_the_export_naming_it() {
        let folder = scratch("mix-bus-plugin");

        let failed = export_with_no_plugin_helper(with_an_effect_on_a_bus(keys_bass_and_kit()), &folder);

        assert_stopped_naming_the_plugin(failed, &folder);
    }

    #[test]
    fn a_plugin_effect_on_the_master_is_started_for_the_mix_and_one_that_cannot_start_stops_the_export_naming_it() {
        let mut session = keys_bass_and_kit();
        session.edit(vec![Command::AddEffect { strip: saw_core::StripKey::Master, effect: lowpass() }]).unwrap();
        let folder = scratch("mix-master-plugin");

        let failed = export_with_no_plugin_helper(session, &folder);

        assert_stopped_naming_the_plugin(failed, &folder);
    }

    #[test]
    fn with_a_switched_off_effect_on_the_bus_and_none_on_the_master_the_mix_needs_no_plugin() {
        let mut session = with_an_effect_on_a_bus(keys_bass_and_kit());
        let bus = session.project().buses()[0].clone();
        let switched_off = saw_core::Bus { strip: saw_core::Strip { effects_on: vec![false], ..bus.strip.clone() }, ..bus.clone() };
        session.edit(vec![Command::RemoveBus { bus: bus.id }, Command::RestoreBus { index: 0, bus: switched_off, routed: vec![session.project().tracks()[2].id], sends: Vec::new() }]).unwrap();
        let folder = scratch("mix-switched-off");

        let notice = export_with_no_plugin_helper(session, &folder).unwrap();

        assert!(notice.contains("“Song Mix.wav”"), "{notice}");
    }

    fn the_strips_a_built_in_goes_on(project: &Project) -> [saw_core::StripKey; 3] {
        [saw_core::StripKey::Track(project.tracks()[0].id), saw_core::StripKey::Bus(project.buses()[0].id), saw_core::StripKey::Master]
    }

    fn assert_heard_in_the_export_on_keys_the_drum_bus_and_the_master_and_rendered_the_same_reopened(effect: saw_core::PluginRef, named: &str) {
        let mut session = with_an_effect_on_a_bus(keys_bass_and_kit());
        let bus = session.project().buses()[0].id;
        session.edit(vec![Command::RemoveEffect { strip: saw_core::StripKey::Bus(bus), place: 0 }]).unwrap();
        let without = Session::new(session.project().clone());
        session.edit(the_strips_a_built_in_goes_on(session.project()).map(|strip| Command::AddEffect { strip, effect: effect.clone() }).to_vec()).unwrap();
        let reopened = Project::from_file_text(&session.project().to_file_text()).unwrap();
        for strip in the_strips_a_built_in_goes_on(&reopened) {
            assert_eq!(reopened.strip(strip).unwrap().effects, vec![effect.clone()], "{strip}");
        }
        let (as_made, as_reopened, as_without) = (scratch(named), scratch(&format!("{named}-reopened")), scratch(&format!("{named}-without")));

        export_with_no_plugin_helper(session, &as_made).unwrap();
        export_with_no_plugin_helper(Session::new(reopened), &as_reopened).unwrap();
        export_with_no_plugin_helper(without, &as_without).unwrap();

        assert_eq!(mix_in(&as_reopened), mix_in(&as_made));
        assert_ne!(mix_in(&as_without), mix_in(&as_made), "{named} is heard in the mix");
        let keys = |folder: &Path| std::fs::read(folder.join("01 Keys.wav")).unwrap();
        assert_eq!(keys(&as_reopened), keys(&as_made));
        assert_ne!(keys(&as_without), keys(&as_made), "{named} on Keys is heard in its stem");
    }

    #[test]
    fn saws_reverb_on_a_track_a_bus_and_the_master_is_heard_in_the_export_with_no_plugin_helper_and_saved_and_reopened_renders_the_same() {
        assert_heard_in_the_export_on_keys_the_drum_bus_and_the_master_and_rendered_the_same_reopened(saws_reverb(), "saws-reverb");
    }

    #[test]
    fn saws_filter_on_a_track_a_bus_and_the_master_is_heard_in_the_export_with_no_plugin_helper_and_saved_and_reopened_renders_the_same() {
        assert_heard_in_the_export_on_keys_the_drum_bus_and_the_master_and_rendered_the_same_reopened(saws_filter_at(0, 40, 400.0), "saws-filter");
    }

    #[test]
    fn a_curve_on_saws_filters_cutoff_after_an_effect_switched_off_is_heard_in_the_tracks_stem_and_the_mix_file_as_that_cutoff_saved() {
        let mut session = keys_bass_and_kit();
        let keys = saw_core::StripKey::Track(session.project().tracks()[0].id);
        session
            .edit(vec![
                Command::AddEffect { strip: keys, effect: saws_filter_at(0, 0, 300.0) },
                Command::AddEffect { strip: keys, effect: saws_filter_at(0, 40, 20_000.0) },
                Command::SwitchEffect { strip: keys, place: 0, on: false },
            ])
            .unwrap();
        let mut saved_there = Session::new(session.project().clone());
        let held_low_hz = saw_core::KnobScale::logarithmic(20.0, 20_000.0).units_at(0.3);
        saved_there.edit(vec![Command::SetEffect { strip: keys, place: 1, effect: saws_filter_at(0, 40, held_low_hz) }]).unwrap();
        let open = Session::new(session.project().clone());
        let of = saw_core::Automated::Control { strip: keys, effect: session.project().strip(keys).unwrap().effect_slots[1].id, control: saw_core::ControlId(saw_engine::Filter::CUTOFF) };
        session.edit(vec![Command::EditCurve { of, edit: saw_core::CurveEdit::Add { tick: 0, value: 0.3 } }]).unwrap();
        let (curved, as_saved, as_open) = (scratch("saws-filter-curved"), scratch("saws-filter-saved-there"), scratch("saws-filter-open"));

        export_with_no_plugin_helper(session, &curved).unwrap();
        export_with_no_plugin_helper(saved_there, &as_saved).unwrap();
        export_with_no_plugin_helper(open, &as_open).unwrap();

        let keys_stem = |folder: &Path| std::fs::read(folder.join("01 Keys.wav")).unwrap();
        assert_ne!(keys_stem(&curved), keys_stem(&as_open), "the curve is heard in the stem");
        assert_eq!(keys_stem(&curved), keys_stem(&as_saved), "as that cutoff saved, in the stem");
        assert_eq!(mix_in(&curved), mix_in(&as_saved), "and in the mix file");
    }

    fn scratch(test: &str) -> PathBuf {
        let folder = saw_test_folders::scratch(&format!("exporting-{test}"));
        folder.join("Song Export")
    }

    fn no_tracks() -> Export {
        export_of(&two_bars(), SilentTracks::Include)
    }

    #[test]
    fn a_saved_project_is_exported_under_its_name_into_a_folder_beside_its_own() {
        assert_eq!(
            export_panel(Some(Path::new("/Music/SAW/Song.saw")), Some(PathBuf::from("/Music/SAW")), &no_tracks()),
            ExportPanel {
                project_name: "Song".to_string(),
                title: "Export to Logic: a folder with only “Song.mid”.".to_string(),
                folder_name: "Song Export".to_string(),
                start_in: Some(PathBuf::from("/Music/SAW")),
            }
        );
        assert_eq!(
            export_panel(Some(Path::new("/Desktop/Waltz.saw")), Some(PathBuf::from("/Music/SAW")), &no_tracks()).start_in,
            Some(PathBuf::from("/Desktop"))
        );
    }

    #[test]
    fn the_panel_says_it_makes_a_folder_with_the_midi_file_and_a_wav_for_each_track_it_exports() {
        assert_eq!(panel_title_words("Song", 3, true), "Export to Logic: a folder with “Song.mid” and a WAV for each of its 3 tracks, and the whole mix as “Song Mix.wav”.");
        assert_eq!(panel_title_words("Song", 1, true), "Export to Logic: a folder with “Song.mid” and a WAV for its 1 track, and the whole mix as “Song Mix.wav”.");
        assert_eq!(panel_title_words("Song", 0, false), "Export to Logic: a folder with only “Song.mid”.");
    }

    #[test]
    fn the_panel_counts_the_tracks_the_export_keeps() {
        let session = keys_bass_and_kit_with(&[(0, TrackSetting::Muted(true))]);
        let title = |silent| export_panel(None, None, &export_of(session.project(), silent)).title;
        assert_eq!(title(SilentTracks::Include), "Export to Logic: a folder with “Untitled.mid” and a WAV for each of its 3 tracks, and the whole mix as “Untitled Mix.wav”.");
        assert_eq!(title(SilentTracks::LeaveOut), "Export to Logic: a folder with “Untitled.mid” and a WAV for each of its 2 tracks, and the whole mix as “Untitled Mix.wav”.");
    }

    #[test]
    fn a_project_never_saved_is_exported_as_untitled_from_the_projects_folder() {
        assert_eq!(
            export_panel(None, Some(PathBuf::from("/Music/SAW")), &no_tracks()),
            ExportPanel {
                project_name: "Untitled".to_string(),
                title: "Export to Logic: a folder with only “Untitled.mid”.".to_string(),
                folder_name: "Untitled Export".to_string(),
                start_in: Some(PathBuf::from("/Music/SAW")),
            }
        );
        assert_eq!(export_panel(None, None, &no_tracks()).start_in, None);
    }

    #[test]
    fn an_export_names_the_folder_and_the_file_to_drag_or_says_why_it_failed() {
        assert_eq!(exporting_words(Path::new("/Music/SAW/Song Export")), "Exporting to “Song Export”…");
        assert_eq!(
            exported_words(Path::new("/Music/SAW/Song Export"), "Song", 3, true),
            "Exported “Song.mid”, 3 stems and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1."
        );
        assert_eq!(
            could_not_start_words("Song", &io::Error::other("no threads left")),
            "Could not export “Song”: the export could not start: no threads left"
        );
        assert_eq!(
            exported_words(Path::new("/Music/SAW/Song Export"), "Song", 0, false),
            "Exported “Song.mid” and no stems to “Song Export”: drag them into Logic at bar 1."
        );
        assert_eq!(stems_words(1), "1 stem");
        assert_eq!(stems_words(0), "no stems");
        assert_eq!(
            could_not_export_words("Song", &StorageError::NotWritten("the disk is full".to_string())),
            "Could not export “Song”: it could not be written: the disk is full"
        );
    }

    #[test]
    fn exporting_leaves_the_unsaved_state_the_undo_history_and_the_open_proposal_as_they_were() {
        let mut session = demo_session();
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let proposal = rewrite_bar_1(&mut session);
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let as_it_was = |state: &AppState| {
            let session = state.session.lock().unwrap();
            (session.has_unsaved_changes(), session.done_step_ids(), session.redo_step_id(), session.proposal().map(|open| open.id), session.project().clone())
        };
        let before = as_it_was(&state);
        let folder = scratch("untouched");

        let notice = export_into(&state, &folder, "Song").unwrap();

        assert_eq!(notice, "Exported “Song.mid”, 1 stem and “Song Mix.wav” to “Song Export”: drag them into Logic at bar 1.");
        assert_eq!(as_it_was(&state), before);
        assert_eq!(before.3, Some(proposal));
        assert_eq!(std::fs::read(folder.join("Song.mid")).unwrap(), midi_file(&before.4, "Song"));
    }

    #[test]
    fn the_open_proposals_notes_are_not_in_the_exported_file_even_while_it_is_heard() {
        let mut session = demo_session();
        let proposal = rewrite_bar_1(&mut session);
        session.hear(Hearing::Proposal);
        let (state, _processor) = app_state_on_an_engine(session, RATE);
        let folder = scratch("no-proposal");

        export_into(&state, &folder, "Song").unwrap();
        state.session.lock().unwrap().accept(proposal).unwrap();

        let accepted = midi_file(state.session.lock().unwrap().project(), "Song");
        assert_ne!(std::fs::read(folder.join("Song.mid")).unwrap(), accepted);
    }

    #[test]
    fn an_export_that_fails_names_the_project_and_says_why() {
        let (state, _processor) = app_state_on_an_engine(demo_session(), RATE);
        let folder = scratch("refused");
        std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
        std::fs::write(&folder, b"a file").unwrap();

        assert_eq!(
            export_into(&state, &folder, "Song"),
            Err("Could not export “Song”: it could not be written: there is a file of that name, which is not a folder".to_string())
        );
    }

    fn longer_than_a_wav_holds() -> Session {
        let mut project = Project::new(20.0, TimeSignature::new(32, 2));
        project.apply(Command::SetLength { bars: 999 }).unwrap();
        project.add_track_playing("Keys", Sound::Synth);
        Session::new(project)
    }

    #[test]
    fn a_song_longer_than_a_wav_file_holds_is_refused_before_anything_is_written() {
        let (state, _processor) = app_state_on_an_engine(longer_than_a_wav_holds(), RATE);
        let folder = scratch("too-long");

        let refused = export_into(&state, &folder, "Song");

        assert_eq!(
            refused,
            Err("Could not export “Song”: it lasts longer than a WAV file can hold, about 4 hours; shorten the song or raise its tempo, then export again.".to_string())
        );
        assert!(!folder.exists());
        assert!(take_export(&state, &folder, "Song", SilentTracks::Include).is_ok(), "a refused export is no longer under way");
    }

    #[test]
    fn a_song_with_no_tracks_exports_its_midi_file_however_long() {
        let mut project = Project::new(20.0, TimeSignature::new(4, 4));
        project.apply(Command::SetLength { bars: 999 }).unwrap();
        let (state, _processor) = app_state_on_an_engine(Session::new(project), RATE);
        let folder = scratch("long-no-stems");

        let notice = export_into(&state, &folder, "Song").unwrap();

        assert_eq!(notice, "Exported “Song.mid” and no stems to “Song Export”: drag them into Logic at bar 1.");
        assert_eq!(names_in(&folder), ["Song.mid"]);
    }

    fn steps_of(state: &AppState, folder: &Path) -> Vec<ExportStep> {
        let mut steps = Vec::new();
        run_export(take_export(state, folder, "Song", SilentTracks::Include).unwrap(), put_stem, |step| steps.push(step)).unwrap();
        steps
    }

    fn step(file_name: &str, step: usize, of: usize) -> ExportStep {
        ExportStep { file_name: file_name.to_string(), step, of }
    }

    #[test]
    fn an_export_tells_each_file_as_it_starts_on_it_counted_out_of_all_of_them() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit(), RATE);
        let folder = scratch("steps");

        let steps = steps_of(&state, &folder);

        let expected = [step("Song.mid", 1, 5), step("01 Keys.wav", 2, 5), step("02 Bass.wav", 3, 5), step("03 Kit.wav", 4, 5), step("Song Mix.wav", 5, 5)];
        assert_eq!(steps, expected);
    }

    #[test]
    fn a_song_with_no_tracks_tells_only_its_midi_file() {
        let (state, _processor) = app_state_on_an_engine(Session::new(two_bars()), RATE);
        let folder = scratch("steps-no-tracks");

        assert_eq!(steps_of(&state, &folder), [step("Song.mid", 1, 1)]);
    }

    #[test]
    fn a_step_says_what_the_export_is_on_now_and_after_a_long_while_that_it_is_still_working() {
        let progress = export_progress(Path::new("/Music/Song Export"), &step("02 Bass.wav", 3, 5));

        assert_eq!(progress.now, "Exporting to “Song Export”: “02 Bass.wav”, 3 of 5…");
        assert_eq!(progress.still, "Still exporting to “Song Export”, on “02 Bass.wav”, 3 of 5…");
    }

    const SHOWN: &str = "/Music/Song Export/Song.mid";

    #[test]
    fn the_finished_words_reach_the_page_with_the_file_to_show_in_finder_named_in_finder() {
        let finished = ExportFinished { words: "Exported".to_string(), in_finder: Some(SHOWN.to_string()) };

        assert_eq!(serde_json::to_value(finished).unwrap(), serde_json::json!({ "words": "Exported", "inFinder": SHOWN }));
    }

    #[test]
    fn a_finished_export_ends_with_its_words_and_its_midi_file_to_show_in_finder() {
        let finished = export_end("Song", Path::new(SHOWN), || Ok("Exported “Song.mid” and no stems to “Song Export”: drag them into Logic at bar 1.".to_string()));

        assert_eq!(finished, ExportFinished { words: "Exported “Song.mid” and no stems to “Song Export”: drag them into Logic at bar 1.".to_string(), in_finder: Some(SHOWN.to_string()) });
    }

    #[test]
    fn a_failed_export_ends_with_why_and_nothing_to_show() {
        let finished = export_end("Song", Path::new(SHOWN), || Err("Could not export “Song”: it could not be written: the disk is full".to_string()));

        assert_eq!(finished, ExportFinished { words: "Could not export “Song”: it could not be written: the disk is full".to_string(), in_finder: None });
    }

    #[test]
    fn an_export_that_stops_part_way_with_a_panic_still_ends_saying_so_rather_than_exporting_for_ever() {
        let finished = export_end("Song", Path::new(SHOWN), || panic!("a plugin's answer was cut short"));

        assert_eq!(finished, ExportFinished { words: "Could not export “Song”: the export stopped unexpectedly: a plugin's answer was cut short".to_string(), in_finder: None });
    }

    #[test]
    fn a_panic_with_no_words_still_ends_saying_the_export_stopped() {
        let finished = export_end("Song", Path::new(SHOWN), || std::panic::panic_any(7));

        assert_eq!(finished.words, "Could not export “Song”: the export stopped unexpectedly: no reason was given");
    }

    #[test]
    fn the_panicked_export_lets_the_next_one_start() {
        let (state, _processor) = app_state_on_an_engine(keys_bass_and_kit(), RATE);
        let folder = scratch("after-a-panic");
        let job = take_export(&state, &folder, "Song", SilentTracks::Include).unwrap();

        export_end("Song", Path::new(SHOWN), move || run_export(job, |_, _, _| panic!("the disk went away"), |_| {}));

        assert!(take_export(&state, &folder, "Song", SilentTracks::Include).is_ok());
        assert_eq!(names_in(&folder), ["Song.mid"], "no half-rendered WAV is left behind");
    }

    fn one_wav_beside_an_earlier_one(test: &str) -> PathBuf {
        let folder = scratch(test);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Song.wav"), b"the earlier song").unwrap();
        folder
    }

    fn assert_only_the_earlier_one_is_there(folder: &Path) {
        assert_eq!(names_in(folder), ["Song.wav"]);
        assert_eq!(std::fs::read(folder.join("Song.wav")).unwrap(), b"the earlier song");
    }

    #[test]
    fn a_wav_rendered_into_place_replaces_the_file_of_its_name_only_once_it_is_whole() {
        let folder = one_wav_beside_an_earlier_one("into-place");
        let render = render_to_the_end(&keys_bass_and_kit().project().clone(), &[]);

        let placed = wav_rendered_into_place(&folder, "Song.wav", |wav| {
            wav.put(&render.frames)?;
            Ok(render.frames.len() as u64)
        })
        .unwrap();

        assert_eq!((placed.path, placed.frames), (folder.join("Song.wav"), render.frames.len() as u64));
        assert_eq!(std::fs::read(folder.join("Song.wav")).unwrap(), wav_file(&render.frames, RENDER_SAMPLE_RATE));
        assert_eq!(names_in(&folder), ["Song.wav"]);
    }

    #[test]
    fn a_wav_whose_render_fails_part_way_leaves_no_part_of_it_and_the_earlier_file_as_it_was() {
        let folder = one_wav_beside_an_earlier_one("render-fails");

        let failed = wav_rendered_into_place(&folder, "Song.wav", |wav| {
            wav.put(&[Stereo::SILENCE; 64])?;
            Err(io::Error::other("the plugin went away"))
        });

        assert!(failed.is_err());
        assert_only_the_earlier_one_is_there(&folder);
    }

    #[test]
    fn a_wav_whose_render_panics_part_way_leaves_no_part_of_it_and_the_earlier_file_as_it_was() {
        let folder = one_wav_beside_an_earlier_one("render-panics");

        let panicked = catch_unwind(AssertUnwindSafe(|| {
            wav_rendered_into_place(&folder, "Song.wav", |wav| {
                wav.put(&[Stereo::SILENCE; 64])?;
                panic!("a plugin's answer was cut short")
            })
        }));

        assert!(panicked.is_err());
        assert_only_the_earlier_one_is_there(&folder);
    }

    #[test]
    fn show_in_finder_refuses_a_path_that_is_not_whole() {
        assert_eq!(show_in_finder("Song Export/Song.mid".to_string()), Err(NOT_SHOWN.to_string()));
    }
}
