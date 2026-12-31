use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use saw_core::{BusId, Command, CommandError, Grid, HandStep, ProjectLens, StressOverride, SyllableSplit, WordWay, Place, PlaceStress, ClipId, NoteId, LiveSetting, CountInSwitch, Metronome, NoteRef, Pad, Project, RecordInput, SCALES, Session, Sound, StripSetting, TrackKind, TimeSignature, Track, TrackId, TrackSetting};
use saw_engine::output::OutputInfo;
#[cfg(not(feature = "check-copy"))]
use saw_engine::output::start_default_output;
use saw_engine::{AudioPool, DefaultMic, EngineHandle, Keyboards, KeysShowing, Sent, Sequence, audio_regions};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuEvent};
use tauri::{AppHandle, Manager};
use for_the_engine::ForTheEngine;
use where_saved::WhereSaved;
pub(crate) use view::{ProjectView, ScaleView, HearingDto, PickRowView, rows_of, TrackSettingDto, TimeSignatureDto, NoteRefDto, CommandDto, refs, commands_read, EditResult};

pub(crate) use editor_route::PageEditor;

#[cfg(target_os = "macos")]
mod apple_speech;
mod backups;
#[cfg(any(test, feature = "check-copy"))]
mod check_copy;
#[cfg(not(feature = "check-copy"))]
mod keychain;
mod asking;
mod brain;
mod chat_on_reopen;
mod click;
mod theme;
mod track_heads;
mod pane_widths;
mod song_map_height;
mod track_menu;
mod mix_checking;
mod mix_undo;
mod velocity_as_you_drag;
mod preferences;
mod summaries_made;
mod dictating;
mod dictation;
mod editions;
mod editor_route;
mod bounce;
mod exporting;
mod song_wav;
mod track_export;
mod file_menu;
mod files;
mod fixing_the_take;
mod humming;
mod importing;
mod setting_the_tone;
mod kept_file;
mod keyboard;
mod layouts;
mod learned_stresses;
mod saved_lenses;
mod kept_effect;
mod helper_life;
mod kept_helper;
mod kept_helpers;
mod lent_helpers;
mod leaving;
mod let_go;
mod menus;
mod meter_hold;
mod outside_apps;
mod playback;
mod safe_answer;
pub mod built_in_effects;
mod built_in_windows;
pub mod curved_knob_grabs;
pub mod effect_knobs;
pub mod effect_helpers;
pub mod effect_start;
pub mod for_the_engine;
pub mod helper_bundle;
pub mod helper_starts;
#[cfg(target_os = "macos")]
pub mod plugin_helper;
pub mod plugin_knob_turns;
pub mod plugin_controls;
mod about_window;
pub mod plugin_helpers;
pub mod plugin_scan;
mod plugin_tracks;
#[cfg(test)]
mod usage_descriptions;
mod quit;
mod recorder;
mod reporter;
mod safety_copy;
mod settings;
mod settings_window;
mod small_jobs;
mod sound_settings_page;
mod strip;
mod takes;
mod teach_sounds_window;
mod teaching;
mod teaching_rules;
pub mod this_copy;
mod toolbar;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod a_restart_keeps_the_turn;
#[cfg(test)]
mod a_slow_plugin_holds_nothing_up;
#[cfg(test)]
mod the_clips_shown_switch;
#[cfg(test)]
mod the_view_of_many_clips;
#[cfg(test)]
mod the_grid_choice;
#[cfg(test)]
mod the_layouts;
#[cfg(test)]
mod the_pane_widths;
#[cfg(test)]
mod the_song_map_height;
#[cfg(test)]
mod the_toolbar_choice;
#[cfg(test)]
mod saws_filter_heard;
#[cfg(test)]
mod saws_reverb_heard;
#[cfg(test)]
mod the_sound_menus_switch;
#[cfg(test)]
mod the_sound_settings_window;
#[cfg(test)]
mod the_buses_seen;
#[cfg(test)]
mod the_count_in_switch;
#[cfg(test)]
mod the_helpers_ship;
#[cfg(test)]
mod the_stable_copy;
#[cfg(test)]
mod the_milestone_check;
#[cfg(test)]
mod the_plugin_starters_run_off_the_main_thread;
#[cfg(test)]
mod the_record_snap_switch;
#[cfg(test)]
mod the_lens;
#[cfg(test)]
mod the_word_stresses;
#[cfg(test)]
mod the_saved_lenses;
#[cfg(test)]
mod the_stress_overrides;
#[cfg(test)]
mod the_metronome_switch;
mod tools;
mod versions;
mod view;
mod waveforms;
mod what_helpers_share;
mod where_saved;
mod while_recording;
#[cfg(target_os = "macos")]
mod window_picture;


struct AppState {
    engine: Arc<Mutex<EngineHandle>>,
    keys: KeysShowing,
    keyboards: Mutex<Keyboards>,
    session: Arc<Mutex<Session>>,
    where_saved: Arc<Mutex<WhereSaved>>,
    opened: Arc<AtomicU64>,
    outside_apps: Mutex<Option<saw_channel::Listening>>,
    reopen_forgone: AtomicBool,
    safety_copies: safety_copy::SafetyCopies,
    voice: Mutex<humming::Voice>,
    keeping_taught_sounds: Mutex<()>,
    takes: Mutex<takes::Takes>,
    recorder: Mutex<recorder::Gathering>,
    dictation: Mutex<dictation::Dictation>,
    editor: Arc<editor_route::EditorRoute>,
    audio: Arc<Mutex<AudioPool>>,
    in_edit_order: Arc<Mutex<()>>,
    audio_picks: Mutex<importing::AudioPicks>,
    example_picks: Mutex<setting_the_tone::ExamplePicks>,
    exporting: Arc<AtomicBool>,
    grid_step_sent: AtomicU64,
    plugins: Arc<Mutex<plugin_helpers::PluginHelpers>>,
    scan: Arc<Mutex<plugin_scan::PluginScan>>,
    find: plugin_scan::Find,
    learned_stresses: learned_stresses::LearnedStresses,
    saved_lenses: saved_lenses::SavedLenses,
    sample_rate: u32,
}

pub(crate) fn track_of(project: &Project, track: TrackId) -> Option<&Track> {
    project.tracks().iter().find(|there| there.id == track)
}

fn lock<'a, T>(mutex: &'a Mutex<T>, name: &str) -> Result<MutexGuard<'a, T>, String> {
    mutex.lock().map_err(|_| format!("{name} lock poisoned"))
}

fn held_through_a_panic<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn session_taken_now(session: &Mutex<Session>) -> Result<MutexGuard<'_, Session>, String> {
    let mut locked = lock(session, "session")?;
    locked.act_at(std::time::SystemTime::now());
    Ok(locked)
}

#[tauri::command]
fn toggle_playback(state: tauri::State<'_, AppState>) -> Result<(), String> {
    played_or_stopped(&state)
}

fn played_or_stopped(state: &AppState) -> Result<(), String> {
    let answer = lock(&state.engine, "engine").and_then(|mut engine| what_the_toggle_answers(engine.toggle()));
    if let Err(words) = &answer {
        eprintln!("play or stop: {words}");
    }
    answer
}

fn what_the_toggle_answers(sent: Sent) -> Result<(), String> {
    match sent {
        Sent::Queued => Ok(()),
        Sent::Stalled => Err("the audio thread has not run for a second or more, so the sound output may have stopped".to_string()),
    }
}

#[tauri::command]
fn seek(state: tauri::State<'_, AppState>, tick: u64) -> Result<(), String> {
    sought(&state, tick)
}

fn sought(state: &AppState, tick: u64) -> Result<(), String> {
    let frame = session_taken_now(&state.session)?
        .project()
        .frame_at_tick(tick, state.sample_rate);
    lock(&state.engine, "engine")?.seek(frame);
    Ok(())
}

#[tauri::command]
fn get_project(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    Ok(ProjectView::of(&*session_taken_now(&state.session)?))
}

fn with_the_switch_of(old: &Session, mut new: Session) -> Session {
    new.set_mix_changes_undoable(old.mix_changes_are_undo_steps());
    new.set_arrangement(old.arrangement());
    new
}

#[cfg(test)]
fn replace_session(state: &AppState, replacement: Session, folder: Option<PathBuf>, audio: AudioPool) -> Result<ProjectView, String> {
    replace_session_telling(state, replacement, folder, audio, testing::whatever_stands, |_| {}).map(|swapped| swapped.view)
}

pub(crate) struct SwappedIn {
    view: ProjectView,
    notice: Option<String>,
}

fn plugins_not_started_words(why: &str) -> String {
    format!("The song's plugins could not be started: {why}.")
}

fn replace_session_telling<E: From<String>>(
    state: &AppState,
    replacement: Session,
    folder: Option<PathBuf>,
    audio: AudioPool,
    leave: impl FnOnce(&let_go::Standing) -> Result<(), E>,
    on_step: impl FnMut(helper_starts::PluginsStarted),
) -> Result<SwappedIn, E> {
    let (view, starts) = {
        let mut session = session_taken_now(&state.session)?;
        let mut where_saved = lock(&state.where_saved, "where saved")?;
        let mut plugins = lock(&state.plugins, "plugins")?;
        let heard_last = plugin_helpers::edits_into(&mut session, plugins.edits_before_another_song());
        if let Err(not_left) = leave(&let_go::Standing::held(state.opened.load(Ordering::SeqCst), &session, &where_saved)) {
            drop((plugins, where_saved));
            if heard_last && let Err(error) = play_session(state, session) {
                eprintln!("the windows' last edits were not played before asking about them: {error}");
            }
            return Err(not_left);
        }
        state.reopen_forgone.store(true, Ordering::SeqCst);
        lock(&state.engine, "engine")?.stop();
        let mut for_the_engine = ForTheEngine::default();
        let starts = plugins.planned_for_another_project(replacement.project(), &mut for_the_engine);
        let mut engine = lock(&state.engine, "engine")?;
        let mut takes = lock(&state.takes, "takes")?;
        let mut voice = lock(&state.voice, "voice")?;
        let mut pool = lock(&state.audio, "audio")?;
        let mut picks = lock(&state.audio_picks, "audio picks")?;
        *session = with_the_switch_of(&session, replacement);
        *where_saved = WhereSaved::from(folder);
        state.opened.fetch_add(1, Ordering::SeqCst);
        state.keys.take_ended();
        *takes = takes::Takes::default();
        voice.drop_the_take();
        engine.stop();
        for_the_engine.handed_to(&mut *engine);
        engine.load(sequence_of(&session, &audio, state.sample_rate));
        engine.metronome(session.project().metronome());
        engine.seek(0);
        *pool = audio;
        *picks = importing::AudioPicks::default();
        (ProjectView::of(&session), starts)
    };
    if starts.is_empty() {
        return Ok(SwappedIn { view, notice: None });
    }
    Ok(match handed_over(state, starts.started_telling(on_step)) {
        Ok(session) => SwappedIn { view: ProjectView::of(&session), notice: None },
        Err(why) => SwappedIn { view, notice: Some(plugins_not_started_words(&why)) },
    })
}

#[tauri::command]
fn leaving_for_new(state: tauri::State<'_, AppState>, let_go: tauri::State<'_, let_go::LetGo>, unsaved_let_go: bool) {
    let_go.note_before_the_new_dialog(&state, unsaved_let_go);
}

#[tauri::command(async)]
fn new_project(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    let_go: tauri::State<'_, let_go::LetGo>,
    time_signature: TimeSignatureDto,
) -> Result<let_go::OrAskFirst<files::OpenedProject>, String> {
    made_new_or_asking_first(&app, &state, &let_go, Project::empty(time_signature.asked()?))
}

fn made_new_or_asking_first(app: &AppHandle, state: &AppState, let_go: &let_go::LetGo, project: Project) -> Result<let_go::OrAskFirst<files::OpenedProject>, String> {
    let made = let_go.making_new_once_settled(state, |handed_over| recorder::emit_handed_over(app, handed_over), |leave| made_new(state, project, leave).map(files::OpenedProject::new_song));
    backups::show_in_the_menu(app);
    let_go::left_or_asking_first(state, made)
}

fn made_new<E: From<String>>(state: &AppState, project: Project, leave: impl FnOnce(&let_go::Standing) -> Result<(), E>) -> Result<SwappedIn, E> {
    let project = layouts::with_the_layout_of(&*session_taken_now(&state.session)?, project);
    safety_copy::leaving(state, || replace_session_telling(state, Session::new(project), None, AudioPool::new(state.sample_rate), leave, |_| {}))
}

#[tauri::command(async)]
fn new_from_demo(app: AppHandle, state: tauri::State<'_, AppState>, let_go: tauri::State<'_, let_go::LetGo>) -> Result<let_go::OrAskFirst<files::OpenedProject>, String> {
    made_new_or_asking_first(&app, &state, &let_go, Project::demo())
}

#[derive(Debug, PartialEq)]
enum MenuChoice<'a> {
    FileItem(&'a str),
    RevertTo(&'a str),
    About,
    Settings,
    CustomizeToolbar,
    CustomizeStrip,
    TeachSounds,
    TrackHead(track_heads::Part),
    Layout(layouts::LayoutChoice<'a>),
    Track(track_menu::TrackChoice<'a>),
    NotOurs,
}

fn menu_choice(id: &str) -> MenuChoice<'_> {
    if file_menu::is_a_file_item(id) {
        MenuChoice::FileItem(id)
    } else if let Some(backup) = backups::backup_chosen_by(id) {
        MenuChoice::RevertTo(backup)
    } else if id == about_window::MENU_ID {
        MenuChoice::About
    } else if id == settings_window::MENU_ID {
        MenuChoice::Settings
    } else if id == toolbar::MENU_ID {
        MenuChoice::CustomizeToolbar
    } else if id == strip::MENU_ID {
        MenuChoice::CustomizeStrip
    } else if id == teach_sounds_window::MENU_ID {
        MenuChoice::TeachSounds
    } else if let Some(part) = track_heads::part_chosen_by(id) {
        MenuChoice::TrackHead(part)
    } else if let Some(choice) = layouts::layout_chosen_by(id) {
        MenuChoice::Layout(choice)
    } else if let Some(choice) = track_menu::track_choice_by(id) {
        MenuChoice::Track(choice)
    } else {
        MenuChoice::NotOurs
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match menu_choice(event.id().as_ref()) {
        MenuChoice::FileItem(id) => file_menu::file_item_chosen(app, id),
        MenuChoice::RevertTo(backup) => backups::backup_chosen(app, backup),
        MenuChoice::About => about_window::about_chosen(app),
        MenuChoice::Settings => settings_window::settings_chosen(app),
        MenuChoice::CustomizeToolbar => toolbar::customize_toolbar_chosen(app),
        MenuChoice::CustomizeStrip => strip::customize_strip_chosen(app),
        MenuChoice::TeachSounds => teach_sounds_window::teach_sounds_chosen(app),
        MenuChoice::TrackHead(part) => track_heads::part_chosen(app, part),
        MenuChoice::Layout(choice) => layouts::layout_chosen(app, choice),
        MenuChoice::Track(choice) => track_menu::track_chosen(app, choice),
        MenuChoice::NotOurs => {}
    }
}

fn app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::default(app)?;
    file_menu::add_file_items(app, &menu)?;
    about_window::replace_macos_about_item(app, &menu)?;
    settings_window::add_settings_item(app, &menu)?;
    track_heads::add_track_heads_menu(app, &menu)?;
    toolbar::add_customize_toolbar_item(app, &menu)?;
    layouts::add_layouts_menu(app, &menu)?;
    teach_sounds_window::add_teach_sounds_item(app, &menu)?;
    track_menu::add_track_menu(app, &menu)?;
    Ok(menu)
}

fn sequence_of(session: &Session, audio: &AudioPool, sample_rate: u32) -> Sequence {
    let audible = session.audible();
    let regions = audio_regions(&audible, sample_rate, |id| audio.buffer(id));
    Sequence::from_project_with_audio(&audible, sample_rate, &regions)
}

pub(crate) fn play_session<'a>(state: &'a AppState, session: MutexGuard<'a, Session>) -> Result<MutexGuard<'a, Session>, String> {
    state.playback().played(session)
}

pub(crate) fn handed_over(state: &AppState, started: helper_starts::Started) -> Result<MutexGuard<'_, Session>, String> {
    state.playback().handed_over(started)
}

fn change(
    state: &AppState,
    change: impl FnOnce(&mut Session) -> Result<Vec<NoteRef>, CommandError>,
) -> Result<EditResult, String> {
    let mut session = session_taken_now(&state.session)?;
    let outcome = change(&mut session);
    edit_answered(state, session, outcome)
}

fn change_with_the_windows_settled(
    state: &AppState,
    change: impl FnOnce(&mut Session) -> Result<Vec<NoteRef>, CommandError>,
) -> Result<EditResult, String> {
    let settled = plugin_helpers::the_windows_settled(&state.plugins)?;
    let mut session = session_taken_now(&state.session)?;
    let _a_window_with_no_change_leaves_the_session_as_it_was = plugin_helpers::edits_into(&mut session, settled);
    let outcome = change(&mut session);
    edit_answered(state, session, outcome)
}

fn edit_answered(
    state: &AppState,
    session: MutexGuard<'_, Session>,
    outcome: Result<Vec<NoteRef>, CommandError>,
) -> Result<EditResult, String> {
    let project_now = played_or_taken_again(state, session).map(|session| ProjectView::of(&session));
    EditResult::answered(outcome, project_now)
}

fn played_or_taken_again<'a>(state: &'a AppState, session: MutexGuard<'a, Session>) -> Result<MutexGuard<'a, Session>, String> {
    play_session(state, session).or_else(|problem| {
        eprintln!("an edit was made but could not be got ready to play: {problem}");
        session_taken_now(&state.session)
    })
}

#[tauri::command(async)]
fn apply_command(state: tauri::State<'_, AppState>, command: CommandDto) -> Result<EditResult, String> {
    let command = Command::try_from(command)?;
    change(&state, |session| session.edit(vec![command]))
}

fn sound_called(id: &str) -> Result<Sound, String> {
    Sound::with_id(id).ok_or_else(|| format!("there is no sound called \"{id}\""))
}

fn kind_called(word: &str) -> Result<TrackKind, String> {
    TrackKind::called(word).ok_or_else(|| format!("there is no sound called \"{word}\""))
}

#[tauri::command]
fn add_track(state: tauri::State<'_, AppState>, sound: String) -> Result<EditResult, String> {
    let kind = kind_called(&sound)?;
    change(&state, |session| {
        let added = track_added(session.project(), kind);
        session.edit(vec![added])
    })
}

fn track_added(project: &Project, kind: TrackKind) -> Command {
    let name = project.name_for_added_track();
    Command::AddTrack { name, kind }
}

#[tauri::command(async)]
fn duplicate_track(state: tauri::State<'_, AppState>, track_id: u32) -> Result<EditResult, String> {
    change_with_the_windows_settled(&state, |session| {
        let duplicated = track_duplicated(session.project(), TrackId(track_id));
        session.edit(vec![duplicated])
    })
}

#[tauri::command(async)]
fn new_bus(state: tauri::State<'_, AppState>, track_ids: Vec<u32>) -> Result<EditResult, String> {
    change(&state, |session| {
        let made = bus_made_for(session.project(), track_ids);
        session.edit(made)
    })
}

fn bus_made_for(project: &Project, track_ids: Vec<u32>) -> Vec<Command> {
    project.commands_making_a_bus_for(&track_ids.into_iter().map(TrackId).collect::<Vec<_>>())
}

fn track_duplicated(project: &Project, track: TrackId) -> Command {
    let name = copy_name(project, track);
    Command::DuplicateTrack { track, name }
}

fn copy_name(project: &Project, track: TrackId) -> String {
    track_of(project, track).map_or(String::new(), |t| project.next_copy_name(&t.name))
}

const AUDITION_VELOCITY: u8 = 100;

#[tauri::command]
fn audition_pad(state: tauri::State<'_, AppState>, pitch: u8) -> Result<(), String> {
    let pad = pad_written_as(pitch)?;
    lock(&state.engine, "engine")?.audition(pad, AUDITION_VELOCITY);
    Ok(())
}

fn pad_written_as(pitch: u8) -> Result<Pad, String> {
    Pad::at_pitch(pitch).ok_or_else(|| format!("no pad of the drum kit is written as pitch {pitch}"))
}

#[tauri::command]
fn set_track_setting(
    state: tauri::State<'_, AppState>,
    track_id: u32,
    setting: TrackSettingDto,
) -> Result<ProjectView, String> {
    track_setting_set(&state, TrackId(track_id), setting.into())
}

fn track_setting_set(state: &AppState, track: TrackId, setting: TrackSetting) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_track_setting(track, setting).map_err(|e| e.to_string())?;
    let session = play_session(state, session)?;
    Ok(ProjectView::of(&session))
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
enum BusSettingDto {
    Muted { on: bool },
    Soloed { on: bool },
    Volume { volume: f32 },
}

impl From<BusSettingDto> for StripSetting {
    fn from(dto: BusSettingDto) -> Self {
        match dto {
            BusSettingDto::Muted { on } => StripSetting::Muted(on),
            BusSettingDto::Soloed { on } => StripSetting::Soloed(on),
            BusSettingDto::Volume { volume } => StripSetting::Volume(volume),
        }
    }
}

#[tauri::command]
fn set_bus_setting(state: tauri::State<'_, AppState>, bus_id: u32, setting: BusSettingDto) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_bus_setting(BusId(bus_id), setting.into()).map_err(|e| e.to_string())?;
    let session = play_session(&state, session)?;
    Ok(ProjectView::of(&session))
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
enum LiveSettingDto {
    Tempo { bpm: f64 },
    MasterVolume { percent: u8 },
    #[serde(rename_all = "camelCase")]
    TrackPan { track_id: u32, pan: i8 },
    #[serde(rename_all = "camelCase")]
    SoundSettings { track_id: u32, settings: Option<sound_settings_page::SoundSettingsDto> },
    #[serde(rename_all = "camelCase")]
    Send { of: view::StripDto, bus_id: u32, amount: u8 },
    #[serde(rename_all = "camelCase")]
    BusPan { bus_id: u32, pan: i8 },
}

impl From<LiveSettingDto> for LiveSetting {
    fn from(setting: LiveSettingDto) -> Self {
        match setting {
            LiveSettingDto::Tempo { bpm } => LiveSetting::Tempo { bpm },
            LiveSettingDto::MasterVolume { percent } => LiveSetting::MasterVolume { percent },
            LiveSettingDto::TrackPan { track_id, pan } => LiveSetting::TrackPan { track: TrackId(track_id), pan },
            LiveSettingDto::SoundSettings { track_id, settings } => LiveSetting::SoundSettings {
                track: TrackId(track_id),
                settings: settings.map(Into::into),
            },
            LiveSettingDto::Send { of, bus_id, amount } => LiveSetting::Send { strip: of.into(), bus: saw_core::BusId(bus_id), amount },
            LiveSettingDto::BusPan { bus_id, pan } => LiveSetting::BusPan { bus: BusId(bus_id), pan },
        }
    }
}

fn dragged(session: &mut Session, setting: LiveSettingDto) -> Result<ProjectView, String> {
    session.drag(setting.into()).map_err(|e| e.to_string())?;
    Ok(ProjectView::of(session))
}

fn drag_ended(session: &mut Session) -> ProjectView {
    session.end_drag();
    ProjectView::of(session)
}

#[tauri::command]
fn drag_setting(state: tauri::State<'_, AppState>, setting: LiveSettingDto) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    let view = dragged(&mut session, setting);
    drop(play_session(&state, session)?);
    view
}

#[tauri::command]
fn end_drag(state: tauri::State<'_, AppState>) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    let view = drag_ended(&mut session);
    drop(play_session(&state, session)?);
    Ok(view)
}

#[tauri::command]
fn set_others_shown(app: AppHandle, state: tauri::State<'_, AppState>, shown: bool) -> Result<ProjectView, String> {
    layouts::kept_as_last_used(&app, &state, others_shown_set(&state, shown))
}

fn others_shown_set(state: &AppState, shown: bool) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_others_shown(shown);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_record_input(state: tauri::State<'_, AppState>, input: RecordInput) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_record_input(input);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_key_snap(state: tauri::State<'_, AppState>, on: bool) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_key_snap(on);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_metronome(state: tauri::State<'_, AppState>, on: bool) -> Result<ProjectView, String> {
    metronome_set(&state, Metronome::on_if(on))
}

fn metronome_set(state: &AppState, metronome: Metronome) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_metronome(metronome);
    lock(&state.engine, "engine")?.metronome(metronome);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_count_in(state: tauri::State<'_, AppState>, on: bool) -> Result<ProjectView, String> {
    count_in_set(&state, CountInSwitch::on_if(on))
}

#[tauri::command]
fn set_record_snap(state: tauri::State<'_, AppState>, on: bool) -> Result<ProjectView, String> {
    record_snap_set(&state, on)
}

fn record_snap_set(state: &AppState, on: bool) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_record_snap(on);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_lens(state: tauri::State<'_, AppState>, lens: Option<ProjectLens>) -> Result<ProjectView, String> {
    lens_set(&state, lens)
}

fn lens_set(state: &AppState, lens: Option<ProjectLens>) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_lens(lens);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_stress_override(state: tauri::State<'_, AppState>, language: String, word: String, stresses: String) -> Result<ProjectView, String> {
    stress_override_set(&state, &language, &word, &stresses)
}

fn stress_override_set(state: &AppState, language: &str, word: &str, stresses: &str) -> Result<ProjectView, String> {
    let marked = StressOverride::new(language, word, stresses)?;
    let mut session = session_taken_now(&state.session)?;
    session.set_stress_override(marked)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_syllable_split(state: tauri::State<'_, AppState>, language: String, word: String, syllables: String) -> Result<ProjectView, String> {
    syllable_split_set(&state, &language, &word, &syllables)
}

fn syllable_split_set(state: &AppState, language: &str, word: &str, syllables: &str) -> Result<ProjectView, String> {
    let typed = SyllableSplit::new(language, word, syllables)?;
    let mut session = session_taken_now(&state.session)?;
    session.set_syllable_split(typed)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_word_way(state: tauri::State<'_, AppState>, language: String, word: String, sounds: String) -> Result<ProjectView, String> {
    word_way_set(&state, &language, &word, &sounds)
}

fn word_way_set(state: &AppState, language: &str, word: &str, sounds: &str) -> Result<ProjectView, String> {
    let chosen = WordWay::new(language, word, sounds)?;
    let mut session = session_taken_now(&state.session)?;
    session.set_word_way(chosen)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_place_stress(state: tauri::State<'_, AppState>, track_id: u32, clip_id: u32, note_id: u32, language: String, word: String, stresses: String) -> Result<ProjectView, String> {
    place_stress_set(&state, Place { track: TrackId(track_id), note: NoteRef { clip: ClipId(clip_id), note: NoteId(note_id) } }, &language, &word, &stresses)
}

fn place_stress_set(state: &AppState, place: Place, language: &str, word: &str, stresses: &str) -> Result<ProjectView, String> {
    let marked = PlaceStress::new(place, language, word, stresses)?;
    let mut session = session_taken_now(&state.session)?;
    session.set_place_stress(marked)?;
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_clips_shown(app: AppHandle, state: tauri::State<'_, AppState>, shown: bool) -> Result<ProjectView, String> {
    layouts::kept_as_last_used(&app, &state, clips_shown_set(&state, shown))
}

fn clips_shown_set(state: &AppState, shown: bool) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_clips_shown(shown);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_sound_menus(app: AppHandle, state: tauri::State<'_, AppState>, shown: bool) -> Result<ProjectView, String> {
    layouts::kept_as_last_used(&app, &state, sound_menus_set(&state, shown))
}

fn sound_menus_set(state: &AppState, shown: bool) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_sound_menus(shown);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_grid(state: tauri::State<'_, AppState>, ticks: u64) -> Result<ProjectView, String> {
    grid_set(&state, ticks)
}

fn grid_set(state: &AppState, ticks: u64) -> Result<ProjectView, String> {
    let grid = Grid::of_ticks(ticks).ok_or_else(|| format!("{ticks} ticks is not a Grid step"))?;
    let mut session = session_taken_now(&state.session)?;
    session.set_grid(grid);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn set_grid_step(state: tauri::State<'_, AppState>, step: u64) {
    keep_grid_step(&state, step);
}

fn keep_grid_step(state: &AppState, step: u64) {
    state.grid_step_sent.store(step, Ordering::Relaxed);
}

fn grid_step_sent(state: &AppState) -> Option<u64> {
    Some(state.grid_step_sent.load(Ordering::Relaxed)).filter(|step| *step > 0)
}

fn count_in_set(state: &AppState, count_in: CountInSwitch) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.set_count_in(count_in);
    Ok(ProjectView::of(&session))
}

#[tauri::command]
fn mic_name(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(lock(&state.voice, "voice")?.mic_name())
}

#[tauri::command]
fn scales() -> Vec<ScaleView> {
    SCALES.iter().map(|scale| ScaleView { id: scale.id, name: scale.name }).collect()
}

#[tauri::command(async)]
fn apply_commands(state: tauri::State<'_, AppState>, commands: Vec<CommandDto>) -> Result<EditResult, String> {
    let commands = commands_read(commands)?;
    change(&state, |session| session.edit(commands))
}

#[tauri::command(async)]
fn undo(state: tauri::State<'_, AppState>) -> Result<EditResult, String> {
    change(&state, |session| Ok(session.undo()?.unwrap_or_default()))
}

#[tauri::command(async)]
fn redo(state: tauri::State<'_, AppState>) -> Result<EditResult, String> {
    change(&state, |session| Ok(session.redo()?.unwrap_or_default()))
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum HandStepDto {
    Command { command: CommandDto },
    Commands { commands: Vec<CommandDto> },
    Undo,
    Redo,
    UndoStep { step: u64 },
    AddTrack { sound: String },
    DuplicateTrack { track_id: u32 },
    NewBus { track_ids: Vec<u32> },
    ImportAudio { pick: u32, track_id: Option<u32>, bar: u32 },
}

fn hand_step(project: &Project, picks: &importing::AudioPicks, step: HandStepDto) -> Result<HandStep, String> {
    Ok(match step {
        HandStepDto::Command { command } => HandStep::Edit(vec![Command::try_from(command)?]),
        HandStepDto::Commands { commands } => HandStep::Edit(commands_read(commands)?),
        HandStepDto::Undo => HandStep::Undo,
        HandStepDto::Redo => HandStep::Redo,
        HandStepDto::UndoStep { step } => HandStep::UndoStep(step),
        HandStepDto::AddTrack { sound } => HandStep::Edit(vec![track_added(project, kind_called(&sound)?)]),
        HandStepDto::DuplicateTrack { track_id } => HandStep::Edit(vec![track_duplicated(project, TrackId(track_id))]),
        HandStepDto::NewBus { track_ids } => HandStep::Edit(bus_made_for(project, track_ids)),
        HandStepDto::ImportAudio { pick, track_id, bar } => {
            HandStep::Edit(vec![project.audio_placed(track_id.map(TrackId), bar, importing::waiting(picks, pick)?).map_err(|e| e.to_string())?])
        }
    })
}

#[tauri::command]
fn would_set_aside(state: tauri::State<'_, AppState>, step: HandStepDto) -> Result<bool, String> {
    let session = session_taken_now(&state.session)?;
    let step = hand_step(session.project(), &*lock(&state.audio_picks, "audio picks")?, step)?;
    Ok(session.would_set_aside(&step))
}

#[tauri::command(async)]
fn undo_step(state: tauri::State<'_, AppState>, step: u64) -> Result<StepUndoResult, String> {
    let mut undone = false;
    let edit = change(&state, |session| {
        undone = session.undo_step(step)?;
        Ok(Vec::new())
    })?;
    Ok(StepUndoResult { edit, undone })
}

#[derive(Serialize)]
struct StepUndoResult {
    #[serde(flatten)]
    edit: EditResult,
    undone: bool,
}

fn output_words(info: &OutputInfo) -> String {
    format!(
        "audio output: {} @ {} Hz, {} ch, buffer {}",
        info.device_name, info.sample_rate, info.channels, info.buffer_size
    )
}

fn launch_project() -> Project {
    Project::empty(TimeSignature::new(4, 4))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(feature = "check-copy")]
    let check_folder = check_copy::folder_or_refuse();
    #[cfg(not(feature = "check-copy"))]
    let (mut handle, info) = start_default_output().expect("failed to start audio output");
    #[cfg(feature = "check-copy")]
    let (mut handle, info) = check_copy::silent_output().expect("failed to start the silent clock");
    eprintln!("{}", output_words(&info));

    let project = launch_project();
    handle.load(Sequence::from_project(&project, info.sample_rate));
    let live_keys = handle.take_live_keys().expect("the live keys are handed out once, here");
    let recorded = handle.take_recorded().expect("the recorded notes are handed out once, here");
    let (keys, keyboards) = keyboard::open_keyboards(live_keys);

    let state = AppState {
        engine: Arc::new(Mutex::new(handle)),
        keys,
        keyboards: Mutex::new(keyboards),
        session: Arc::new(Mutex::new(Session::new(project))),
        where_saved: Arc::new(Mutex::new(WhereSaved::NotYet)),
        opened: Arc::default(),
        outside_apps: Mutex::new(None),
        reopen_forgone: AtomicBool::default(),
        safety_copies: safety_copy::SafetyCopies::default(),
        voice: Mutex::new(humming::Voice::from(Box::new(DefaultMic::default()))),
        keeping_taught_sounds: Mutex::default(),
        takes: Mutex::default(),
        recorder: Mutex::new(recorder::Gathering::from(recorded)),
        dictation: Mutex::new(dictation::Dictation::from(Box::new(apple_speech::AppleSpeech), Box::new(DefaultMic::default()))),
        editor: Arc::default(),
        audio: Arc::new(Mutex::new(AudioPool::new(info.sample_rate))),
        in_edit_order: Arc::default(),
        audio_picks: Mutex::default(),
        example_picks: Mutex::default(),
        exporting: Arc::default(),
        grid_step_sent: AtomicU64::default(),
        plugins: Arc::new(Mutex::new(plugin_helpers::PluginHelpers::new(plugin_tracks::live_helper_start(info.sample_rate)))),
        scan: Arc::default(),
        #[cfg(not(feature = "check-copy"))]
        find: plugin_scan::plugins_installed(),
        #[cfg(feature = "check-copy")]
        find: check_copy::apples_own_plugins(),
        learned_stresses: learned_stresses::LearnedStresses::default(),
        saved_lenses: saved_lenses::SavedLenses::default(),
        sample_rate: info.sample_rate,
    };
    let engine = Arc::clone(&state.engine);

    let builder = tauri::Builder::default();
    #[cfg(feature = "check-copy")]
    let builder = builder.manage(check_folder).manage(check_copy::KeyHeld::default()).activate_ignoring_other_apps(false);
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .manage(quit::MacosQuitState::default())
        .manage(quit::QuitPromptState::default())
        .manage(let_go::LetGo::default())
        .manage(settings::SetAsideAtLaunch::default())
        .menu(app_menu)
        .on_menu_event(on_menu_event)
        .on_window_event(quit::on_window_event)
        .setup(move |app| {
            #[cfg(feature = "check-copy")]
            check_copy::kept_back(app);
            settings::set_aside_at_launch(app.handle());
            learned_stresses::start_as_kept(app.handle());
            saved_lenses::start_as_kept(app.handle());
            layouts::start_as_kept(app.handle(), launch_project());
            mix_undo::start_as_kept(app.handle());
            click::start_as_kept(app.handle());
            theme::start_as_kept(app.handle());
            quit::answer_macos_quit_requests(app.handle());
            humming::taught_sounds_kept_for(app.handle(), &app.state::<AppState>());
            reporter::spawn_engine_reporter(app.handle().clone(), engine);
            recorder::spawn_recorder(app.handle().clone());
            keyboard::spawn_keyboard_watcher(app.handle().clone());
            dictating::spawn_dictation_listener(app.handle().clone());
            plugin_tracks::spawn_plugin_watcher(app.handle().clone());
            plugin_tracks::spawn_plugin_key_watcher(app.handle().clone());
            plugin_tracks::start_scan(app.handle());
            outside_apps::start_as_kept(app.handle());
            safety_copy::start_as_kept(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            toggle_playback,
            settings::settings_set_aside_notice,
            teaching::taught_sounds,
            teaching::start_teaching,
            teaching::stop_teaching,
            teaching::cancel_teaching,
            teaching::move_taught_sound,
            teaching::rename_taught_sound,
            teaching::delete_taught_sound,
            teaching::split_taught_hit,
            teaching::remove_taught_recording,
            teaching::play_taught_sound,
            teaching::play_taught_hit,
            teaching::play_taught_pad,
            fixing_the_take::take_to_fix,
            fixing_the_take::teach_take_hit,
            fixing_the_take::play_take_hit,
            fixing_the_take::take_fixed,
            plugin_tracks::restart_plugin,
            plugin_tracks::restart_plugin_named,
            plugin_tracks::open_plugin_window,
            plugin_tracks::open_effect_window,
            built_in_windows::effect_controls,
            built_in_windows::drag_effect_control,
            leaving::settle_before_leaving,
            plugin_tracks::plugins,
            plugin_tracks::rescan_plugins,
            recorder::record,
            dictating::start_dictation,
            dictating::stop_dictation,
            seek,
            get_project,
            leaving_for_new,
            new_project,
            new_from_demo,
            files::project_name,
            files::save_project,
            exporting::export_to_logic,
            song_wav::export_song_wav,
            bounce::bounce_track,
            exporting::show_in_finder,
            track_export::export_track,
            track_export::export_track_named,
            mix_checking::check_mix,
            files::open_saved_project,
            files::open_chosen_project,
            files::revert_to_backup,
            files::open_kept_version,
            versions::kept_versions,
            versions::keep_version,
            versions::rename_kept_version,
            versions::delete_kept_version,
            importing::pick_audio,
            setting_the_tone::pick_examples,
            setting_the_tone::measure_tone_example,
            setting_the_tone::tone_reading,
            setting_the_tone::kept_tone,
            setting_the_tone::forget_tone_examples,
            setting_the_tone::accept_tone,
            setting_the_tone::set_tone_swing_on,
            importing::import_audio,
            waveforms::audio_peaks,
            files::load_chat,
            files::save_chat,
            files::load_lyrics,
            files::load_chat_summary,
            files::reopen_last_project,
            files::set_window_title,
            quit::quit,
            quit::quit_if_saved,
            quit::music_unsaved_now,
            quit::call_off_quit,
            quit::quit_prompt_shown,
            asking::asking_before_discarding,
            asking::set_asking_before_discarding,
            velocity_as_you_drag::velocity_as_you_drag,
            velocity_as_you_drag::set_velocity_as_you_drag,
            mix_undo::undoing_claudes_mix_changes,
            mix_undo::set_undoing_claudes_mix_changes,
            preferences::remembering_preferences,
            preferences::set_remembering_preferences,
            preferences::preferences,
            preferences::change_preferences,
            click::click_sound,
            click::set_click_sound,
            click::try_the_click,
            track_heads::set_track_heads,
            pane_widths::set_pane_widths,
            song_map_height::set_song_map_height,
            track_heads::tick_track_heads,
            track_menu::show_track_menu,
            layouts::save_layout_as,
            layouts::apply_layout,
            layouts::set_arrangement,
            layouts::update_layout,
            layouts::delete_layout,
            theme::theme,
            theme::set_theme,
            theme::colour_theme,
            theme::set_colour_theme,
            theme::your_colour_themes,
            theme::keep_your_colour_themes,
            strip::strip,
            strip::set_strip,
            brain::brain,
            brain::set_brain,
            chat_on_reopen::chat_on_reopen,
            chat_on_reopen::set_chat_on_reopen,
            small_jobs::small_jobs_cheaper,
            small_jobs::set_small_jobs_cheaper,
            outside_apps::connect::ai_apps,
            outside_apps::connect::set_letting_ai_apps_connect,
            outside_apps::connect::take_back_ai_app,
            outside_apps::connect::install_in_claude_desktop,
            scales,
            set_track_setting,
            set_bus_setting,
            new_bus,
            drag_setting,
            end_drag,
            set_others_shown,
            set_record_input,
            set_key_snap,
            set_metronome,
            set_count_in,
            set_record_snap,
            set_lens,
            learned_stresses::word_stresses,
            learned_stresses::keep_word_stresses,
            learned_stresses::change_word_stresses,
            learned_stresses::start_new_word_stress_list,
            saved_lenses::saved_lenses,
            saved_lenses::keep_saved_lenses,
            saved_lenses::start_new_saved_lenses,
            set_stress_override,
            set_syllable_split,
            set_word_way,
            set_place_stress,
            set_clips_shown,
            set_sound_menus,
            set_grid,
            toolbar::set_toolbar_hidden,
            set_grid_step,
            mic_name,
            add_track,
            duplicate_track,
            audition_pad,
            keyboard::track_showing,
            keyboard::keyboards,
            apply_command,
            apply_commands,
            undo,
            redo,
            undo_step,
            would_set_aside,
            tools::set_project,
            tools::read_region,
            plugin_controls::plugin_controls,
            #[cfg(target_os = "macos")]
            window_picture::look_at_window,
            tools::tool_request,
            tools::chat_context,
            editor_route::answer_editor,
            tools::clip_at,
            tools::notes_starting_in,
            tools::notes_named,
            tools::selection_in_words,
            tools::change_track,
            tools::change_clip,
            tools::write_notes,
            tools::copy_bars,
            tools::copy_notes,
            tools::mix_track,
            tools::transform_notes,
            tools::put_words_on_notes,
            tools::accept_proposal,
            tools::reject_proposal,
            tools::bring_back,
            tools::claude_brings_back,
            tools::claude_may_import,
            tools::list_set_aside,
            tools::set_hearing,
            tools::pick_variation,
            tools::leave_out,
            tools::take_only_bars,
            tools::pick_variation_named,
            #[cfg(not(feature = "check-copy"))]
            keychain::get_api_key,
            #[cfg(not(feature = "check-copy"))]
            keychain::set_api_key,
            #[cfg(feature = "check-copy")]
            check_copy::check_keep_picture,
            #[cfg(feature = "check-copy")]
            check_copy::check_done,
            #[cfg(feature = "check-copy")]
            check_copy::check_script,
            #[cfg(feature = "check-copy")]
            check_copy::check_write_report,
            #[cfg(feature = "check-copy")]
            check_copy::check_save,
            #[cfg(feature = "check-copy")]
            check_copy::check_open,
            #[cfg(feature = "check-copy")]
            check_copy::check_songs,
            #[cfg(feature = "check-copy")]
            check_copy::check_export,
            #[cfg(feature = "check-copy")]
            check_copy::check_key,
            #[cfg(feature = "check-copy")]
            check_copy::check_read,
            #[cfg(feature = "check-copy")]
            check_copy::check_keep,
            #[cfg(feature = "check-copy")]
            check_copy::check_kept,
            #[cfg(feature = "check-copy")]
            check_copy::check_write_page,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(safety_copy::on_run_event);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{KeyView, WhySetAsideDto};
    use crate::testing::{DEMO_BAR_1_REWRITE, demo_session, edit_result, keys_of, note, page_json, rewrite_bar_1};
    use saw_core::{Automated, AutomationPoint, BusId, Clip, ClipId, ClipPlacement, CurveEdit, Cycling, Hearing, KINDS_OF_CHANGE, Key, Lyric, MissingAudio, Note, NotesWrite, PADS, SOUNDS, SectionId, StripKey, TrackChange, TrackColour, Transform, TransformTarget, Which, WhySetAside};

    fn edit(json: &str) -> Result<Command, String> {
        Command::try_from(serde_json::from_str::<CommandDto>(json).expect("the page's words for an edit"))
    }

    fn live(json: &str) -> LiveSettingDto {
        serde_json::from_str(json).expect("the page's words for a live setting")
    }

    #[test]
    fn the_master_volume_set_by_hand_reaches_the_core_as_one_undo_step() {
        let mut session = demo_session();

        session.edit(vec![edit(r#"{"type":"setMasterVolume","percent":70}"#).unwrap()]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["masterVolume"], 70);
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn the_master_volumes_live_change_and_the_drags_end_reach_the_core() {
        let mut session = demo_session();

        let mid_drag = page_json(dragged(&mut session, live(r#"{"type":"masterVolume","percent":40}"#)).unwrap());
        assert_eq!(mid_drag["masterVolume"], 40, "heard at once");
        assert_eq!(mid_drag["doneSteps"], serde_json::json!([]), "not yet a step");

        let ended = page_json(drag_ended(&mut session));
        assert_eq!(ended["masterVolume"], 40);
        assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(1), "the drag is one step");
        session.undo().unwrap();
        assert_eq!(session.project().master_volume(), 100);
    }

    #[test]
    fn a_run_of_tempo_nudges_reaches_the_core_live_and_is_one_undo_step() {
        let mut session = demo_session();
        let before = session.project().tempo_bpm();

        dragged(&mut session, live(r#"{"type":"tempo","bpm":121.5}"#)).unwrap();
        let mid_run = page_json(dragged(&mut session, live(r#"{"type":"tempo","bpm":122.5}"#)).unwrap());
        assert_eq!(mid_run["tempoBpm"], 122.5, "heard at once");
        assert_eq!(mid_run["doneSteps"], serde_json::json!([]), "not yet a step");

        let ended = page_json(drag_ended(&mut session));
        assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(1), "the run is one step");
        session.undo().unwrap();
        assert_eq!(session.project().tempo_bpm(), before);
    }

    #[test]
    fn a_live_master_volume_past_the_top_is_refused_with_the_cores_reason() {
        let mut session = demo_session();

        let refused = dragged(&mut session, live(r#"{"type":"masterVolume","percent":101}"#)).err().unwrap();

        assert!(refused.contains("cannot make it louder"), "{refused}");
    }

    #[test]
    fn a_tracks_pan_set_by_hand_reaches_the_core_as_one_undo_step() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id.0;

        session.edit(vec![edit(&format!(r#"{{"type":"setTrackPan","trackId":{track},"pan":-30}}"#)).unwrap()]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["tracks"][0]["pan"], -30);
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn a_pans_live_change_and_the_drags_end_reach_the_core() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id.0;

        let mid_drag = page_json(dragged(&mut session, live(&format!(r#"{{"type":"trackPan","trackId":{track},"pan":30}}"#))).unwrap());
        assert_eq!(mid_drag["tracks"][0]["pan"], 30, "heard at once");
        assert_eq!(mid_drag["doneSteps"], serde_json::json!([]), "not yet a step");

        let ended = page_json(drag_ended(&mut session));
        assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(1), "the drag is one step");
        session.undo().unwrap();
        assert_eq!(session.project().tracks()[0].strip.pan.towards_the_right(), 0);
    }

    fn session_with_a_bus() -> (Session, u32, u32) {
        let mut session = demo_session();
        session.edit(vec![Command::AddBus { name: "Verb".into() }]).unwrap();
        let (track, bus) = (session.project().tracks()[0].id.0, session.project().buses()[0].id.0);
        (session, track, bus)
    }

    #[test]
    fn the_pages_words_for_a_send_to_a_bus_are_the_ones_read_here() {
        let strip = StripKey::Track(TrackId(2));
        let track = r#"{"strip":"track","track":2}"#;

        assert_eq!(edit(&format!(r#"{{"type":"addSend","of":{track},"place":1,"busId":7}}"#)), Ok(Command::AddSend { strip, place: 1, bus: BusId(7), amount: 0 }));
        assert_eq!(edit(&format!(r#"{{"type":"removeSend","of":{track},"busId":7}}"#)), Ok(Command::RemoveSend { strip, bus: BusId(7) }));
        assert_eq!(edit(&format!(r#"{{"type":"setSend","of":{track},"busId":7,"amount":35}}"#)), Ok(Command::SetSend { strip, bus: BusId(7), amount: 35 }));
        assert_eq!(
            LiveSetting::from(live(&format!(r#"{{"type":"send","of":{track},"busId":7,"amount":35}}"#))),
            LiveSetting::Send { strip, bus: BusId(7), amount: 35 }
        );
    }

    #[test]
    fn a_send_added_by_hand_starts_at_nothing_and_is_one_undo_step() {
        let (mut session, track, bus) = session_with_a_bus();

        session.edit(vec![edit(&format!(r#"{{"type":"addSend","of":{{"strip":"track","track":{track}}},"place":0,"busId":{bus}}}"#)).unwrap()]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["tracks"][0]["sends"], serde_json::json!([{"busId": bus, "amount": 0, "curve": []}]));
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(2));
        session.undo().unwrap();
        assert!(session.project().tracks()[0].strip.sends.is_empty());
    }

    #[test]
    fn a_sends_live_change_and_the_drags_end_reach_the_core_as_one_step() {
        let (mut session, track, bus) = session_with_a_bus();
        let of = format!(r#"{{"strip":"track","track":{track}}}"#);
        session.edit(vec![edit(&format!(r#"{{"type":"addSend","of":{of},"place":0,"busId":{bus}}}"#)).unwrap()]).unwrap();

        let mid_drag = page_json(dragged(&mut session, live(&format!(r#"{{"type":"send","of":{of},"busId":{bus},"amount":40}}"#))).unwrap());
        assert_eq!(mid_drag["tracks"][0]["sends"][0]["amount"], 40, "heard at once");
        assert_eq!(mid_drag["doneSteps"].as_array().map(Vec::len), Some(2), "not yet a step");

        let ended = page_json(drag_ended(&mut session));
        assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(3), "the drag is one step");
        session.undo().unwrap();
        assert_eq!(session.project().tracks()[0].strip.sends[0].amount.percent(), 0);
    }

    #[test]
    fn a_send_taken_off_by_hand_is_one_undo_step() {
        let (mut session, track, bus) = session_with_a_bus();
        let of = format!(r#"{{"strip":"track","track":{track}}}"#);
        session.edit(vec![edit(&format!(r#"{{"type":"addSend","of":{of},"place":0,"busId":{bus}}}"#)).unwrap()]).unwrap();

        session.edit(vec![edit(&format!(r#"{{"type":"removeSend","of":{of},"busId":{bus}}}"#)).unwrap()]).unwrap();

        assert!(session.project().tracks()[0].strip.sends.is_empty());
        session.undo().unwrap();
        assert_eq!(session.project().tracks()[0].strip.sends.len(), 1);
    }

    #[test]
    fn the_pages_words_for_a_bus_are_the_ones_read_here() {
        let bus = BusId(7);

        assert_eq!(edit(r#"{"type":"renameBus","busId":7,"name":"Drums"}"#), Ok(Command::RenameBus { bus, name: "Drums".into() }));
        assert_eq!(edit(r#"{"type":"removeBus","busId":7}"#), Ok(Command::RemoveBus { bus }));
        assert_eq!(edit(r#"{"type":"routeTrack","trackId":2,"busId":7}"#), Ok(Command::RouteTrack { track: TrackId(2), output: saw_core::Output::Bus(bus) }));
        assert_eq!(edit(r#"{"type":"routeTrack","trackId":2,"busId":null}"#), Ok(Command::RouteTrack { track: TrackId(2), output: saw_core::Output::Master }));
        assert_eq!(edit(r#"{"type":"setBusPan","busId":7,"pan":-20}"#), Ok(Command::SetBusPan { bus, pan: -20 }));
        assert_eq!(LiveSetting::from(live(r#"{"type":"busPan","busId":7,"pan":-20}"#)), LiveSetting::BusPan { bus, pan: -20 });
        assert_eq!(
            edit(r#"{"type":"addEffect","of":{"strip":"bus","bus":7},"pluginId":"au:x"}"#),
            Ok(Command::AddEffect { strip: StripKey::Bus(bus), effect: saw_core::PluginRef { id: "au:x".into(), state: Vec::new() } })
        );
        assert_eq!(edit(r#"{"type":"setSend","of":{"strip":"bus","bus":7},"busId":8,"amount":5}"#), Ok(Command::SetSend { strip: StripKey::Bus(bus), bus: BusId(8), amount: 5 }));
    }

    #[test]
    fn a_buss_fader_mute_and_solo_are_read_as_its_strip_settings() {
        let read = |json: &str| StripSetting::from(serde_json::from_str::<BusSettingDto>(json).expect("the page's words for a bus setting"));

        assert_eq!(read(r#"{"type":"muted","on":true}"#), StripSetting::Muted(true));
        assert_eq!(read(r#"{"type":"soloed","on":false}"#), StripSetting::Soloed(false));
        assert_eq!(read(r#"{"type":"volume","volume":0.5}"#), StripSetting::Volume(0.5));
    }

    #[test]
    fn a_new_bus_for_a_track_is_made_and_routed_in_one_undo_step() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id;

        let HandStep::Edit(commands) = hand_step_read(session.project(), &format!(r#"{{"type":"newBus","trackIds":[{}]}}"#, track.0)).unwrap() else {
            panic!("a new bus is an edit")
        };
        session.edit(commands).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["buses"][0]["name"], "Bus 1");
        assert_eq!(view["tracks"][0]["outputBus"], view["buses"][0]["id"]);
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn a_buss_pan_drag_reaches_the_core_as_one_step() {
        let (mut session, _, bus) = session_with_a_bus();

        let mid_drag = page_json(dragged(&mut session, live(&format!(r#"{{"type":"busPan","busId":{bus},"pan":-40}}"#))).unwrap());
        assert_eq!(mid_drag["buses"][0]["pan"], -40, "heard at once");

        let ended = page_json(drag_ended(&mut session));
        assert_eq!(ended["doneSteps"].as_array().map(Vec::len), Some(2), "making the bus, then the drag");
    }

    #[test]
    fn the_pages_words_for_each_edit_are_the_ones_read_here() {
        assert_eq!(
            edit(r#"{"type":"addNote","trackId":2,"pitch":60,"startTick":480,"durationTicks":240,"velocity":100}"#),
            Ok(Command::AddNote {
                track: TrackId(2),
                pitch: 60,
                start_tick: 480,
                duration_ticks: 240,
                velocity: 100,
                lyric: Lyric::NONE,
            })
        );
        assert_eq!(
            edit(r#"{"type":"moveNotes","notes":[{"clipId":1,"noteId":2},{"clipId":3,"noteId":4}],"deltaTicks":-120,"deltaPitch":-7}"#),
            Ok(Command::MoveNotes {
                notes: vec![note(1, 2), note(3, 4)],
                delta_ticks: -120,
                delta_pitch: -7,
            })
        );
        assert_eq!(
            edit(r#"{"type":"resizeNotes","notes":[{"clipId":1,"noteId":2}],"deltaTicks":-60}"#),
            Ok(Command::ResizeNotes {
                notes: vec![note(1, 2)],
                delta_ticks: -60,
            })
        );
        assert_eq!(
            edit(r#"{"type":"deleteNotes","notes":[{"clipId":5,"noteId":6}]}"#),
            Ok(Command::DeleteNotes { notes: vec![note(5, 6)] })
        );
        assert_eq!(
            edit(r#"{"type":"quantiseNotes","notes":[{"clipId":1,"noteId":2}],"stepTicks":240}"#),
            Ok(Command::QuantiseNotes {
                notes: vec![note(1, 2)],
                step_ticks: 240,
            })
        );
        assert_eq!(
            edit(r#"{"type":"snapNoteEnds","notes":[{"clipId":1,"noteId":2}],"stepTicks":240}"#),
            Ok(Command::SnapNoteEnds {
                notes: vec![note(1, 2)],
                step_ticks: 240,
            })
        );
        assert_eq!(
            edit(r#"{"type":"swingNotes","notes":[{"clipId":1,"noteId":2}],"stepTicks":480,"percent":60}"#),
            Ok(Command::SwingNotes {
                notes: vec![note(1, 2)],
                step_ticks: 480,
                percent: 60,
            })
        );
        assert_eq!(edit(r#"{"type":"setLength","bars":16}"#), Ok(Command::SetLength { bars: 16 }));
        assert_eq!(
            edit(r#"{"type":"setCycle","startTick":960,"endTick":7680}"#),
            Ok(Command::SetLoop {
                start_tick: 960,
                end_tick: 7680,
            })
        );
        assert_eq!(edit(r#"{"type":"setCycling","on":false}"#), Ok(Command::SetCycling { cycling: Cycling::Off }));
        assert_eq!(edit(r#"{"type":"setCycling","on":true}"#), Ok(Command::SetCycling { cycling: Cycling::On }));
        assert_eq!(edit(r#"{"type":"setTempo","bpm":92.5}"#), Ok(Command::SetTempo { bpm: 92.5 }));
        assert_eq!(
            edit(r#"{"type":"setTimeSignature","timeSignature":{"numerator":3,"denominator":4}}"#),
            Ok(Command::SetTimeSignature { time_signature: saw_core::TimeSignature::new(3, 4) })
        );
        assert!(edit(r#"{"type":"setTimeSignature","timeSignature":{"numerator":3,"denominator":5}}"#).is_err());
        assert_eq!(
            edit(r#"{"type":"renameTrack","trackId":3,"name":"Lead"}"#),
            Ok(Command::RenameTrack {
                track: TrackId(3),
                name: "Lead".to_string(),
            })
        );
        assert_eq!(edit(r#"{"type":"setTrackColour","trackId":4,"colour":"teal"}"#), Ok(Command::SetTrackColour { track: TrackId(4), colour: TrackColour::Teal }));
        assert_eq!(edit(r#"{"type":"setTrackLocked","trackId":4,"locked":true}"#), Ok(Command::SetTrackLocked { track: TrackId(4), locked: true }));
        assert_eq!(edit(r#"{"type":"removeTrack","trackId":4}"#), Ok(Command::RemoveTrack { track: TrackId(4) }));
        assert_eq!(edit(r#"{"type":"moveTrack","trackId":4,"place":0}"#), Ok(Command::MoveTrack { track: TrackId(4), place: 0 }));
        assert_eq!(
            edit(r#"{"type":"addSection","name":"Chorus 1","startTick":7680,"endTick":15360}"#),
            Ok(Command::AddSection { name: "Chorus 1".to_string(), start_tick: 7680, end_tick: 15360 })
        );
        assert_eq!(
            edit(r#"{"type":"renameSection","sectionId":5,"name":"Bridge"}"#),
            Ok(Command::RenameSection { section: SectionId(5), name: "Bridge".to_string() })
        );
        assert_eq!(
            edit(r#"{"type":"setSectionRange","sectionId":5,"startTick":0,"endTick":3840}"#),
            Ok(Command::SetSectionRange { section: SectionId(5), start_tick: 0, end_tick: 3840 })
        );
        assert_eq!(edit(r#"{"type":"removeSection","sectionId":5}"#), Ok(Command::RemoveSection { section: SectionId(5) }));
        assert_eq!(edit(r#"{"type":"splitClip","clipId":3,"bar":9}"#), Ok(Command::SplitClip { clip: ClipId(3), bar: 9 }));
        assert_eq!(
            edit(r#"{"type":"renameClip","clipId":3,"name":"Fill"}"#),
            Ok(Command::RenameClip {
                clip: ClipId(3),
                name: "Fill".to_string(),
            })
        );
        assert_eq!(edit(r#"{"type":"deleteClip","clipId":3}"#), Ok(Command::DeleteClip { clip: ClipId(3) }));
        assert_eq!(
            edit(r#"{"type":"fadeClip","clipId":3,"inFrames":48000,"outFrames":0}"#),
            Ok(Command::FadeClip { clip: ClipId(3), fades: saw_core::Fades { in_frames: 48_000, out_frames: 0 } })
        );
        assert_eq!(edit(r#"{"type":"crossfadeClips","clipId":3,"frames":24000}"#), Ok(Command::CrossfadeClips { clip: ClipId(3), frames: 24_000 }));
        assert_eq!(
            edit(r#"{"type":"moveClip","clipId":3,"startTick":30720}"#),
            Ok(Command::MoveClip { clip: ClipId(3), start_tick: 30720, to_track: None })
        );
        assert_eq!(
            edit(r#"{"type":"moveClip","clipId":3,"startTick":30720,"toTrackId":2}"#),
            Ok(Command::MoveClip { clip: ClipId(3), start_tick: 30720, to_track: Some(TrackId(2)) })
        );
        assert_eq!(
            edit(r#"{"type":"duplicateClip","clipId":3,"startTick":15360}"#),
            Ok(Command::DuplicateClip { clip: ClipId(3), start_tick: 15360, to_track: None })
        );
        assert_eq!(
            edit(r#"{"type":"duplicateClip","clipId":3,"startTick":15360,"toTrackId":2}"#),
            Ok(Command::DuplicateClip { clip: ClipId(3), start_tick: 15360, to_track: Some(TrackId(2)) })
        );
        assert_eq!(
            edit(r#"{"type":"resizeClip","clipId":3,"startTick":3840,"endTick":7680}"#),
            Ok(Command::ResizeClip {
                clip: ClipId(3),
                start_tick: 3840,
                end_tick: 7680
            })
        );
        assert_eq!(
            edit(r#"{"type":"loopClip","clipId":3,"endTick":30720}"#),
            Ok(Command::LoopClip { clip: ClipId(3), end_tick: 30720 })
        );
        assert_eq!(
            edit(r#"{"type":"createClip","trackId":2,"startTick":30720,"endTick":46080,"name":""}"#),
            Ok(Command::CreateClip {
                track: TrackId(2),
                start_tick: 30720,
                end_tick: 46080,
                name: String::new(),
            })
        );
        assert_eq!(
            edit(r#"{"type":"fillGaps","trackId":2,"startTick":30720,"endTick":34560}"#),
            Ok(Command::FillGaps {
                track: TrackId(2),
                start_tick: 30720,
                end_tick: 34560,
            })
        );
        assert_eq!(edit(r#"{"type":"setKey","key":null}"#), Ok(Command::SetKey { key: None }));
    }

    #[test]
    fn each_note_of_a_velocity_edit_comes_with_the_velocity_it_is_to_have() {
        assert_eq!(
            edit(r#"{"type":"setVelocities","notes":[{"clipId":1,"noteId":2,"velocity":90},{"clipId":1,"noteId":3,"velocity":30}]}"#),
            Ok(Command::SetVelocities {
                notes: vec![(note(1, 2), 90), (note(1, 3), 30)],
            })
        );
    }

    #[test]
    fn the_page_sets_lyrics_and_pastes_a_sung_note_in_its_own_words() {
        let sung = |text| Lyric::new(text).unwrap();
        assert_eq!(
            edit(r#"{"type":"setLyrics","notes":[{"clipId":1,"noteId":2,"lyric":"twin"},{"clipId":1,"noteId":3,"lyric":""}]}"#),
            Ok(Command::SetLyrics { notes: vec![(note(1, 2), sung("twin")), (note(1, 3), Lyric::NONE)] })
        );
        assert_eq!(
            edit(r#"{"type":"addNote","trackId":2,"pitch":60,"startTick":480,"durationTicks":240,"velocity":100,"lyric":"star"}"#),
            Ok(Command::AddNote { track: TrackId(2), pitch: 60, start_tick: 480, duration_ticks: 240, velocity: 100, lyric: sung("star") })
        );
    }

    #[test]
    fn a_lyric_too_long_for_a_note_is_refused_in_the_cores_words() {
        let too_long = "a".repeat(32);
        let refused = edit(&format!(r#"{{"type":"setLyrics","notes":[{{"clipId":1,"noteId":2,"lyric":"{too_long}"}}]}}"#)).unwrap_err();

        assert_eq!(refused, "a lyric on one note is at most 31 bytes of text, and this is 32");
    }

    #[test]
    fn a_track_is_given_the_sound_whose_word_the_page_sends() {
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":1,"sound":"bass"}"#),
            Ok(Command::SetTrackSound {
                track: TrackId(1),
                sound: Sound::Bass,
            })
        );
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":2,"sound":"drums"}"#),
            Ok(Command::SetTrackSound {
                track: TrackId(2),
                sound: Sound::DrumKit,
            })
        );
    }

    #[test]
    fn a_track_is_given_the_plugin_the_page_picks_with_no_state_yet_or_has_its_plugin_cleared() {
        assert_eq!(
            edit(r#"{"type":"setTrackPlugin","trackId":1,"pluginId":"au:aumu:dls :appl"}"#),
            Ok(Command::SetTrackInstrument {
                track: TrackId(1),
                instrument: Some(saw_core::PluginRef { id: "au:aumu:dls :appl".to_string(), state: Vec::new() }),
            })
        );
        assert_eq!(edit(r#"{"type":"setTrackPlugin","trackId":1,"pluginId":null}"#), Ok(Command::SetTrackInstrument { track: TrackId(1), instrument: None }));
    }

    #[test]
    fn saws_reverb_picked_on_the_page_starts_at_size_50_and_mix_40() {
        assert_eq!(
            edit(r#"{"type":"addEffect","of":{"strip":"master"},"pluginId":"saw:reverb"}"#),
            Ok(Command::AddEffect { strip: saw_core::StripKey::Master, effect: saw_core::PluginRef { id: "saw:reverb".to_string(), state: vec![50, 40] } })
        );
    }

    #[test]
    fn a_track_is_given_the_effect_the_page_picks_with_no_state_yet_or_loses_the_effect_in_the_place_the_page_names() {
        assert_eq!(
            edit(r#"{"type":"addEffect","of":{"strip":"track","track":1},"pluginId":"au:aufx:lpas:appl"}"#),
            Ok(Command::AddEffect { strip: saw_core::StripKey::Track(TrackId(1)), effect: saw_core::PluginRef { id: "au:aufx:lpas:appl".to_string(), state: Vec::new() } })
        );
        assert_eq!(edit(r#"{"type":"removeEffect","of":{"strip":"track","track":1},"place":2}"#), Ok(Command::RemoveEffect { strip: saw_core::StripKey::Track(TrackId(1)), place: 2 }));
        assert_eq!(
            edit(r#"{"type":"moveEffect","of":{"strip":"track","track":1},"place":2,"onto":{"strip":"track","track":3},"toPlace":0}"#),
            Ok(Command::MoveEffect { strip: saw_core::StripKey::Track(TrackId(1)), place: 2, to_strip: saw_core::StripKey::Track(TrackId(3)), to_place: 0 })
        );
        assert_eq!(
            edit(r#"{"type":"switchEffect","of":{"strip":"track","track":1},"place":2,"on":false}"#),
            Ok(Command::SwitchEffect { strip: saw_core::StripKey::Track(TrackId(1)), place: 2, on: false })
        );
    }

    #[test]
    fn a_track_tells_the_page_its_effects_in_order() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Piano", Sound::Synth);
        let mut session = Session::new(project);
        for id in ["au:aufx:lpas:appl", "au:aufx:dely:appl"] {
            session.edit(vec![Command::AddEffect { strip: saw_core::StripKey::Track(track), effect: saw_core::PluginRef { id: id.to_string(), state: vec![1] } }]).expect("the effect is added");
        }
        let view = page_json(ProjectView::of(&session));
        let piano = view["tracks"].as_array().expect("tracks").iter().find(|t| t["id"] == track.0).expect("the piano").clone();
        assert_eq!(piano["effects"], serde_json::json!(["au:aufx:lpas:appl", "au:aufx:dely:appl"]));
    }

    #[test]
    fn the_master_tells_the_page_its_effects_in_order_and_which_are_switched_on() {
        let mut session = Session::new(Project::new(120.0, TimeSignature::new(4, 4)));
        let plugin = |id: &str| saw_core::PluginRef { id: id.to_string(), state: vec![1] };
        session
            .edit(vec![Command::AddEffect { strip: saw_core::StripKey::Master, effect: plugin("au:aufx:lpas:appl") }, Command::AddEffect { strip: saw_core::StripKey::Master, effect: plugin("au:aufx:dely:appl") }, Command::SwitchEffect { strip: saw_core::StripKey::Master, place: 1, on: false }])
            .expect("the effects are added");
        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["masterEffects"], serde_json::json!(["au:aufx:lpas:appl", "au:aufx:dely:appl"]));
        assert_eq!(view["masterEffectsOn"], serde_json::json!([true, false]));
    }

    #[test]
    fn each_strip_tells_the_page_the_slot_of_each_effect_which_stays_with_the_effect_when_one_above_it_goes_or_it_moves() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let keys = saw_core::StripKey::Track(project.add_track_playing("Keys", Sound::Synth));
        let mut session = Session::new(project);
        session.edit(vec![Command::AddBus { name: "Verb".to_string() }]).expect("the bus is added");
        let verb = saw_core::StripKey::Bus(session.project().buses()[0].id);
        let plugin = |id: &str| saw_core::PluginRef { id: id.to_string(), state: vec![1] };
        let adds = [(keys, "au:aufx:rvb:ACME"), (keys, "au:aufx:miss:ACME"), (verb, "au:aufx:dly:ACME"), (saw_core::StripKey::Master, "au:aufx:cmp:ACME"), (saw_core::StripKey::Master, "au:aufx:lim:ACME")];
        session.edit(adds.iter().map(|&(strip, id)| Command::AddEffect { strip, effect: plugin(id) }).collect()).expect("the effects are added");
        let slots = |session: &Session| {
            let view = page_json(ProjectView::of(session));
            (view["tracks"][0]["effectSlots"].clone(), view["buses"][0]["effectSlots"].clone(), view["masterEffectSlots"].clone())
        };
        let (on_keys, on_verb, on_the_master) = slots(&session);
        let slot = |on: &serde_json::Value, place: usize| on[place].as_u64().expect("a slot");

        session
            .edit(vec![
                Command::RemoveEffect { strip: keys, place: 0 },
                Command::MoveEffect { strip: keys, place: 0, to_strip: verb, to_place: 0 },
                Command::RemoveEffect { strip: saw_core::StripKey::Master, place: 0 },
            ])
            .expect("the effects are removed and moved");

        assert_eq!(slots(&session), (serde_json::json!([]), serde_json::json!([slot(&on_keys, 1), slot(&on_verb, 0)]), serde_json::json!([slot(&on_the_master, 1)])));
    }

    #[test]
    fn the_page_cannot_move_an_effect_between_the_master_and_a_track() {
        let onto_a_track = r#"{"type":"moveEffect","of":{"strip":"master"},"place":0,"onto":{"strip":"track","track":1},"toPlace":0}"#;
        let onto_the_master = r#"{"type":"moveEffect","of":{"strip":"track","track":1},"place":0,"onto":{"strip":"master"},"toPlace":0}"#;
        assert!(edit(onto_a_track).is_err());
        assert!(edit(onto_the_master).is_err());
    }

    #[test]
    fn the_master_is_given_moved_switched_or_loses_the_effect_the_page_names() {
        assert_eq!(
            edit(r#"{"type":"addEffect","of":{"strip":"master"},"pluginId":"au:aufx:lpas:appl"}"#),
            Ok(Command::AddEffect { strip: saw_core::StripKey::Master, effect: saw_core::PluginRef { id: "au:aufx:lpas:appl".to_string(), state: Vec::new() } })
        );
        assert_eq!(edit(r#"{"type":"removeEffect","of":{"strip":"master"},"place":2}"#), Ok(Command::RemoveEffect { strip: saw_core::StripKey::Master, place: 2 }));
        assert_eq!(edit(r#"{"type":"moveEffect","of":{"strip":"master"},"place":0,"onto":{"strip":"master"},"toPlace":2}"#), Ok(Command::MoveEffect { strip: saw_core::StripKey::Master, place: 0, to_strip: saw_core::StripKey::Master, to_place: 2 }));
        assert_eq!(edit(r#"{"type":"switchEffect","of":{"strip":"master"},"place":1,"on":false}"#), Ok(Command::SwitchEffect { strip: saw_core::StripKey::Master, place: 1, on: false }));
    }

    #[test]
    fn picking_a_built_in_sound_on_a_plugin_track_clears_the_plugin_in_the_same_undo_step() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track_playing("Piano", Sound::Synth);
        let mut session = Session::new(project);
        let picked = r#"[{"type":"setTrackPlugin","trackId":TRACK,"pluginId":"au:aumu:dls :appl"}]"#.replace("TRACK", &track.0.to_string());
        session.edit(commands_read(serde_json::from_str(&picked).expect("the page's words")).expect("an edit")).expect("the plugin is set");
        let cleared = r#"[{"type":"setTrackPlugin","trackId":TRACK,"pluginId":null},{"type":"setTrackSound","trackId":TRACK,"sound":"bass"}]"#.replace("TRACK", &track.0.to_string());
        session.edit(commands_read(serde_json::from_str(&cleared).expect("the page's words")).expect("an edit")).expect("the sound is set");
        let now = |session: &Session| track_of(session.project(), track).map(|t| (t.instrument.as_ref().map(|p| p.id.clone()), t.sound()));
        assert_eq!(now(&session), Some((None, Some(Sound::Bass))));

        session.undo().expect("one step back");

        assert_eq!(now(&session), Some((Some("au:aumu:dls :appl".to_string()), Some(Sound::Synth))));
    }

    #[test]
    fn a_tracks_glide_time_is_set_in_the_milliseconds_the_page_sends() {
        assert_eq!(
            edit(r#"{"type":"setGlideTime","trackId":2,"ms":120}"#),
            Ok(Command::SetGlideTime { track: TrackId(2), ms: 120 })
        );
    }

    #[test]
    fn an_edit_to_a_sound_there_is_no_word_for_is_refused_naming_the_word() {
        assert_eq!(
            edit(r#"{"type":"setTrackSound","trackId":1,"sound":"piano"}"#),
            Err("there is no sound called \"piano\"".to_string())
        );
    }

    #[test]
    fn a_key_from_the_page_is_a_root_from_0_for_c_to_11_for_b_and_a_scales_id() {
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":0,"scale":"major"}}"#),
            Ok(Command::SetKey {
                key: Some(Key::named(0, "major").unwrap()),
            })
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":11,"scale":"minor-pentatonic"}}"#),
            Ok(Command::SetKey {
                key: Some(Key::named(11, "minor-pentatonic").unwrap()),
            })
        );
    }

    #[test]
    fn an_edit_to_a_key_that_does_not_exist_is_refused_in_the_cores_words() {
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":0,"scale":"nope"}}"#),
            Err(Key::named(0, "nope").unwrap_err().to_string())
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":12,"scale":"major"}}"#),
            Err(Key::named(12, "major").unwrap_err().to_string())
        );
        assert_eq!(
            edit(r#"{"type":"setKey","key":{"root":12,"scale":"major"}}"#),
            Err("there is no note number 12: a key's root is 0 (C) to 11 (B)".to_string())
        );
    }

    #[test]
    fn a_note_reference_is_read_and_written_in_the_pages_words() {
        let read: NoteRefDto = serde_json::from_str(r#"{"clipId":7,"noteId":9}"#).unwrap();
        assert_eq!(NoteRef::from(read), note(7, 9));
        assert_eq!(serde_json::to_string(&NoteRefDto::from(note(7, 9))).unwrap(), r#"{"clipId":7,"noteId":9}"#);
    }

    fn track_setting(json: &str) -> TrackSetting {
        serde_json::from_str::<TrackSettingDto>(json).expect("the page's words for a track setting").into()
    }

    #[test]
    fn the_pages_words_for_each_track_setting_are_the_ones_read_here() {
        assert_eq!(track_setting(r#"{"type":"muted","on":true}"#), TrackSetting::Muted(true));
        assert_eq!(track_setting(r#"{"type":"soloed","on":false}"#), TrackSetting::Soloed(false));
        assert_eq!(track_setting(r#"{"type":"volume","volume":0.5}"#), TrackSetting::Volume(0.5));
        assert_eq!(track_setting(r#"{"type":"shownOnOthers","on":true}"#), TrackSetting::ShownOnOthers(true));
        assert_eq!(track_setting(r#"{"type":"showsOthers","on":false}"#), TrackSetting::ShowsOthers(false));
        assert_eq!(track_setting(r#"{"type":"folded","on":true}"#), TrackSetting::Folded(true));
    }

    #[test]
    fn turning_the_cycle_off_loads_the_engine_with_the_cycle_off() {
        let mut session = demo_session();
        assert!(ProjectView::of(&session).cycle_on);

        session.edit(vec![edit(r#"{"type":"setCycling","on":false}"#).unwrap()]).unwrap();

        let rate = 48_000;
        assert_eq!(sequence_of(&session, &AudioPool::new(rate), rate), Sequence::from_project_cycling(&session.audible(), rate, &[], Cycling::Off));
        assert!(!ProjectView::of(&session).cycle_on);
    }

    #[test]
    fn the_pages_cycle_range_with_the_cycle_off_turns_it_on_and_loads_the_engine_cycling() {
        let mut session = demo_session();
        session.edit(vec![edit(r#"{"type":"setCycling","on":false}"#).unwrap()]).unwrap();

        session.edit(vec![edit(r#"{"type":"setCycle","startTick":0,"endTick":3840}"#).unwrap()]).unwrap();

        let rate = 48_000;
        assert!(ProjectView::of(&session).cycle_on);
        assert_eq!(sequence_of(&session, &AudioPool::new(rate), rate), Sequence::from_project_cycling(&session.audible(), rate, &[], Cycling::On));
    }

    #[test]
    fn the_pages_words_for_a_project_are_the_ones_written_here() {
        let project = page_json(ProjectView::of(&demo_session()));
        assert_eq!(
            keys_of(&project),
            [
                "arrangement", "buses", "clipsShown", "countInOn", "cycleOn", "cycleRange", "doneSteps", "edition", "effectKnobs", "gridTicks", "key", "keySnap", "kindsOfChange", "lengthBars", "lengthTicks", "lens", "masterEffectSlots", "masterEffects", "masterEffectsOn", "masterVolume", "masterVolumeCurve", "metronomeOn", "notes", "othersShown", "pads", "paneWidths", "placeStresses", "proposal",
                "recordInput", "recordSnap", "redoStep", "repeats", "restVolume", "sections", "setAside", "songMapHeight", "songStresses", "soundMenus", "sounds", "stressOverrides", "syllableSplits", "tempoBpm", "ticksPerBar", "ticksPerBeat", "timeSignature", "tone", "toolbarHidden", "trackHeads", "trackId",
                "tracks", "unsaved", "wordWays",
            ]
        );
        assert_eq!(keys_of(&project["timeSignature"]), ["denominator", "numerator"]);
        assert_eq!(keys_of(&project["cycleRange"]), ["endTick", "startTick"]);
        assert_eq!(
            keys_of(&project["tracks"][0]),
            [
                "busesItMaySendTo", "clips", "colour", "effectSlots", "effects", "effectsOn", "folded", "glideMs", "id", "locked", "muted", "name", "outputBus", "pan", "panCurve", "plugin", "pluginSound", "sends", "shownOnOthers", "showsOthers",
                "soloed", "sound", "soundSettings", "volume", "volumeCurve",
            ]
        );
        assert!(project["tracks"][0]["plugin"].is_null());
        assert!(project["tracks"][0]["pluginSound"].is_null());
        assert_eq!(keys_of(&project["tracks"][0]["clips"][0]), ["audioReachTick", "crossfade", "endTick", "fades", "id", "kind", "lengthTicks", "loopEndTick", "name", "offsetTicks", "startTick", "waveform"]);
        assert_eq!(keys_of(&project["sounds"][0]), ["defaults", "highPitch", "id", "kit", "lowPitch", "name", "oneNoteAtATime"]);
        assert_eq!(keys_of(&project["pads"][0]), ["name", "pitch"]);
        assert_eq!(
            keys_of(&project["notes"][0]),
            ["clipId", "durationTicks", "lyric", "noteId", "pitch", "startTick", "trackId", "velocity"]
        );
        assert!(project["key"].is_null() && project["proposal"].is_null() && project["redoStep"].is_null());
    }

    #[test]
    fn the_page_is_sent_each_section_in_song_order_with_its_kind() {
        let mut session = demo_session();
        let bar = session.project().time_signature().ticks_per_bar();
        session.edit(vec![Command::AddSection { name: "Chorus 2".to_string(), start_tick: 4 * bar, end_tick: 8 * bar }]).unwrap();
        session.edit(vec![Command::AddSection { name: "Pre-chorus".to_string(), start_tick: 0, end_tick: 2 * bar }]).unwrap();

        let project = page_json(ProjectView::of(&session));

        let sections = project["sections"].as_array().unwrap();
        assert_eq!(keys_of(&sections[0]), ["endTick", "id", "kind", "name", "startTick"]);
        assert_eq!((sections[0]["name"].as_str(), sections[0]["kind"].as_str(), sections[0]["endTick"].as_u64()), (Some("Pre-chorus"), Some("preChorus"), Some(2 * bar)));
        assert_eq!((sections[1]["name"].as_str(), sections[1]["kind"].as_str(), sections[1]["startTick"].as_u64()), (Some("Chorus 2"), Some("chorus"), Some(4 * bar)));
    }

    #[test]
    fn the_pages_words_for_each_curve_edit_are_the_ones_read_here() {
        let curve = |of: &str, change: &str| edit(&format!(r#"{{"type":"editCurve","of":{of},"edit":{change}}}"#));
        let volume = r#"{"setting":"volume","trackId":2}"#;

        assert_eq!(
            curve(volume, r#"{"type":"add","tick":480,"value":0.5}"#),
            Ok(Command::EditCurve { of: Automated::Volume(TrackId(2)), edit: CurveEdit::Add { tick: 480, value: 0.5 } })
        );
        assert_eq!(
            curve(r#"{"setting":"pan","trackId":2}"#, r#"{"type":"move","fromTick":480,"fromWhich":"second","tick":960,"value":-40}"#),
            Ok(Command::EditCurve { of: Automated::Pan(TrackId(2)), edit: CurveEdit::Move { from_tick: 480, from_which: Which::Second, tick: 960, value: -40.0 } })
        );
        assert_eq!(
            curve(volume, r#"{"type":"moveOnto","fromTick":0,"fromWhich":"first","ontoTick":480,"ontoWhich":"second","value":0.25}"#),
            Ok(Command::EditCurve {
                of: Automated::Volume(TrackId(2)),
                edit: CurveEdit::MoveOnto { from_tick: 0, from_which: Which::First, onto_tick: 480, onto_which: Which::Second, value: 0.25 }
            })
        );
        assert_eq!(
            curve(r#"{"setting":"send","trackId":2,"busId":7}"#, r#"{"type":"add","tick":0,"value":40}"#),
            Ok(Command::EditCurve { of: Automated::Send { from: StripKey::Track(TrackId(2)), to: BusId(7) }, edit: CurveEdit::Add { tick: 0, value: 40.0 } })
        );
        assert_eq!(
            curve(volume, r#"{"type":"moveSeveral","points":[{"tick":0,"which":"first"},{"tick":480,"which":"second"}],"byTicks":-240,"byValue":0.125}"#),
            Ok(Command::EditCurve {
                of: Automated::Volume(TrackId(2)),
                edit: CurveEdit::MoveSeveral { points: vec![(0, Which::First), (480, Which::Second)], by_ticks: -240, by_value: 0.125 }
            })
        );
        assert_eq!(
            curve(volume, r#"{"type":"deleteSeveral","points":[{"tick":960,"which":"first"}]}"#),
            Ok(Command::EditCurve { of: Automated::Volume(TrackId(2)), edit: CurveEdit::DeleteSeveral { points: vec![(960, Which::First)] } })
        );
        assert_eq!(
            curve(volume, r#"{"type":"write","points":[{"tick":960,"value":0.5},{"tick":1920,"value":0.25}]}"#),
            Ok(Command::EditCurve {
                of: Automated::Volume(TrackId(2)),
                edit: CurveEdit::Write { points: vec![AutomationPoint::straight(960, 0.5), AutomationPoint::straight(1920, 0.25)] }
            })
        );
        assert_eq!(
            curve(volume, r#"{"type":"bend","tick":960,"which":"second","bend":-0.5}"#),
            Ok(Command::EditCurve { of: Automated::Volume(TrackId(2)), edit: CurveEdit::Bend { tick: 960, which: Which::Second, bend: -0.5 } })
        );
        assert_eq!(
            curve(volume, r#"{"type":"write","points":[{"tick":0,"value":0.5,"bend":0.25}]}"#),
            Ok(Command::EditCurve { of: Automated::Volume(TrackId(2)), edit: CurveEdit::Write { points: vec![AutomationPoint { bend: 0.25, ..AutomationPoint::straight(0, 0.5) }] } })
        );
        assert_eq!(
            curve(r#"{"setting":"masterVolume"}"#, r#"{"type":"clear"}"#),
            Ok(Command::EditCurve { of: Automated::MasterVolume, edit: CurveEdit::Clear })
        );
        assert_eq!(
            curve(r#"{"setting":"control","of":{"strip":"bus","bus":7},"slot":12,"control":1}"#, r#"{"type":"add","tick":0,"value":0.25}"#),
            Ok(Command::EditCurve {
                of: Automated::Control { strip: StripKey::Bus(BusId(7)), effect: saw_core::EffectSlotId(12), control: saw_core::ControlId(1) },
                edit: CurveEdit::Add { tick: 0, value: 0.25 }
            })
        );
    }

    #[test]
    fn the_page_cannot_ask_to_put_back_a_whole_curve() {
        let restore = r#"{"type":"editCurve","of":{"setting":"masterVolume"},"edit":{"type":"restore","points":[]}}"#;

        assert!(serde_json::from_str::<CommandDto>(restore).is_err());
    }

    #[test]
    fn each_curve_edit_from_the_page_is_one_undo_step() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id.0;
        let volume = format!(r#"{{"setting":"volume","trackId":{track}}}"#);
        let send = |change: &str| edit(&format!(r#"{{"type":"editCurve","of":{volume},"edit":{change}}}"#)).unwrap();

        session.edit(vec![send(r#"{"type":"add","tick":0,"value":0.25}"#)]).unwrap();
        session.edit(vec![send(r#"{"type":"move","fromTick":0,"fromWhich":"first","tick":960,"value":0.75}"#)]).unwrap();

        let view = page_json(ProjectView::of(&session));
        assert_eq!(view["tracks"][0]["volumeCurve"], serde_json::json!([{ "tick": 960, "value": 0.75 }]));
        assert_eq!(view["doneSteps"].as_array().map(Vec::len), Some(2));
        session.undo().unwrap();
        assert_eq!(page_json(ProjectView::of(&session))["tracks"][0]["volumeCurve"], serde_json::json!([{ "tick": 0, "value": 0.25 }]));
    }

    #[test]
    fn a_curve_reaches_the_page_as_its_points_in_the_settings_own_units() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id;
        let add = |of, tick, value| Command::EditCurve { of, edit: CurveEdit::Add { tick, value } };
        session
            .edit(vec![add(Automated::Pan(track), 0, -100.0), add(Automated::Pan(track), 3_840, 50.0), add(Automated::MasterVolume, 960, 20.0)])
            .expect("the points are added");

        let project = page_json(ProjectView::of(&session));

        assert_eq!(project["tracks"][0]["panCurve"], serde_json::json!([{ "tick": 0, "value": -100.0 }, { "tick": 3_840, "value": 50.0 }]));
        assert_eq!(project["masterVolumeCurve"], serde_json::json!([{ "tick": 960, "value": 20.0 }]));
        assert_eq!(project["tracks"][0]["volumeCurve"], serde_json::json!([]));
    }

    #[test]
    fn a_bent_ramp_reaches_the_page_with_its_bend_and_a_straight_one_without() {
        let mut session = demo_session();
        let of = Automated::MasterVolume;
        let add = |tick, value| Command::EditCurve { of, edit: CurveEdit::Add { tick, value } };
        session.edit(vec![add(0, 0.0), add(960, 50.0), add(1_920, 10.0)]).unwrap();
        session.edit(vec![Command::EditCurve { of, edit: CurveEdit::Bend { tick: 960, which: Which::First, bend: 0.5 } }]).unwrap();

        let project = page_json(ProjectView::of(&session));

        assert_eq!(
            project["masterVolumeCurve"],
            serde_json::json!([{ "tick": 0, "value": 0.0 }, { "tick": 960, "value": 50.0, "bend": 0.5 }, { "tick": 1_920, "value": 10.0 }])
        );
    }

    #[test]
    fn a_track_playing_a_plugin_tells_the_page_its_id() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id;
        let plugin = saw_core::PluginRef { id: "au:aumu:dls :appl".to_string(), state: vec![1] };
        session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin) }]).expect("the plugin is set");
        assert_eq!(page_json(ProjectView::of(&session))["tracks"][0]["plugin"], "au:aumu:dls :appl");
    }

    #[test]
    fn a_track_playing_a_plugin_tells_the_page_the_sound_it_is_on() {
        let mut session = demo_session();
        let track = session.project().tracks()[0].id;
        let state = b"<Preset InstrumentPath=\"Instruments/Bank/Pad/80's Sci-Fi Movie.st3i\"/>".to_vec();
        let plugin = saw_core::PluginRef { id: "au:aumu:Syn2:IKML".to_string(), state };
        session.edit(vec![Command::SetTrackInstrument { track, instrument: Some(plugin) }]).expect("the plugin is set");
        assert_eq!(page_json(ProjectView::of(&session))["tracks"][0]["pluginSound"], "80's Sci-Fi Movie");
    }

    #[test]
    fn each_track_of_the_demo_carries_its_one_clip_named_after_it_from_the_start_to_the_end() {
        let session = demo_session();
        let project = session.project();
        let view = page_json(ProjectView::of(&session));

        for (track, seen) in project.tracks().iter().zip(view["tracks"].as_array().expect("the tracks")) {
            let clip = track.placements[0].clip;
            assert_eq!(
                seen["clips"],
                serde_json::json!([{
                    "id": clip.0,
                    "name": track.name,
                    "startTick": 0,
                    "lengthTicks": project.length_ticks(),
                    "endTick": project.length_ticks(),
                    "loopEndTick": project.length_ticks(),
                    "offsetTicks": 0,
                    "kind": "midi",
                    "waveform": null,
                    "audioReachTick": null,
                    "fades": null,
                    "crossfade": null
                }]),
                "{}",
                track.name
            );
        }
        assert_eq!(view["tracks"].as_array().map(Vec::len), Some(project.tracks().len()));
    }

    #[test]
    fn an_audio_clip_reaches_the_page_as_audio_with_no_file_name() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let source = saw_core::AudioSource::new("audio/take.wav", 0, 96_000, 48_000);
        let take = project.add_clip(Clip::audio(bar, source).named("take 2"));
        project.place_clip(vocals, take, 0);

        let clips = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"].clone();

        assert_eq!(clips[0]["kind"], "audio");
        assert_eq!(clips[0]["waveform"]["fileKey"], waveforms::file_key("audio/take.wav"));
        assert!(!clips.to_string().contains("take.wav"));
    }

    #[test]
    fn an_audio_clips_fades_reach_the_page_in_frames_of_its_file_with_their_room_and_where_its_sound_stops() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(saw_core::Command::SetLength { bars: 16 }).unwrap();
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let two_and_a_half_bars = 5 * 48_000;
        let source = saw_core::AudioSource::new("audio/take.wav", 0, two_and_a_half_bars, 48_000).faded(saw_core::Fades { in_frames: 48_000, out_frames: 96_000 });
        let take = project.add_clip(Clip::audio(3 * bar, source).named("take 2"));
        project.place_clip(vocals, take, 4 * bar);

        let clip = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"][0].clone();

        assert_eq!(
            clip["fades"],
            serde_json::json!({ "inFrames": 48_000, "outFrames": 96_000, "rate": 48_000, "roomFrames": two_and_a_half_bars, "crossfadeInFrames": 0, "crossfadeOutFrames": 0, "soundEndTick": 4 * bar + 5 * bar / 2 })
        );
    }

    #[test]
    fn a_looped_audio_clips_sound_stops_where_its_last_time_through_runs_out_of_audio() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(saw_core::Command::SetLength { bars: 16 }).unwrap();
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let a_bar_and_a_half = 3 * 48_000;
        let take = project.add_clip(Clip::audio(2 * bar, saw_core::AudioSource::new("audio/take.wav", 0, a_bar_and_a_half, 48_000)).named("take 2"));
        project.place_clip(vocals, take, 0);
        project.apply(saw_core::Command::LoopClip { clip: take, end_tick: 6 * bar }).unwrap();

        let clip = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"][0].clone();

        assert_eq!(clip["fades"]["soundEndTick"], serde_json::json!(4 * bar + 3 * bar / 2));
    }

    fn two_takes_touching_at_bar_5(second_hides: u64) -> (Project, ClipId, ClipId) {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(saw_core::Command::SetLength { bars: 16 }).unwrap();
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let four_bars_and_more = 20 * 48_000;
        let first = project.add_clip(Clip::audio(4 * bar, saw_core::AudioSource::new("audio/a.wav", 0, four_bars_and_more, 48_000)).named("Take 1"));
        let second = project.add_clip(Clip::audio(4 * bar, saw_core::AudioSource::new("audio/b.wav", 0, four_bars_and_more, 48_000)).named("Take 2"));
        project.place_clip(vocals, first, 0);
        project.place_clip(vocals, second, 4 * bar - second_hides);
        project.apply(saw_core::Command::ResizeClip { clip: second, start_tick: 4 * bar, end_tick: 8 * bar - second_hides }).unwrap();
        (project, first, second)
    }

    #[test]
    fn a_crossfade_reaches_the_page_on_the_first_clip_of_a_join_as_heard_with_how_long_it_may_be() {
        let bar = TimeSignature::new(4, 4).ticks_per_bar();
        let (mut project, first, second) = two_takes_touching_at_bar_5(bar);
        project.apply(saw_core::Command::CrossfadeClips { clip: first, frames: 48_000 }).unwrap();

        let clips = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"].clone();

        assert_eq!(
            clips[0]["crossfade"],
            serde_json::json!({ "nextClipId": second.0, "joinTick": 4 * bar, "heardFrames": 48_000, "longestFrames": 4 * 48_000, "rate": 48_000, "refused": null })
        );
        assert_eq!(clips[1]["crossfade"], serde_json::Value::Null);
    }

    #[test]
    fn the_room_for_a_clips_fades_leaves_out_the_halves_of_its_crossfades() {
        let bar = TimeSignature::new(4, 4).ticks_per_bar();
        let (mut project, first, _) = two_takes_touching_at_bar_5(bar);
        project.apply(saw_core::Command::CrossfadeClips { clip: first, frames: 48_000 }).unwrap();

        let clips = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"].clone();

        let eight_seconds = 8 * 48_000;
        assert_eq!(
            [&clips[0]["fades"]["roomFrames"], &clips[0]["fades"]["crossfadeOutFrames"], &clips[1]["fades"]["roomFrames"], &clips[1]["fades"]["crossfadeInFrames"]],
            [&serde_json::json!(eight_seconds - 24_000), &serde_json::json!(24_000), &serde_json::json!(6 * 48_000 - 24_000), &serde_json::json!(24_000)]
        );
    }

    #[test]
    fn a_join_with_no_hidden_audio_on_a_side_tells_the_page_why_no_crossfade_can_be_set() {
        let (project, _, _) = two_takes_touching_at_bar_5(0);

        let clips = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"].clone();

        assert_eq!(clips[0]["crossfade"]["refused"], serde_json::json!("\"Take 2\" has no audio before its start to crossfade with"));
        assert_eq!(clips[0]["crossfade"]["longestFrames"], serde_json::json!(0));
    }

    #[test]
    fn a_clip_of_notes_has_no_fades_on_the_page() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let synth = project.add_track_playing("Synth", saw_core::Sound::Synth);
        let riff = project.add_clip(Clip::midi(960, Vec::new()).named("Riff"));
        project.place_clip(synth, riff, 0);

        let clip = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"][0].clone();

        assert_eq!(clip["fades"], serde_json::Value::Null);
    }

    #[test]
    fn an_audio_clip_whose_file_is_missing_still_tells_the_page_the_bar_its_file_ends_in() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        project.apply(saw_core::Command::SetLength { bars: 16 }).unwrap();
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let frames_a_bar_at_120_bpm = 2 * 48_000;
        let two_and_a_half_bars = 5 * frames_a_bar_at_120_bpm / 2;
        let source = saw_core::AudioSource::new("audio/take.wav", 0, two_and_a_half_bars, 48_000);
        let take = project.add_clip(Clip::audio(bar, source).named("take 2"));
        project.place_clip(vocals, take, 4 * bar);
        let session = Session::new(project).with_audio_missing(MissingAudio::of(["audio/take.wav".to_string()]));

        let clip = page_json(ProjectView::of(&session))["tracks"][0]["clips"][0].clone();

        assert_eq!((clip["kind"].clone(), clip["waveform"].clone()), (serde_json::json!("missingAudio"), serde_json::Value::Null));
        assert_eq!(clip["audioReachTick"], serde_json::json!(7 * bar));
    }

    #[test]
    fn an_audio_clip_trimmed_at_its_start_reaches_the_page_with_how_far_into_its_audio_it_starts() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let source = saw_core::AudioSource::new("audio/take.wav", 0, 4 * 96_000, 48_000);
        let take = project.add_clip(Clip::audio(4 * bar, source).named("take 2"));
        project.place_clip(vocals, take, bar);
        let mut session = Session::new(project);
        session.edit(vec![saw_core::Command::ResizeClip { clip: take, start_tick: 3 * bar, end_tick: 5 * bar }]).expect("the trim");

        let clips = page_json(ProjectView::of(&session))["tracks"][0]["clips"].clone();

        assert_eq!((clips[0]["startTick"].clone(), clips[0]["offsetTicks"].clone()), (serde_json::json!(3 * bar), serde_json::json!(2 * bar)));
    }

    #[test]
    fn an_audio_clip_trimmed_by_two_bars_at_120_bpm_tells_the_page_its_audio_starts_one_bar_before_it_at_60() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let vocals = project.add_track_of_kind("Vocals", TrackKind::Audio);
        let bar = project.time_signature().ticks_per_bar();
        let source = saw_core::AudioSource::new("audio/take.wav", 0, 4 * 96_000, 48_000);
        let take = project.add_clip(Clip::audio(4 * bar, source).named("take 2"));
        project.place_clip(vocals, take, bar);
        let mut session = Session::new(project);
        session.edit(vec![saw_core::Command::ResizeClip { clip: take, start_tick: 3 * bar, end_tick: 5 * bar }]).expect("the trim");
        session.edit(vec![saw_core::Command::SetTempo { bpm: 60.0 }]).expect("the tempo");

        let clips = page_json(ProjectView::of(&session))["tracks"][0]["clips"].clone();

        assert_eq!((clips[0]["startTick"].clone(), clips[0]["offsetTicks"].clone()), (serde_json::json!(3 * bar), serde_json::json!(bar)));
    }

    #[test]
    fn a_tracks_clips_reach_the_page_in_the_order_they_play_each_with_its_name_and_ending_by_the_projects_end() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track("Synth");
        let bar = project.time_signature().ticks_per_bar();
        let past_the_end = project.add_clip(Clip::midi(bar, Vec::new()).named("Outro"));
        let running_past_the_end = project.add_clip(Clip::midi(2 * bar, Vec::new()).named("Verse"));
        let first = project.add_clip(Clip::midi(2 * bar, Vec::new()).named("Verse"));
        project.place_clip(track, past_the_end, 5 * bar);
        project.place_clip(track, running_past_the_end, 3 * bar);
        project.place_clip(track, first, 0);

        let clips = page_json(ProjectView::of(&Session::new(project)))["tracks"][0]["clips"].clone();

        assert_eq!(
            clips,
            serde_json::json!([
                { "id": first.0, "name": "Verse", "startTick": 0, "lengthTicks": 2 * bar, "endTick": 2 * bar, "loopEndTick": 2 * bar, "offsetTicks": 0, "kind": "midi", "waveform": null, "audioReachTick": null, "fades": null, "crossfade": null },
                { "id": running_past_the_end.0, "name": "Verse", "startTick": 3 * bar, "lengthTicks": 2 * bar, "endTick": 4 * bar, "loopEndTick": 4 * bar, "offsetTicks": 0, "kind": "midi", "waveform": null, "audioReachTick": null, "fades": null, "crossfade": null },
                { "id": past_the_end.0, "name": "Outro", "startTick": 5 * bar, "lengthTicks": bar, "endTick": 5 * bar, "loopEndTick": 5 * bar, "offsetTicks": 0, "kind": "midi", "waveform": null, "audioReachTick": null, "fades": null, "crossfade": null },
            ])
        );
    }

    #[test]
    fn a_loops_repeats_reach_the_page_as_their_own_list_with_no_note_id_while_its_notes_are_played_once() {
        let mut project = Project::new(120.0, TimeSignature::new(4, 4));
        let track = project.add_track("Synth");
        let bar = project.time_signature().ticks_per_bar();
        let riff = project.add_clip(Clip::midi(bar, vec![Note::new(60, 0, bar / 4, 100)]).named("Riff"));
        project.place(track, ClipPlacement::at(riff, bar).looping_over(3 * bar));

        let view = page_json(ProjectView::of(&Session::new(project)));

        assert_eq!(view["notes"].as_array().map(Vec::len), Some(1));
        assert_eq!(view["notes"][0]["startTick"], bar);
        let source = &view["notes"][0];
        let repeat_at = |start_tick: u64| {
            serde_json::json!({
                "clipId": riff.0,
                "trackId": track.0,
                "pitch": source["pitch"],
                "startTick": start_tick,
                "durationTicks": source["durationTicks"],
                "velocity": source["velocity"],
            })
        };
        assert_eq!(view["repeats"], serde_json::json!([repeat_at(2 * bar), repeat_at(3 * bar)]));
        assert_eq!(view["tracks"][0]["clips"][0]["endTick"], bar * 2);
        assert_eq!(view["tracks"][0]["clips"][0]["loopEndTick"], bar * 4, "the loop's end, cut at the project's end");
    }

    #[test]
    fn a_project_with_no_loops_sends_the_page_no_repeats() {
        assert_eq!(page_json(ProjectView::of(&demo_session()))["repeats"], serde_json::json!([]));
    }

    #[test]
    fn the_page_is_given_each_sound_pad_and_note_with_its_own_values() {
        let mut project = page_json(ProjectView::of(&demo_session()));
        for sound in project["sounds"].as_array_mut().unwrap() {
            sound.as_object_mut().unwrap().remove("defaults");
        }
        assert_eq!(
            project["sounds"][0],
            serde_json::json!({ "id": "synth", "name": "Synth", "kit": false, "oneNoteAtATime": false, "lowPitch": 48, "highPitch": 71 })
        );
        assert_eq!(
            project["sounds"][1],
            serde_json::json!({ "id": "bass", "name": "Bass", "kit": false, "oneNoteAtATime": true, "lowPitch": 28, "highPitch": 51 })
        );
        assert_eq!(
            project["sounds"][2],
            serde_json::json!({ "id": "sub-bass", "name": "Sub bass", "kit": false, "oneNoteAtATime": true, "lowPitch": 28, "highPitch": 51 })
        );
        assert_eq!(
            project["sounds"][15],
            serde_json::json!({ "id": "drums", "name": "Drums", "kit": true, "oneNoteAtATime": false, "lowPitch": 36, "highPitch": 75 })
        );
        assert_eq!(project["sounds"].as_array().map(Vec::len), Some(SOUNDS.len()));
        assert_eq!(project["pads"][0], serde_json::json!({ "pitch": 36, "name": "kick" }));
        assert_eq!(project["pads"][1], serde_json::json!({ "pitch": 37, "name": "rim" }));
        assert_eq!(project["pads"][12], serde_json::json!({ "pitch": 55, "name": "splash" }));
        assert_eq!(project["pads"][13], serde_json::json!({ "pitch": 54, "name": "tambourine" }));
        assert_eq!(project["pads"][22], serde_json::json!({ "pitch": 75, "name": "clave" }));
        assert_eq!(project["pads"].as_array().map(Vec::len), Some(PADS.len()));
        let kinds: Vec<serde_json::Value> = KINDS_OF_CHANGE.iter().map(|kind| serde_json::json!({ "kind": kind.name, "wording": kind.wording })).collect();
        assert_eq!(project["kindsOfChange"], serde_json::Value::from(kinds));
        assert_eq!(
            project["notes"][0],
            serde_json::json!({ "clipId": 1, "noteId": 1, "trackId": 2, "pitch": 45, "startTick": 0, "durationTicks": 3600, "velocity": 90, "lyric": "" })
        );
        assert_eq!(project["timeSignature"], serde_json::json!({ "numerator": 4, "denominator": 4 }));
        assert_eq!(project["cycleRange"], serde_json::json!({ "startTick": 0, "endTick": 7680 }));
    }

    #[test]
    fn the_page_is_given_a_proposals_variations_parts_and_added_notes_with_their_own_values() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let proposal = page_json(ProjectView::of(&session))["proposal"].clone();
        assert_eq!((proposal["id"].clone(), proposal["pickedForAll"].clone()), (serde_json::json!(1), serde_json::json!(0)));
        assert_eq!(proposal["variations"], serde_json::json!([{ "label": "" }]));
        assert_eq!(
            proposal["tracks"],
            serde_json::json!([
                { "trackId": 2, "picked": 0, "leftOut": false, "name": "Synth", "notes": 11, "kinds": [{ "kind": "new", "notes": 2 }, { "kind": "removed", "notes": 9 }], "summary": "" },
            ])
        );
        let part = &proposal["parts"][0];
        assert_eq!(part["trackId"], 2);
        assert_eq!(part["range"], serde_json::json!({ "startTick": 0, "endTick": 3840 }));
        assert_eq!(part["removed"][0], serde_json::json!({ "clipId": 1, "noteId": 1 }));
        assert_eq!(part["removed"].as_array().map(Vec::len), Some(9));
        assert_eq!(
            part["added"],
            serde_json::json!([
                { "pitch": 60, "startTick": 0, "durationTicks": 960, "velocity": 100, "lyric": "" },
                { "pitch": 64, "startTick": 960, "durationTicks": 960, "velocity": 90, "lyric": "" },
            ])
        );
    }

    #[test]
    fn the_page_is_given_the_clips_accept_would_make_for_each_part() {
        let mut session = demo_session();
        let synth_clips: Vec<Command> = session.project().tracks().iter().filter(|track| track.name == "Synth").flat_map(|track| &track.placements).map(|placed| Command::DeleteClip { clip: placed.clip }).collect();
        session.edit(synth_clips).unwrap();
        session.write_notes(NotesWrite::new("Synth", 2, 2, "2.1.000 C4 1/4 v100")).unwrap();

        let part = page_json(ProjectView::of(&session))["proposal"]["parts"][0].clone();

        assert_eq!(part["clips"], serde_json::json!([{ "startTick": 3840, "endTick": 7680 }]));
    }

    #[test]
    fn a_proposed_note_carries_the_lyric_claude_would_set_on_it() {
        let mut session = demo_session();
        session.write_notes(NotesWrite::new("Synth", 1, 1, "1.1.000 C4 1/4 v100 \"star\"\n1.2.000 E4 1/4 v90")).unwrap();

        let added = page_json(ProjectView::of(&session))["proposal"]["parts"][0]["added"].clone();

        assert_eq!((added[0]["lyric"].clone(), added[1]["lyric"].clone()), (serde_json::json!("star"), serde_json::json!("")));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn the_page_is_told_why_the_open_proposal_could_not_be_applied() {
        let mut session = demo_session();
        let id = rewrite_bar_1(&mut session);
        let not_applied = |session: &Session| page_json(ProjectView::of(session))["proposal"]["notApplied"].clone();
        assert!(not_applied(&session).is_null());

        session.refuse_accept(id, "a hand check");

        assert_eq!(not_applied(&session), "a hand check");
    }

    #[test]
    fn the_pages_words_for_a_key_carry_its_notes_so_the_page_needs_no_table_of_scales() {
        let key = page_json(KeyView::from(Key::named(9, "minor").unwrap()));
        assert_eq!(key, serde_json::json!({ "root": 9, "scale": "minor", "pitchClasses": [0, 2, 4, 5, 7, 9, 11] }));
        assert_eq!(page_json(scales())[0], serde_json::json!({ "id": SCALES[0].id, "name": SCALES[0].name }));
    }

    #[test]
    fn the_pages_words_for_a_proposal_are_the_ones_written_here() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let project = page_json(ProjectView::of(&session));
        let proposal = &project["proposal"];
        assert_eq!(keys_of(proposal), ["barsAccepted", "hearing", "id", "notApplied", "onlyBars", "parts", "pickedForAll", "tracks", "variations"]);
        assert_eq!(proposal["hearing"], "proposal");
        assert_eq!(keys_of(&proposal["variations"][0]), ["label"]);
        assert_eq!(keys_of(&proposal["tracks"][0]), ["kinds", "leftOut", "name", "notes", "picked", "summary", "trackId"]);
        assert_eq!(keys_of(&proposal["tracks"][0]["kinds"][0]), ["kind", "notes"]);
        assert_eq!(keys_of(&proposal["parts"][0]), ["added", "clips", "range", "removed", "trackId"]);
        assert_eq!(keys_of(&proposal["parts"][0]["added"][0]), ["durationTicks", "lyric", "pitch", "startTick", "velocity"]);
        assert_eq!(keys_of(&proposal["parts"][0]["removed"][0]), ["clipId", "noteId"]);
        assert_eq!(serde_json::from_str::<HearingDto>(r#""original""#).map(Hearing::from).ok(), Some(Hearing::Original));
    }

    #[test]
    fn bars_marked_show_the_page_only_their_part() {
        let mut session = demo_session();
        let id = rewrite_bar_1(&mut session);
        let ticks_per_bar = session.project().time_signature().ticks_per_bar();
        let proposal = |session: &Session| page_json(ProjectView::of(session))["proposal"].clone();
        assert!(proposal(&session)["onlyBars"].is_null());

        assert!(session.take_only_bars(id, Some((2, 2))));

        assert_eq!(proposal(&session)["onlyBars"], serde_json::json!({ "startTick": ticks_per_bar, "endTick": 2 * ticks_per_bar }));
        assert_eq!(proposal(&session)["parts"], serde_json::json!([]), "the proposal changes nothing in bar 2");
        assert!(session.take_only_bars(id, None));
        let whole = proposal(&session)["parts"].clone();
        assert_eq!(whole.as_array().map(Vec::len), Some(1));
        assert!(session.take_only_bars(id, Some((1, 1))));
        assert_eq!(proposal(&session)["parts"], whole, "bar 1 is all it changes");
    }

    #[test]
    fn a_track_row_is_written_for_the_page_with_its_keys_in_this_order() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let rows = rows_of(session.proposal().unwrap(), &session.project().locks());
        assert_eq!(
            serde_json::to_string(&rows).unwrap(),
            r#"[{"trackId":2,"picked":0,"leftOut":false,"name":"Synth","notes":11,"kinds":[{"kind":"new","notes":2},{"kind":"removed","notes":9}],"summary":""}]"#
        );
    }

    #[test]
    fn each_track_row_gives_the_page_the_summary_its_write_gave() {
        let mut session = demo_session();
        let said = "A busier line that climbs to the top of bar 1.";
        session.write_notes(NotesWrite { summary: said, ..NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE) }).unwrap();

        let proposal = page_json(ProjectView::of(&session))["proposal"].clone();

        assert_eq!(proposal["tracks"][0]["summary"], said);
    }

    #[test]
    fn a_set_aside_proposal_is_shown_with_why_and_a_row_per_track_by_its_name_when_proposed() {
        let mut session = demo_session();
        let first_track = session.project().tracks()[0].name.clone();
        session.write_notes(NotesWrite::new(&first_track, 1, 1, DEMO_BAR_1_REWRITE)).unwrap();
        session.reject();

        let view = page_json(ProjectView::of(&session));

        let kept = &view["setAside"][0];
        assert_eq!(kept["why"], "rejected");
        assert_eq!(kept["pickedForAll"], 0);
        assert_eq!(kept["tracks"][0]["name"], first_track.as_str());
        assert_eq!(kept["tracks"][0]["notes"], 11);
        assert_eq!(kept["tracks"][0]["kinds"][0], serde_json::json!({ "kind": "new", "notes": 2 }));
        assert_eq!(kept["cantBringBack"], serde_json::Value::Null);
    }

    #[test]
    fn each_track_row_shows_the_variation_picked_for_it_and_that_variation_s_part() {
        let mut session = demo_session();
        session.edit(vec![Command::AddTrack { name: "Bass".to_string(), kind: TrackKind::Instrument(Sound::Bass) }]).unwrap();
        let bass = session.project().tracks()[1].id;
        let busy = NotesWrite { variation: Some("Busy"), ..NotesWrite::new("Synth", 1, 1, DEMO_BAR_1_REWRITE) };
        let id = session.write_notes(busy).unwrap().id;
        let busy_bass = NotesWrite { variation: Some("Busy"), into: Some(id), ..NotesWrite::new("Bass", 1, 1, "1.1.000 C2 1/4 v100") };
        session.write_notes(busy_bass).unwrap();
        let sparse = NotesWrite { variation: Some("Sparse"), into: Some(id), ..NotesWrite::new("Synth", 1, 1, "") };
        session.write_notes(sparse).unwrap();

        session.pick_variation(id, Some(bass), 1);
        let proposal = page_json(ProjectView::of(&session))["proposal"].clone();

        assert_eq!(proposal["pickedForAll"], serde_json::Value::Null);
        assert_eq!(
            proposal["tracks"],
            serde_json::json!([
                { "trackId": 2, "picked": 0, "leftOut": false, "name": "Synth", "notes": 11, "kinds": [{ "kind": "new", "notes": 2 }, { "kind": "removed", "notes": 9 }], "summary": "" },
                { "trackId": bass.0, "picked": 1, "leftOut": false, "name": "Bass", "notes": 0, "kinds": [], "summary": "" },
            ])
        );
        assert_eq!(proposal["parts"].as_array().map(Vec::len), Some(1), "Sparse leaves the bass as it is");
        session.reject();
        let kept = page_json(ProjectView::of(&session))["setAside"][0].clone();
        assert_eq!((kept["pickedForAll"].clone(), kept["tracks"][1]["picked"].clone()), (serde_json::Value::Null, serde_json::json!(1)));
    }

    #[test]
    fn a_set_aside_proposal_that_cannot_come_back_is_shown_with_the_cards_words_for_why() {
        let mut session = demo_session();
        let first_track = session.project().tracks()[0].name.clone();
        session.write_notes(NotesWrite::new(&first_track, 2, 2, "2.1.000 C4 1/4 v100")).unwrap();
        session.reject();
        session.edit(vec![Command::SetLength { bars: 1 }]).unwrap();

        let view = page_json(ProjectView::of(&session));

        assert_eq!(view["setAside"][0]["cantBringBack"], "Can't bring back: bar 2 is past the end of the project (1 bar)");
    }

    #[test]
    fn a_set_aside_proposals_rows_count_a_note_added_by_hand_since_as_the_card_brought_back_does() {
        let mut session = demo_session();
        let first_track = session.project().tracks()[0].clone();
        let id = session.write_notes(NotesWrite::new(&first_track.name, 2, 2, "2.1.000 C4 1/4 v100")).unwrap().id;
        session.reject();
        let bar_2 = session.project().time_signature().ticks_per_bar();
        let added = Command::AddNote { track: first_track.id, pitch: 90, start_tick: bar_2 + 7, duration_ticks: 30, velocity: 100, lyric: Lyric::NONE };
        let before_the_edit = page_json(ProjectView::of(&session))["setAside"][0]["tracks"].clone();
        session.edit(vec![added]).unwrap();

        let rows = page_json(ProjectView::of(&session))["setAside"][0]["tracks"].clone();
        session.bring_back(id).unwrap();
        let opened = page_json(ProjectView::of(&session))["proposal"]["tracks"].clone();

        assert_ne!(rows, before_the_edit);
        assert_eq!(rows, opened);
    }

    #[test]
    fn a_set_aside_transform_whose_notes_were_all_deleted_is_shown_as_able_to_come_back() {
        let mut session = demo_session();
        let first_track = session.project().tracks()[0].clone();
        let bar_1 = TransformTarget::Bars { track: &first_track.name, start_bar: 1, end_bar: 1, pitches: "" };
        session.transform_notes(bar_1, Transform::Transpose { semitones: 2 }).unwrap();
        session.reject();
        let bar_length = session.project().time_signature().ticks_per_bar();
        let notes: Vec<NoteRef> = session.project().timeline_notes().into_iter().filter(|n| n.track == first_track.id && n.start_tick < bar_length).map(|n| n.id).collect();
        assert!(!notes.is_empty(), "the transform changed notes in bar 1");
        session.edit(vec![Command::DeleteNotes { notes }]).unwrap();

        let view = page_json(ProjectView::of(&session));

        assert_eq!(view["setAside"][0]["cantBringBack"], serde_json::Value::Null);
    }

    #[test]
    fn every_why_is_named_for_the_page() {
        let named = [
            (WhySetAside::Rejected, "rejected"),
            (WhySetAside::HandEdit, "handEdit"),
            (WhySetAside::Undo, "undo"),
            (WhySetAside::Redo, "redo"),
            (WhySetAside::Replaced, "replaced"),
            (WhySetAside::TrackChange, "trackChange"),
            (WhySetAside::ClipChange, "clipChange"),
            (WhySetAside::CutOff, "cutOff"),
            (WhySetAside::Saved, "saved"),
        ];
        for (why, word) in named {
            assert_eq!(page_json(WhySetAsideDto::from(why)), word);
        }
    }

    #[test]
    fn the_pages_words_for_each_answer_are_the_ones_written_here() {
        assert_eq!(keys_of(&page_json(edit_result())), ["notes", "project"]);
        assert_eq!(
            keys_of(&page_json(StepUndoResult {
                edit: edit_result(),
                undone: true,
            })),
            ["notes", "project", "undone"]
        );
    }

    #[test]
    fn a_new_project_is_in_the_meter_the_page_asks_for() {
        let seven_eight: TimeSignatureDto = serde_json::from_str(r#"{"numerator":7,"denominator":8}"#).unwrap();
        assert_eq!(seven_eight.asked(), Ok(TimeSignature::new(7, 8)));
        let bad = TimeSignatureDto { numerator: 4, denominator: 3 };
        assert_eq!(bad.asked(), Err(TimeSignature::try_new(4, 3).unwrap_err().to_string()));
    }

    #[test]
    fn each_menu_id_is_a_file_item_a_switch_or_not_ours() {
        assert_eq!(menu_choice("quit"), MenuChoice::NotOurs);
        for id in file_menu::file_item_ids() {
            assert_eq!(menu_choice(id), MenuChoice::FileItem(id));
        }
        assert_eq!(menu_choice("revertTo:2026-12-17 14.03.22"), MenuChoice::RevertTo("2026-12-17 14.03.22"));
        assert_eq!(menu_choice("revertTo"), MenuChoice::NotOurs, "the submenu itself");
        assert_eq!(menu_choice("aboutSaw"), MenuChoice::About);
        assert_eq!(menu_choice("settings"), MenuChoice::Settings);
        assert_eq!(menu_choice("customizeToolbar"), MenuChoice::CustomizeToolbar);
        assert_eq!(menu_choice("customizeStrip"), MenuChoice::CustomizeStrip);
        assert_eq!(menu_choice("teachSounds"), MenuChoice::TeachSounds);
        assert_eq!(menu_choice("trackHeadPan"), MenuChoice::TrackHead(track_heads::Part::Pan));
        assert_eq!(menu_choice("layoutApply:Mix"), MenuChoice::Layout(layouts::LayoutChoice::Apply("Mix")));
        assert_eq!(menu_choice("layoutSaveAs"), MenuChoice::Layout(layouts::LayoutChoice::SaveAs));
        assert_eq!(menu_choice("trackDuplicate"), MenuChoice::Track(track_menu::TrackChoice::Duplicate));
        assert_eq!(menu_choice("trackNew:audio"), MenuChoice::Track(track_menu::TrackChoice::NewTrack { sound: "audio" }));
        assert_eq!(menu_choice("askBeforeDiscardingAProposal"), MenuChoice::NotOurs, "left the Edit menu for Settings");
        assert_eq!(menu_choice("undoClaudesMixChanges"), MenuChoice::NotOurs, "left the Edit menu for Settings");
        assert_eq!(menu_choice("connectAnAiApp"), MenuChoice::NotOurs, "left the Edit menu for Settings");
        assert_eq!(menu_choice("letAiAppsConnect"), MenuChoice::NotOurs);
        assert_eq!(menu_choice("about"), MenuChoice::NotOurs);
        assert_eq!(menu_choice(""), MenuChoice::NotOurs);
    }

    #[test]
    fn a_new_or_opened_project_keeps_the_switch_for_claudes_mix_changes() {
        let mut old = demo_session();
        old.set_mix_changes_undoable(true);

        assert!(with_the_switch_of(&old, demo_session()).mix_changes_are_undo_steps());
        assert!(!with_the_switch_of(&demo_session(), demo_session()).mix_changes_are_undo_steps());
    }

    #[test]
    fn an_edit_answers_with_the_project_and_the_notes_it_touched() {
        let session = demo_session();
        let answer = EditResult::answered(Ok(vec![note(1, 2), note(1, 3)]), Ok(ProjectView::of(&session))).unwrap();
        assert_eq!(page_json(answer.notes), serde_json::json!([{ "clipId": 1, "noteId": 2 }, { "clipId": 1, "noteId": 3 }]));
    }

    #[test]
    fn a_refused_edit_answers_with_the_cores_refusal() {
        let mut session = demo_session();
        let refusal = session.edit(vec![Command::RemoveTrack { track: TrackId(99) }]).unwrap_err();
        assert_eq!(EditResult::answered(Err(refusal.clone()), Ok(ProjectView::of(&session))).map(|_| ()), Err(refusal.to_string()));
    }

    #[test]
    fn a_refused_edit_answers_with_its_refusal_even_when_the_project_cannot_be_read_back() {
        let mut session = demo_session();
        let refusal = session.edit(vec![Command::RemoveTrack { track: TrackId(99) }]).unwrap_err();
        assert_eq!(EditResult::answered(Err(refusal.clone()), Err("session lock poisoned".to_string())).map(|_| ()), Err(refusal.to_string()));
    }

    #[test]
    fn an_applied_edit_answers_with_the_read_back_error_when_the_project_cannot_be_read_back() {
        assert_eq!(EditResult::answered(Ok(vec![]), Err("session lock poisoned".to_string())).map(|_| ()), Err("session lock poisoned".to_string()));
    }

    fn audio_lock_poisoned(state: &AppState) {
        let audio = std::sync::Arc::clone(&state.audio);
        let _ = std::thread::spawn(move || {
            let _held = audio.lock().unwrap();
            panic!("poisoning the audio lock");
        })
        .join();
    }

    #[test]
    fn an_edit_that_cannot_be_got_ready_to_play_still_answers_with_the_changed_project() {
        let (state, _processor) = crate::testing::app_state_on_an_engine(demo_session(), 44_100);
        audio_lock_poisoned(&state);

        let answer = change(&state, |session| session.edit(vec![Command::SetTempo { bpm: 90.0 }])).expect("the edit was made");

        assert_eq!(answer.project.tempo_bpm, 90.0);
        assert_eq!(state.session.lock().unwrap().project().tempo_bpm(), 90.0);
    }

    #[test]
    fn a_refused_edit_that_cannot_be_got_ready_to_play_answers_with_its_refusal() {
        let (state, _processor) = crate::testing::app_state_on_an_engine(demo_session(), 44_100);
        audio_lock_poisoned(&state);

        let refused = || vec![Command::RemoveTrack { track: TrackId(99) }];
        let refusal = demo_session().edit(refused()).unwrap_err();

        let answer = change(&state, |session| session.edit(refused()));

        assert_eq!(answer.map(|_| ()), Err(refusal.to_string()));
    }

    fn hand_step_read(project: &Project, json: &str) -> Result<HandStep, String> {
        hand_step(project, &importing::AudioPicks::default(), serde_json::from_str::<HandStepDto>(json).expect("the page's words for a hand step"))
    }

    #[test]
    fn the_pages_words_for_each_hand_step_are_the_ones_read_here() {
        let session = demo_session();
        let project = session.project();
        let synth = project.tracks()[0].id;
        let tempo = Command::SetTempo { bpm: 96.0 };
        let tempo_json = r#"{"type":"setTempo","bpm":96}"#;

        assert_eq!(hand_step_read(project, &format!(r#"{{"type":"command","command":{tempo_json}}}"#)), Ok(HandStep::Edit(vec![tempo.clone()])));
        assert_eq!(
            hand_step_read(project, &format!(r#"{{"type":"commands","commands":[{tempo_json},{tempo_json}]}}"#)),
            Ok(HandStep::Edit(vec![tempo.clone(), tempo]))
        );
        assert_eq!(hand_step_read(project, r#"{"type":"undo"}"#), Ok(HandStep::Undo));
        assert_eq!(hand_step_read(project, r#"{"type":"redo"}"#), Ok(HandStep::Redo));
        assert_eq!(hand_step_read(project, r#"{"type":"undoStep","step":7}"#), Ok(HandStep::UndoStep(7)));
        assert_eq!(
            hand_step_read(project, r#"{"type":"addTrack","sound":"bass"}"#),
            Ok(HandStep::Edit(vec![track_added(project, TrackKind::Instrument(Sound::Bass))]))
        );
        assert_eq!(
            hand_step_read(project, &format!(r#"{{"type":"duplicateTrack","trackId":{}}}"#, synth.0)),
            Ok(HandStep::Edit(vec![track_duplicated(project, synth)]))
        );
    }

    #[test]
    fn an_import_step_for_a_pick_not_waiting_is_refused_with_the_importers_words() {
        let session = demo_session();

        assert_eq!(
            hand_step_read(session.project(), r#"{"type":"importAudio","pick":3,"trackId":null,"bar":1}"#),
            Err("No audio file is waiting to be imported: choose File > Import Audio… again.".to_string())
        );
    }

    #[test]
    fn an_audio_track_added_by_hand_is_numbered_by_its_place_and_the_page_is_told_its_sound_is_audio() {
        let mut session = demo_session();

        let step = hand_step_read(session.project(), r#"{"type":"addTrack","sound":"audio"}"#);
        assert_eq!(step, Ok(HandStep::Edit(vec![Command::AddTrack { name: "Track 2".to_string(), kind: TrackKind::Audio }])));
        session.edit(vec![track_added(session.project(), TrackKind::Audio)]).unwrap();

        let project = page_json(ProjectView::of(&session));
        let audio = &project["tracks"][1];
        assert_eq!((&audio["name"], &audio["sound"]), (&serde_json::json!("Track 2"), &serde_json::json!("audio")));
        assert_eq!(audio["clips"], serde_json::json!([]));
    }

    #[test]
    fn a_track_added_by_hand_is_numbered_by_its_place_and_not_named_after_its_sound() {
        let mut session = Session::new(launch_project());

        session.edit(vec![track_added(session.project(), TrackKind::Instrument(Sound::DrumKit))]).unwrap();

        let names: Vec<&str> = session.project().tracks().iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Track 1", "Track 2"]);
    }

    #[test]
    fn a_hand_step_to_a_sound_there_is_no_word_for_is_refused_naming_the_word() {
        let session = demo_session();

        assert_eq!(
            hand_step_read(session.project(), r#"{"type":"addTrack","sound":"kazoo"}"#),
            Err("there is no sound called \"kazoo\"".to_string())
        );
    }

    #[test]
    fn a_hand_step_is_asked_about_as_the_step_the_edit_would_take() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let synth = session.project().tracks()[0].id;
        let asked = |session: &Session, json: &str| session.would_set_aside(&hand_step_read(session.project(), json).unwrap());

        assert!(asked(&session, r#"{"type":"addTrack","sound":"bass"}"#));
        assert!(!asked(&session, &format!(r#"{{"type":"duplicateTrack","trackId":{}}}"#, synth.0)));
        assert!(!asked(&session, r#"{"type":"command","command":{"type":"setTempo","bpm":96}}"#));
    }

    #[test]
    fn a_copy_of_a_track_is_named_after_the_original() {
        let session = demo_session();
        let synth = session.project().tracks()[0].id;
        assert_eq!(copy_name(session.project(), synth), session.project().next_copy_name("Synth"));
        assert_eq!(copy_name(session.project(), synth), "Synth copy");
    }

    #[test]
    fn a_track_that_is_not_there_is_copied_with_no_name_so_the_core_says_it_is_not_there() {
        let mut session = demo_session();
        let name = copy_name(session.project(), TrackId(99));
        assert_eq!(name, "");
        assert!(session.edit(vec![Command::DuplicateTrack { track: TrackId(99), name }]).is_err());
    }

    #[test]
    fn a_pad_is_played_by_the_pitch_its_hits_are_written_as() {
        let pad = PADS[0];
        assert_eq!(pad_written_as(pad.pitch()).map(|p| p.pitch()), Ok(pad.pitch()));
        let no_pad = (0..=127).find(|pitch| PADS.iter().all(|pad| pad.pitch() != *pitch)).unwrap();
        assert_eq!(
            pad_written_as(no_pad).map(|p| p.pitch()),
            Err(format!("no pad of the drum kit is written as pitch {no_pad}"))
        );
    }

    #[test]
    fn the_output_device_is_named_in_the_log_with_what_it_gave() {
        let info = OutputInfo {
            device_name: "MacBook Pro Speakers".to_string(),
            sample_rate: 48_000,
            channels: 2,
            buffer_size: "512".to_string(),
        };
        assert_eq!(output_words(&info), "audio output: MacBook Pro Speakers @ 48000 Hz, 2 ch, buffer 512");
    }

    #[test]
    fn a_press_of_play_the_stalled_audio_thread_may_never_hear_is_answered_with_why() {
        assert_eq!(what_the_toggle_answers(Sent::Queued), Ok(()));
        assert_eq!(
            what_the_toggle_answers(Sent::Stalled),
            Err("the audio thread has not run for a second or more, so the sound output may have stopped".to_string())
        );
    }

    #[test]
    fn the_app_starts_on_an_empty_project_in_common_time_until_the_last_is_reopened() {
        assert_eq!(launch_project(), Project::empty(TimeSignature::new(4, 4)));
    }

    #[test]
    fn a_refused_edit_still_closes_the_open_proposal_so_what_sounds_can_change() {
        let mut session = demo_session();
        rewrite_bar_1(&mut session);
        let refused = session.edit(vec![Command::RemoveTrack { track: TrackId(99) }]);
        assert!(refused.is_err());
        assert!(session.proposal().is_none());
    }

    #[test]
    fn a_poisoned_lock_is_an_error_for_the_page_naming_the_lock() {
        let folder = Arc::new(Mutex::new(None::<PathBuf>));
        let poisoner = Arc::clone(&folder);
        let _ = std::thread::spawn(move || {
            let _held = poisoner.lock().unwrap();
            panic!("poison the folder's lock");
        })
        .join();
        assert_eq!(lock(&folder, "folder").map(|_| ()), Err("folder lock poisoned".to_string()));
        assert!(lock(&Mutex::new(1), "engine").is_ok());
    }

    #[test]
    fn what_is_set_aside_once_the_session_is_taken_is_kept_at_the_time_it_was_taken() {
        let session = Mutex::new(demo_session());
        rewrite_bar_1(&mut session.lock().unwrap());

        let before = std::time::SystemTime::now();
        let rejected = session_taken_now(&session).unwrap().reject();
        let after = std::time::SystemTime::now();

        assert!(rejected);
        let at = session.lock().unwrap().set_aside()[0].set_aside_at;
        assert!(before <= at && at <= after, "it was kept at the time the session was taken");
    }

    #[test]
    fn the_track_the_app_shows_until_another_is_chosen_is_the_first() {
        let mut session = demo_session();
        session.change_track(TrackChange::Add { name: None, sound: "bass" }).unwrap();
        let project = page_json(ProjectView::of(&session));
        assert_eq!(project["trackId"], project["tracks"][0]["id"]);
        assert_eq!(project["tracks"][1]["name"], "Track 2");
    }
}
