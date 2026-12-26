use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use saw_disk as disk;
use saw_core::storage::{self, ChatEntry, ChatSummary, LyricsCard, OpenedFile, SafetyCopy, SavedChat, StorageError, UNTITLED};
use saw_core::{Project, SavePoint, Session, SetAside, missing_audio_notice};
use saw_engine::{AudioPool, audio_files, audio_missing, grouped_by_file};
use serde::Serialize;
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::backups::{self, RevertAsked};
use crate::helper_starts::PluginsStarted;
use crate::let_go::{AskedInItsOwnAlert, LetGo, NotLeft, OrAskFirst, Standing, left_or_asking_first, whatever_stands};
use crate::menus;
use crate::safety_copy::{self, KeptFor, Opening};
use crate::summaries_made;
use crate::where_saved::{ChatHolds, ConversationWaits, Music, WhereSaved};
use crate::{AppState, ProjectView, layouts, lock, replace_session_telling, session_taken_now};

#[cfg(test)]
mod audio_on_open;
#[cfg(test)]
mod backups_kept;
#[cfg(test)]
mod import_audio;
#[cfg(test)]
mod leaving_asks_first;
#[cfg(test)]
mod leaving_never_drops_a_change;
#[cfg(test)]
mod quit_while_a_project_opens;
#[cfg(test)]
mod reverb_left_behind_on_open;
#[cfg(test)]
mod safety_copies;
#[cfg(test)]
mod save_carries_audio;
#[cfg(test)]
mod summaries_given_back;

#[cfg(any(test, not(feature = "check-copy")))]
const PROJECTS_FOLDER_IN_MUSIC: &str = "SAW";

const LAST_PROJECT_MARKER: &str = "last-project.txt";

#[cfg(any(test, not(feature = "check-copy")))]
fn projects_folder_in(music: &Path) -> PathBuf {
    music.join(PROJECTS_FOLDER_IN_MUSIC)
}

fn last_project_marker_in(config: &Path) -> PathBuf {
    config.join(LAST_PROJECT_MARKER)
}

#[cfg(not(feature = "check-copy"))]
pub(crate) fn projects_folder(app: &AppHandle) -> Option<PathBuf> {
    app.path().audio_dir().ok().map(|music| projects_folder_in(&music))
}

#[cfg(feature = "check-copy")]
pub(crate) use crate::check_copy::songs_folder as projects_folder;

pub(crate) fn config_folder(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok()
}

fn last_project_marker(app: &AppHandle) -> Option<PathBuf> {
    config_folder(app).map(|config| last_project_marker_in(&config))
}

fn remember_as_last(app: &AppHandle, folder: &Path) {
    if let Some(marker) = last_project_marker(app) {
        disk::remember_last(&marker, folder);
    }
}

#[tauri::command]
pub(crate) fn project_name(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(lock(&state.where_saved, "where saved")?.folder().map(storage::project_name))
}

fn ask_where_to_save(app: &AppHandle, window: &tauri::WebviewWindow, name: &str) -> Result<Option<PathBuf>, String> {
    let mut panel = app
        .dialog()
        .file()
        .set_parent(window)
        .set_title("Save project")
        .add_filter("SAW project", &[storage::FOLDER_EXTENSION])
        .set_file_name(with_project_ending(name));
    if let Some(folder) = projects_folder(app).filter(|folder| made_if_missing(folder)) {
        panel = panel.set_directory(folder);
    }
    let Some(chosen) = panel.blocking_save_file().and_then(|chosen| chosen.into_path().ok()) else {
        return Ok(None);
    };
    folder_to_save_as_chosen(ending_given(chosen), Path::exists).map(Some)
}

fn made_if_missing(folder: &Path) -> bool {
    std::fs::create_dir_all(folder).is_ok()
}

fn with_project_ending(name: &str) -> String {
    format!("{name}.{}", storage::FOLDER_EXTENSION)
}

#[derive(Debug, PartialEq)]
enum ChosenFolder {
    AsTyped(PathBuf),
    EndingAdded(PathBuf),
}

fn ending_given(mut folder: PathBuf) -> ChosenFolder {
    if folder.extension().is_none_or(|e| e != storage::FOLDER_EXTENSION) {
        let mut name = folder.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}", storage::FOLDER_EXTENSION));
        folder.set_file_name(name);
        ChosenFolder::EndingAdded(folder)
    } else {
        ChosenFolder::AsTyped(folder)
    }
}

fn folder_to_save_as_chosen(chosen: ChosenFolder, is_there: impl Fn(&Path) -> bool) -> Result<PathBuf, String> {
    match chosen {
        ChosenFolder::AsTyped(folder) => Ok(folder),
        ChosenFolder::EndingAdded(folder) if is_there(&folder) => Err(already_there_words(&folder)),
        ChosenFolder::EndingAdded(folder) => Ok(folder),
    }
}

fn already_there_words(folder: &Path) -> String {
    format!(
        "Could not save: “{}” is already there. Save again and choose it by its full name, or another name.",
        folder.file_name().unwrap_or_default().to_string_lossy()
    )
}

enum SaveTo {
    Known(PathBuf),
    Ask { name: String },
}

fn where_to_save(known: Option<PathBuf>, save_as: bool) -> SaveTo {
    match known {
        Some(folder) if !save_as => SaveTo::Known(folder),
        known => SaveTo::Ask {
            name: known.as_deref().map(storage::project_name).unwrap_or_else(|| UNTITLED.to_string()),
        },
    }
}

fn end_drag_and_copy_to_save(session: &mut Session) -> (Project, SavePoint) {
    let point = session.save_point();
    (session.project().clone(), point)
}

fn could_not_save_words(name: &str, error: &StorageError) -> String {
    format!("Could not save “{name}”: {error}")
}

#[tauri::command(async)]
pub(crate) fn save_project(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
    save_as: bool,
) -> Result<Option<NamedProject>, String> {
    let Some(folder) = folder_to_save_in(&app, &window, &state, save_as)? else {
        return Ok(None);
    };
    let saved = save_in(&state, folder.clone())?;
    remember_as_last(&app, &folder);
    backups::show_in_the_menu(&app);
    Ok(Some(saved))
}

pub(crate) fn save_in(state: &AppState, folder: PathBuf) -> Result<NamedProject, String> {
    crate::plugin_tracks::settled_in(state)?;
    let name = storage::project_name(&folder);
    let saved_before = known_folder(state)?;
    let (project, point) = end_drag_and_copy_to_save(&mut *session_taken_now(&state.session)?);
    let backup = backups::start_keeping_the_version_replaced(&folder, &project);
    let saved = disk::save_carrying_audio(saved_before.as_deref(), &folder, &project);
    backups::kept_once_saved(backup, saved.is_ok());
    saved.map_err(|e| could_not_save_words(&name, &e))?;
    let project = mark_saved_in(state, point, folder)?;
    safety_copy::forget_after_saving(state);
    Ok(NamedProject { project, name })
}

fn folder_to_save_in(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    state: &AppState,
    save_as: bool,
) -> Result<Option<PathBuf>, String> {
    let known = known_folder(state)?;
    match where_to_save(known, save_as) {
        SaveTo::Known(folder) => Ok(Some(folder)),
        SaveTo::Ask { name } => ask_where_to_save(app, window, &name),
    }
}

pub(crate) fn known_folder(state: &AppState) -> Result<Option<PathBuf>, String> {
    Ok(lock(&state.where_saved, "where saved")?.folder().map(Path::to_path_buf))
}

fn mark_saved_in(state: &AppState, point: SavePoint, folder: PathBuf) -> Result<ProjectView, String> {
    let mut session = session_taken_now(&state.session)?;
    session.mark_saved(point);
    *lock(&state.where_saved, "where saved")? = WhereSaved::In(folder);
    Ok(ProjectView::of(&session))
}

#[derive(Serialize)]
pub(crate) struct NamedProject {
    project: ProjectView,
    name: String,
}

#[derive(Serialize)]
pub(crate) struct OpenedProject {
    project: ProjectView,
    name: Option<String>,
    notice: Option<String>,
}

#[tauri::command(async)]
pub(crate) fn open_saved_project(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
    let_go: tauri::State<'_, LetGo>,
    unsaved_let_go: bool,
) -> Result<Option<OrAskFirst<OpenedProject>>, String> {
    opened_or_asking_first(&app, &state, &let_go, unsaved_let_go, || folder_chosen_to_open(&app, &window))
}

#[tauri::command(async)]
pub(crate) fn open_chosen_project(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    let_go: tauri::State<'_, LetGo>,
    unsaved_let_go: bool,
) -> Result<Option<OrAskFirst<OpenedProject>>, String> {
    opened_or_asking_first(&app, &state, &let_go, unsaved_let_go, || let_go.take_the_folder_asked_about())
}

pub(crate) fn opened_or_asking_first(
    app: &AppHandle,
    state: &AppState,
    let_go: &LetGo,
    unsaved_let_go: bool,
    choose: impl FnOnce() -> Option<PathBuf>,
) -> Result<Option<OrAskFirst<OpenedProject>>, String> {
    let chosen_then_opened = let_go.through_an_open(
        state,
        unsaved_let_go,
        choose,
        || crate::leaving::settled_to_leave(app),
        |folder, let_go_by_the_page| {
            let refused = |name: &str, e| could_not_open_words(name, &e);
            opened_telling(app, state, folder, refused, safety_copy::asked_with_an_alert(app), |standing| let_go_by_the_page.or_ask_first(standing))
        },
    );
    let Some((folder, opened)) = chosen_then_opened else {
        return Ok(None);
    };
    backups::show_in_the_menu(app);
    if opened.is_ok() {
        remember_as_last(app, &folder);
    }
    left_or_asking_first(state, opened).map(Some)
}

fn opened_telling<E: From<String>>(
    app: &AppHandle,
    state: &AppState,
    folder: &Path,
    refused: impl FnOnce(&str, StorageError) -> String,
    ask: impl FnOnce(&KeptFor) -> bool,
    leave: impl FnOnce(&Standing) -> Result<(), E>,
) -> Result<OpenedProject, E> {
    let name = storage::project_name(folder);
    let tell = |step: PluginsStarted| tell_opening(app, &name, step);
    tell(PluginsStarted { started: 0, of: 0 });
    let opened = opened_choosing(state, folder, |e| refused(&name, e), ask, leave, tell)?;
    layouts::keep_the_window_layout(app, state);
    Ok(OpenedProject { project: opened.view, name: Some(name), notice: opened.notice })
}

fn opened_choosing<E: From<String>>(
    state: &AppState,
    folder: &Path,
    refused: impl FnOnce(StorageError) -> String,
    ask: impl FnOnce(&KeptFor) -> bool,
    leave: impl FnOnce(&Standing) -> Result<(), E>,
    on_step: impl FnMut(PluginsStarted),
) -> Result<OpenedSession, E> {
    let file = disk::open_with_what_was_left_behind(folder).map_err(refused)?;
    safety_copy::leaving(state, || match safety_copy::chosen_on_open(folder, ask) {
        Opening::AsSaved => replace_with_opened_telling(state, file, folder, leave, on_step),
        Opening::BroughtBack(SafetyCopy { opened, chat }) => replace_with_brought_back(state, opened, chat, Some(folder), leave, on_step),
    })
}

#[tauri::command(async)]
pub(crate) fn revert_to_backup(app: AppHandle, state: tauri::State<'_, AppState>, backup: String) -> Result<Option<OpenedProject>, String> {
    let reverted = reverted_telling(&app, &state, &backup, backups::asked_with_an_alert(&app));
    backups::show_in_the_menu(&app);
    reverted
}

fn reverted_telling(app: &AppHandle, state: &AppState, backup: &str, ask: impl FnMut(&RevertAsked) -> bool) -> Result<Option<OpenedProject>, String> {
    let folder = known_folder(state)?.ok_or_else(|| could_not_revert_words(&NOT_SAVED_YET))?;
    let name = storage::project_name(&folder);
    let Some(opened) = reverted(state, &folder, backup, ask, |step| tell_opening(app, &name, step))? else {
        return Ok(None);
    };
    layouts::keep_the_window_layout(app, state);
    Ok(Some(OpenedProject { project: opened.view, name: Some(name), notice: opened.notice }))
}

const NOT_SAVED_YET: &str = "the song has not been saved yet, so it has no backups";

fn reverted(
    state: &AppState,
    folder: &Path,
    backup: &str,
    mut ask: impl FnMut(&RevertAsked) -> bool,
    mut on_step: impl FnMut(PluginsStarted),
) -> Result<Option<OpenedSession>, String> {
    let disk::Backup { opened, chat } = disk::open_backup(folder, backup).map_err(|e| could_not_revert_words(&e))?;
    let label = storage::backup_label(backup).unwrap_or_else(|| backup.to_string());
    loop {
        let asked = AskedInItsOwnAlert::noted(state)?;
        if !ask(&RevertAsked { label: label.clone(), unsaved: asked.unsaved() }) {
            return Ok(None);
        }
        let swapped = safety_copy::leaving(state, || {
            replace_with_brought_back(state, opened.clone(), chat.clone(), Some(folder), |standing| asked.or_ask_again(standing), &mut on_step)
        });
        match swapped {
            Ok(reverted) => return Ok(Some(reverted)),
            Err(NotLeft::AskFirst) => continue,
            Err(NotLeft::Because(why)) => return Err(why),
        }
    }
}

fn could_not_revert_words(why: &dyn std::fmt::Display) -> String {
    format!("Could not revert: {why}")
}

fn replace_with_brought_back<E: From<String>>(
    state: &AppState,
    OpenedFile { project, reverb_left_behind }: OpenedFile,
    chat: SavedChat,
    folder: Option<&Path>,
    leave: impl FnOnce(&Standing) -> Result<(), E>,
    on_step: impl FnMut(PluginsStarted),
) -> Result<OpenedSession, E> {
    let audio = match folder {
        Some(folder) => audio_read_for(&project, folder, state.sample_rate),
        None => AudioPool::new(state.sample_rate),
    };
    let missing = audio_missing(&project, |id| audio.buffer(id).is_some());
    let notice = notices_joined([missing_audio_notice(&project, &missing), reverb_left_behind.notice()]);
    let session = with_the_set_aside_of(Session::brought_back(project), chat.clone()).with_audio_missing(missing);
    let view = replace_session_telling(state, session, folder.map(Path::to_path_buf), audio, leave, on_step)?;
    safety_copy::hold_brought_back(state, chat)?;
    Ok(OpenedSession { view, notice })
}

fn folder_chosen_to_open(app: &AppHandle, window: &tauri::WebviewWindow) -> Option<PathBuf> {
    let mut panel = app.dialog().file().set_parent(window).set_title("Open project");
    if let Some(folder) = projects_folder(app).filter(|folder| folder.is_dir()) {
        panel = panel.set_directory(folder);
    }
    panel.blocking_pick_folder().and_then(|chosen| chosen.into_path().ok())
}

fn could_not_open_words(name: &str, error: &StorageError) -> String {
    let hint = match error {
        StorageError::NotAProject => format!(
            ". Choose a project's own folder: its name ends in .{}",
            storage::FOLDER_EXTENSION
        ),
        _ => String::new(),
    };
    format!("Could not open “{name}”: {error}{hint}")
}

struct OpenedSession {
    view: ProjectView,
    notice: Option<String>,
}

#[cfg(test)]
fn replace_with_opened(state: &AppState, project: Project, folder: &Path) -> Result<OpenedSession, String> {
    replace_with_opened_telling(state, OpenedFile { project, reverb_left_behind: Default::default() }, folder, crate::testing::whatever_stands, |_| {})
}

fn replace_with_opened_telling<E: From<String>>(
    state: &AppState,
    file: OpenedFile,
    folder: &Path,
    leave: impl FnOnce(&Standing) -> Result<(), E>,
    on_step: impl FnMut(PluginsStarted),
) -> Result<OpenedSession, E> {
    let OpenedFile { project, reverb_left_behind } = file;
    let audio = audio_read_for(&project, folder, state.sample_rate);
    let missing = audio_missing(&project, |id| audio.buffer(id).is_some());
    let notice = notices_joined([missing_audio_notice(&project, &missing), reverb_left_behind.notice()]);
    let chat = disk::open_chat(folder, &project.kit_tracks()).ok();
    let session = session_with_the_chat(Session::new(project), chat.clone()).with_audio_missing(missing);
    let view = replace_session_telling(state, session, Some(folder.to_path_buf()), audio, leave, on_step)?;
    if let Some(chat) = chat {
        safety_copy::hold_conversation(state, &chat.entries, &chat.lyrics, chat.summary.as_ref());
    }
    Ok(OpenedSession { view, notice })
}

fn notices_joined(notices: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let told: Vec<String> = notices.into_iter().flatten().collect();
    (!told.is_empty()).then(|| told.join(" "))
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct OpeningView<'a> {
    name: &'a str,
    started: usize,
    of: usize,
}

fn tell_opening(app: &AppHandle, name: &str, PluginsStarted { started, of }: PluginsStarted) {
    if let Err(error) = app.emit(PROJECT_OPENING, OpeningView { name, started, of }) {
        eprintln!("the page was not told how the open is going: {error}");
    }
}

pub(crate) fn audio_read_for(project: &Project, folder: &Path, sample_rate: u32) -> AudioPool {
    let pool = AudioPool::new(sample_rate);
    let found = audio_files(project).into_iter().map(|file| (file, disk::audio_file_to_read(folder, file)));
    let (to_read, _refused) = grouped_by_file(found);
    pool.read_each(to_read);
    pool
}

#[cfg(test)]
fn session_opened_from(project: Project, folder: &Path) -> Session {
    let chat = disk::open_chat(folder, &project.kit_tracks()).ok();
    session_with_the_chat(Session::new(project), chat)
}

fn session_with_the_chat(session: Session, chat: Option<SavedChat>) -> Session {
    match chat {
        Some(saved) => with_the_set_aside_of(session, saved),
        None => session,
    }
}

fn with_the_set_aside_of(mut session: Session, saved: SavedChat) -> Session {
    session.keep_set_aside(saved.set_aside, saved.ids_named);
    session
}

#[tauri::command]
pub(crate) fn load_chat(state: tauri::State<'_, AppState>) -> Result<Vec<ChatEntry>, String> {
    saved_chat_part(&state, |saved| saved.entries)
}

#[tauri::command]
pub(crate) fn load_lyrics(state: tauri::State<'_, AppState>) -> Result<Vec<LyricsCard>, String> {
    saved_chat_part(&state, |saved| saved.lyrics)
}

#[tauri::command]
pub(crate) fn load_chat_summary(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<Option<ChatSummary>, String> {
    chat_summary_made_here(&state, summaries_file(&app).as_deref())
}

fn chat_summary_made_here(state: &AppState, made: Option<&Path>) -> Result<Option<ChatSummary>, String> {
    saved_chat_part(state, |saved| summaries_made::made_here(made, saved.summary))
}

fn summaries_file(app: &AppHandle) -> Option<PathBuf> {
    config_folder(app).map(|config| summaries_made::summaries_file_in(&config))
}

fn remember_made(made: Option<&Path>, summary: &ChatSummary) {
    let Some(file) = made else {
        eprintln!("the conversation's summary will be made again when it is next needed, as SAW has no folder of its own");
        return;
    };
    if let Err(error) = summaries_made::remember_made(file, summary) {
        eprintln!("the conversation's summary will be made again when it is next needed, as SAW could not note that it made it: {error}");
    }
}

fn saved_chat_part<T: Default>(state: &AppState, part: impl FnOnce(SavedChat) -> T) -> Result<T, String> {
    Ok(saved_chat(state)?.map(part).unwrap_or_default())
}

fn saved_chat(state: &AppState) -> Result<Option<SavedChat>, String> {
    if let Some(brought_back) = safety_copy::brought_back_conversation(state)? {
        return Ok(Some(brought_back));
    }
    let Some(folder) = folder_once_the_conversation_is_read(state)? else {
        return Ok(None);
    };
    let kit_tracks = session_taken_now(&state.session)?.project().kit_tracks();
    disk::open_chat(&folder, &kit_tracks).map(Some).map_err(|e| chat_not_shown_words(&e))
}

fn folder_once_the_conversation_is_read(state: &AppState) -> Result<Option<PathBuf>, String> {
    let mut where_saved = lock(&state.where_saved, "where saved")?;
    *where_saved = std::mem::take(&mut *where_saved).with_conversation_read();
    Ok(where_saved.folder().map(Path::to_path_buf))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ChatSaved {
    Written,
    WaitingForFirstSave,
    WaitingForMusicSave,
}

impl From<ConversationWaits> for ChatSaved {
    fn from(waits: ConversationWaits) -> Self {
        match waits {
            ConversationWaits::ForFirstSave => ChatSaved::WaitingForFirstSave,
            ConversationWaits::ForMusicSave => ChatSaved::WaitingForMusicSave,
        }
    }
}

#[tauri::command]
pub(crate) fn save_chat(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    entries: Vec<ChatEntry>,
    lyrics: Vec<LyricsCard>,
    summary: Option<ChatSummary>,
) -> Result<ChatSaved, String> {
    chat_saved_remembering(&state, summaries_file(&app).as_deref(), &entries, &lyrics, summary.as_ref())
}

fn chat_saved_remembering(
    state: &AppState,
    made: Option<&Path>,
    entries: &[ChatEntry],
    lyrics: &[LyricsCard],
    summary: Option<&ChatSummary>,
) -> Result<ChatSaved, String> {
    safety_copy::hold_conversation(state, entries, lyrics, summary);
    let chat = match where_the_conversation_sent_goes(state, ChatHolds::of(entries, lyrics))? {
        Ok(chat) => chat,
        Err(waits) => return Ok(waits.into()),
    };
    chat.write(entries, lyrics, summary)?;
    if let Some(summary) = summary {
        remember_made(made, summary);
    }
    Ok(ChatSaved::Written)
}

struct ChatToWrite {
    folder: PathBuf,
    kept: Vec<SetAside>,
}

impl ChatToWrite {
    fn of(session: &Session, where_saved: &WhereSaved, now: SystemTime) -> Result<ChatToWrite, ConversationWaits> {
        let folder = where_saved.conversation_goes(Music::of(session))?.to_path_buf();
        Ok(ChatToWrite { folder, kept: session.set_aside_to_save(now) })
    }

    fn write(&self, entries: &[ChatEntry], lyrics: &[LyricsCard], summary: Option<&ChatSummary>) -> Result<(), String> {
        disk::save_chat(&self.folder, entries, lyrics, summary, &self.kept).map_err(|e| chat_not_saved_words(&e))
    }
}

fn where_the_conversation_sent_goes(
    state: &AppState,
    holds: ChatHolds,
) -> Result<Result<ChatToWrite, ConversationWaits>, String> {
    let session = session_taken_now(&state.session)?;
    let mut where_saved = lock(&state.where_saved, "where saved")?;
    *where_saved = std::mem::take(&mut *where_saved).with_conversation_sent(holds);
    Ok(ChatToWrite::of(&session, &where_saved, SystemTime::now()))
}

fn chat_not_shown_words(error: &StorageError) -> String {
    format!("The saved conversation could not be shown: {error}")
}

fn chat_not_saved_words(error: &StorageError) -> String {
    format!("The conversation could not be saved: {error}")
}

fn why_not_reopened(error: StorageError, folder: &Path, still_there: impl FnOnce() -> bool) -> String {
    match error {
        StorageError::NotAProject if !still_there() => format!("it is no longer at {}", folder.display()),
        error => error.to_string(),
    }
}

fn not_reopened_notice(name: &str, why: &str) -> String {
    format!("Could not reopen “{name}”: {why}. A new project was started instead.")
}

#[tauri::command(async)]
pub(crate) fn reopen_last_project(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<Option<OpenedProject>, String> {
    let reopened = reopened_at_launch(&app, &state);
    backups::show_in_the_menu(&app);
    reopened
}

#[expect(clippy::disallowed_methods, reason = "bug 458: the reopen at launch swaps the last project in without checking for an edit made before it finishes")]
fn reopened_at_launch(app: &AppHandle, state: &AppState) -> Result<Option<OpenedProject>, String> {
    reopen_once(&state.reopen_forgone, || {
        if let Some(copy) = safety_copy::never_saved_chosen_at_launch(state, safety_copy::asked_with_an_alert(app)) {
            return never_saved_brought_back(app, state, copy).map(Some);
        }
        let Some(marker) = last_project_marker(app) else {
            return Ok(None);
        };
        reopened_as_noted(&marker, |folder| {
            opened_telling(app, state, folder, |_, e| why_not_reopened(e, folder, || folder.exists()), safety_copy::asked_with_an_alert(app), whatever_stands)
        })
        .transpose()
    })
}

#[expect(clippy::disallowed_methods, reason = "bug 458: the never-saved song's safety copy is swapped in at launch without checking for an edit made while its alert was up")]
fn never_saved_brought_back(app: &AppHandle, state: &AppState, SafetyCopy { opened, chat }: SafetyCopy) -> Result<OpenedProject, String> {
    let opened = safety_copy::leaving(state, || replace_with_brought_back(state, opened, chat, None, whatever_stands, |_| {}))?;
    layouts::keep_the_window_layout(app, state);
    Ok(OpenedProject { project: opened.view, name: None, notice: opened.notice })
}

fn reopen_once<T>(asked: &AtomicBool, reopen: impl FnOnce() -> Result<Option<T>, String>) -> Result<Option<T>, String> {
    if asked.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    reopen()
}

fn reopened_as_noted<T>(marker: &Path, reopen: impl FnOnce(&Path) -> Result<T, String>) -> Option<Result<T, String>> {
    let folder = disk::last_project(marker)?;
    disk::forget_last(marker);
    Some(
        reopen(&folder)
            .inspect(|_| disk::remember_last(marker, &folder))
            .map_err(|why| not_reopened_notice(&storage::project_name(&folder), &why)),
    )
}

#[tauri::command]
pub(crate) fn set_window_title(window: tauri::WebviewWindow, title: String) -> Result<(), String> {
    window.set_title(&title).map_err(|e| e.to_string())
}

const FILE_MENU_CHOSEN: &str = "file-menu";
const PROJECT_OPENING: &str = "project-opening";
type FileItem = (&'static str, &'static str, Option<&'static str>);

const FILE_MENU_GROUPS: [&[FileItem]; 3] = [
    &[("new", "New…", Some("CmdOrCtrl+N")), ("open", "Open…", Some("CmdOrCtrl+O"))],
    &[
        ("save", "Save", Some("CmdOrCtrl+S")),
        ("saveAs", "Save As…", Some("CmdOrCtrl+Shift+S")),
        ("exportToLogic", "Export to Logic…", None),
    ],
    &[("importAudio", "Import Audio…", Some("CmdOrCtrl+Shift+I")), ("setTheTone", "Set the Tone…", None)],
];

pub(crate) fn is_a_file_item(id: &str) -> bool {
    file_item_ids().any(|item| item == id)
}

pub(crate) fn file_item_ids() -> impl Iterator<Item = &'static str> {
    FILE_MENU_GROUPS.into_iter().flatten().map(|(id, _, _)| *id)
}

enum FileMenuEntry {
    Item(MenuItem<tauri::Wry>),
    Submenu(Submenu<tauri::Wry>),
    Separator(PredefinedMenuItem<tauri::Wry>),
}

impl FileMenuEntry {
    fn as_menu_item(&self) -> &dyn IsMenuItem<tauri::Wry> {
        match self {
            FileMenuEntry::Item(item) => item,
            FileMenuEntry::Submenu(submenu) => submenu,
            FileMenuEntry::Separator(separator) => separator,
        }
    }
}

pub(crate) fn add_file_items(app: &AppHandle, menu: &Menu<tauri::Wry>) -> tauri::Result<()> {
    let entries = file_menu_entries(app)?;
    let items: Vec<&dyn IsMenuItem<tauri::Wry>> = entries.iter().map(FileMenuEntry::as_menu_item).collect();

    match menus::submenu_titled(menu, FILE_MENU_TITLE)? {
        Some(file) => file.prepend_items(&items),
        None => menus::insert_own_submenu(
            app,
            menu,
            FILE_MENU_TITLE,
            FILE_MENU_POSITION_AFTER_THE_APP_MENU,
            all_but_the_foot_separator(&items),
        ),
    }
}

pub(crate) fn file_item_chosen(app: &AppHandle, id: &str) {
    if let Err(error) = app.emit(FILE_MENU_CHOSEN, id) {
        eprintln!("warning: the File menu's {id} did not reach the window: {error}");
    }
}

fn file_menu_entries(app: &AppHandle) -> tauri::Result<Vec<FileMenuEntry>> {
    let mut entries = Vec::new();
    for group in FILE_MENU_GROUPS {
        for (id, text, shortcut) in group {
            entries.push(FileMenuEntry::Item(MenuItem::with_id(app, *id, *text, true, *shortcut)?));
            if *id == REVERT_TO_COMES_AFTER {
                entries.push(FileMenuEntry::Submenu(backups::revert_submenu(app)?));
            }
        }
        entries.push(FileMenuEntry::Separator(PredefinedMenuItem::separator(app)?));
    }
    Ok(entries)
}

const FILE_MENU_TITLE: &str = "File";
const REVERT_TO_COMES_AFTER: &str = "saveAs";

const FILE_MENU_POSITION_AFTER_THE_APP_MENU: usize = 1;

pub(crate) fn file_submenu_item(app: &AppHandle, id: &str) -> Option<Submenu<tauri::Wry>> {
    let file = menus::submenu_titled(&app.menu()?, FILE_MENU_TITLE).ok()??;
    file.get(id)?.as_submenu().cloned()
}

fn all_but_the_foot_separator<T>(items: &[T]) -> &[T] {
    &items[..items.len() - 1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use crate::quit::has_unsaved_work_in;
    use crate::testing::{app_state_on_an_engine, demo_session, keys_of, page_json, rewrite_bar_1};
    use saw_core::storage::{PastProposal, Speaker};
    use saw_core::{Command, LiveSetting, MAX_SET_ASIDE_NOTES, NotesWrite, WhySetAside};

    #[test]
    fn the_pages_words_for_a_saved_or_opened_project_are_the_ones_written_here() {
        assert_eq!(
            keys_of(&page_json(NamedProject {
                project: ProjectView::of(&demo_session()),
                name: String::new(),
            })),
            ["name", "project"]
        );
        assert_eq!(
            keys_of(&page_json(OpenedProject {
                project: ProjectView::of(&demo_session()),
                name: None,
                notice: None,
            })),
            ["name", "notice", "project"]
        );
    }

    #[test]
    fn the_file_menus_items_are_the_ones_the_page_listens_for() {
        assert_eq!(FILE_MENU_CHOSEN, "file-menu");
        assert_eq!(file_item_ids().collect::<Vec<_>>(), ["new", "open", "save", "saveAs", "exportToLogic", "importAudio", "setTheTone"]);
    }

    #[test]
    fn projects_are_kept_in_a_saw_folder_inside_the_music_folder() {
        assert_eq!(projects_folder_in(Path::new("/Users/me/Music")), PathBuf::from("/Users/me/Music/SAW"));
        assert_eq!(last_project_marker_in(Path::new("/config")), PathBuf::from("/config/last-project.txt"));
    }

    #[test]
    fn a_project_saved_before_is_saved_where_it_was_unless_saved_as() {
        let known = PathBuf::from("/Music/SAW/Song.saw");
        assert!(matches!(where_to_save(Some(known.clone()), false), SaveTo::Known(folder) if folder == known));
        assert!(matches!(where_to_save(Some(known), true), SaveTo::Ask { name } if name == "Song"));
    }

    #[test]
    fn a_project_never_saved_is_offered_as_untitled() {
        assert!(matches!(where_to_save(None, false), SaveTo::Ask { name } if name == "Untitled"));
        assert!(matches!(where_to_save(None, true), SaveTo::Ask { name } if name == "Untitled"));
        assert_eq!(with_project_ending("Untitled"), "Untitled.saw");
    }

    #[test]
    fn a_folder_chosen_without_the_project_ending_is_given_it() {
        assert_eq!(ending_given(PathBuf::from("/Music/Song.saw")), ChosenFolder::AsTyped(PathBuf::from("/Music/Song.saw")));
        assert_eq!(ending_given(PathBuf::from("/Music/Song")), ChosenFolder::EndingAdded(PathBuf::from("/Music/Song.saw")));
        assert_eq!(ending_given(PathBuf::from("/Music/Song.txt")), ChosenFolder::EndingAdded(PathBuf::from("/Music/Song.txt.saw")));
    }

    #[test]
    fn a_folder_chosen_as_typed_is_saved_to_even_when_it_is_already_there() {
        let typed = PathBuf::from("/Music/Song.saw");
        assert_eq!(folder_to_save_as_chosen(ChosenFolder::AsTyped(typed.clone()), |_| true), Ok(typed.clone()));
        assert_eq!(folder_to_save_as_chosen(ChosenFolder::AsTyped(typed.clone()), |_| false), Ok(typed));
    }

    #[test]
    fn a_folder_given_the_ending_is_saved_to_only_when_nothing_is_there_by_that_name() {
        let given = PathBuf::from("/Music/Song.saw");
        assert_eq!(folder_to_save_as_chosen(ChosenFolder::EndingAdded(given.clone()), |_| false), Ok(given.clone()));
        assert_eq!(
            folder_to_save_as_chosen(ChosenFolder::EndingAdded(given.clone()), |folder| folder == given),
            Err("Could not save: “Song.saw” is already there. Save again and choose it by its full name, or another name.".to_string())
        );
    }

    #[test]
    fn a_folder_given_the_ending_that_is_already_there_is_refused_by_its_full_name() {
        assert_eq!(
            already_there_words(Path::new("/Music/Song.saw")),
            "Could not save: “Song.saw” is already there. Save again and choose it by its full name, or another name."
        );
    }

    #[test]
    fn a_save_or_an_open_that_fails_names_the_project_and_says_why() {
        assert_eq!(
            could_not_save_words("Song", &StorageError::NotWritten("the disk is full".to_string())),
            "Could not save “Song”: it could not be written: the disk is full"
        );
        assert_eq!(
            could_not_open_words("Song", &StorageError::Damaged("the project file is not JSON".to_string())),
            "Could not open “Song”: it is damaged: the project file is not JSON"
        );
    }

    #[test]
    fn opening_a_folder_that_is_not_a_project_says_how_to_choose_one() {
        assert_eq!(
            could_not_open_words("Music", &StorageError::NotAProject),
            "Could not open “Music”: it is not a SAW project. Choose a project's own folder: its name ends in .saw"
        );
    }

    #[test]
    fn the_pages_words_for_what_saving_the_conversation_did_are_the_ones_written_here() {
        assert_eq!(page_json(ChatSaved::Written), "written");
        assert_eq!(page_json(ChatSaved::WaitingForFirstSave), "waitingForFirstSave");
        assert_eq!(page_json(ChatSaved::WaitingForMusicSave), "waitingForMusicSave");
    }

    #[test]
    fn the_page_is_told_what_the_conversation_waits_for() {
        assert_eq!(page_json(ChatSaved::from(ConversationWaits::ForFirstSave)), "waitingForFirstSave");
        assert_eq!(page_json(ChatSaved::from(ConversationWaits::ForMusicSave)), "waitingForMusicSave");
    }

    #[test]
    fn a_conversation_that_cannot_be_read_or_saved_says_why() {
        let why = StorageError::NotRead("permission denied".to_string());
        assert_eq!(chat_not_shown_words(&why), "The saved conversation could not be shown: it could not be read: permission denied");
        assert_eq!(chat_not_saved_words(&why), "The conversation could not be saved: it could not be read: permission denied");
    }

    #[test]
    fn a_last_project_that_is_gone_is_said_to_be_no_longer_there() {
        let folder = Path::new("/Music/SAW/Song.saw");
        assert_eq!(why_not_reopened(StorageError::NotAProject, folder, || false), "it is no longer at /Music/SAW/Song.saw");
        assert_eq!(why_not_reopened(StorageError::NotAProject, folder, || true), "it is not a SAW project");
    }

    #[test]
    fn the_last_project_is_looked_for_only_when_it_is_not_a_project() {
        let damaged = StorageError::Damaged("the project file is not JSON".to_string());
        assert_eq!(
            why_not_reopened(damaged, Path::new("/gone"), || panic!("not looked for")),
            "it is damaged: the project file is not JSON"
        );
    }

    #[test]
    fn a_last_project_not_reopened_is_told_once_the_window_is_up() {
        assert_eq!(
            not_reopened_notice("Song", "it is no longer at /Music/SAW/Song.saw"),
            "Could not reopen “Song”: it is no longer at /Music/SAW/Song.saw. A new project was started instead."
        );
    }

    fn marker_noting_a_song(test: &str) -> (PathBuf, PathBuf) {
        let song = song_in_scratch(test);
        let marker = song.with_file_name(LAST_PROJECT_MARKER);
        disk::remember_last(&marker, &song);
        (marker, song)
    }

    #[test]
    fn the_last_project_is_reopened_only_on_the_first_ask() {
        let asked = AtomicBool::new(false);

        let first = reopen_once(&asked, || Ok(Some("dembow")));
        let second = reopen_once(&asked, || -> Result<Option<&str>, String> { panic!("reopened twice") });

        assert_eq!((first, second), (Ok(Some("dembow")), Ok(None)));
    }

    #[test]
    fn the_last_project_is_not_reopened_over_a_project_opened_or_made_before_it_was_asked_for() {
        let (state, _processor) = app_state_on_an_engine(Session::new(Project::demo()), 44_100);

        crate::made_new(&state, Project::empty(saw_core::TimeSignature::new(4, 4)), crate::testing::whatever_stands).unwrap();

        assert_eq!(reopen_once(&state.reopen_forgone, || -> Result<Option<&str>, String> { panic!("reopened over it") }), Ok(None));
    }

    #[test]
    fn a_last_project_reopened_stays_the_last_project() {
        let (marker, song) = marker_noting_a_song("reopened-kept");

        let reopened = reopened_as_noted(&marker, |folder| {
            assert_eq!(folder, song);
            Ok("opened")
        });

        assert_eq!((reopened, disk::last_project(&marker)), (Some(Ok("opened")), Some(song)));
    }

    #[test]
    fn nothing_is_reopened_when_no_last_project_is_noted() {
        let song = song_in_scratch("reopened-none");
        let marker = song.with_file_name(LAST_PROJECT_MARKER);

        let reopened = reopened_as_noted(&marker, |_| -> Result<(), String> { panic!("nothing to reopen") });

        assert_eq!(reopened, None);
    }

    #[test]
    fn a_last_project_not_reopened_is_forgotten_and_told() {
        let (marker, _) = marker_noting_a_song("reopened-refused");

        let reopened = reopened_as_noted(&marker, |_| -> Result<(), String> { Err("it is not a SAW project".to_string()) });

        assert_eq!(
            (reopened, disk::last_project(&marker)),
            (Some(Err("Could not reopen “Song”: it is not a SAW project. A new project was started instead.".to_string())), None)
        );
    }

    #[test]
    fn a_last_project_whose_reopening_never_finishes_is_not_reopened_at_the_next_launch() {
        let (marker, _) = marker_noting_a_song("reopened-stopped");

        let stopped = std::panic::catch_unwind(|| reopened_as_noted(&marker, |_| -> Result<(), String> { panic!("stopped while reopening") }));

        assert!(stopped.is_err());
        assert_eq!(disk::last_project(&marker), None);
    }

    #[test]
    fn the_file_menus_items_read_and_are_reached_as_on_a_mac() {
        assert_eq!(
            FILE_MENU_GROUPS,
            [
                &[("new", "New…", Some("CmdOrCtrl+N")), ("open", "Open…", Some("CmdOrCtrl+O"))][..],
                &[
                    ("save", "Save", Some("CmdOrCtrl+S")),
                    ("saveAs", "Save As…", Some("CmdOrCtrl+Shift+S")),
                    ("exportToLogic", "Export to Logic…", None),
                ][..],
                &[("importAudio", "Import Audio…", Some("CmdOrCtrl+Shift+I")), ("setTheTone", "Set the Tone…", None)][..],
            ]
        );
        assert_eq!((FILE_MENU_TITLE, FILE_MENU_POSITION_AFTER_THE_APP_MENU), ("File", 1));
    }

    #[test]
    fn a_file_menu_of_our_own_has_no_separator_at_its_foot() {
        assert_eq!(all_but_the_foot_separator(&["new", "open", "-", "save", "saveAs", "-"]), ["new", "open", "-", "save", "saveAs"]);
    }

    #[test]
    fn a_save_writes_the_project_as_the_user_sees_it() {
        let mut session = demo_session();
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let (project, point) = end_drag_and_copy_to_save(&mut session);
        assert_eq!(&project, session.project());
        assert_eq!(point, session.save_point());
    }

    #[test]
    fn a_save_mid_drag_writes_the_drag_so_far_and_keeps_it_as_saved() {
        let mut session = demo_session();
        session.drag(LiveSetting::Tempo { bpm: 90.0 }).unwrap();
        let (project, point) = end_drag_and_copy_to_save(&mut session);
        session.mark_saved(point);
        assert_eq!(project.tempo_bpm(), 90.0);
        assert!(!session.has_unsaved_changes());
        assert_eq!(session.end_drag(), None, "the save kept the drag already");
    }

    #[test]
    fn an_edit_made_while_the_disk_is_written_stays_unsaved() {
        let mut session = demo_session();
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let (_, point) = end_drag_and_copy_to_save(&mut session);
        session.edit(vec![Command::SetTempo { bpm: 100.0 }]).unwrap();
        session.mark_saved(point);
        assert!(session.has_unsaved_changes());
        session.undo().unwrap();
        assert!(!session.has_unsaved_changes(), "undone back to what was written");
    }

    fn song_in_scratch(test: &str) -> PathBuf {
        let folder = saw_test_folders::scratch(&format!("shell-{test}"));
        folder.join("Song.saw")
    }

    fn a_card_for(id: u32) -> Vec<ChatEntry> {
        vec![ChatEntry { proposal: Some(PastProposal::SetAside { id }), ..ChatEntry::said(Speaker::Claude, "Here.") }]
    }

    fn kept_in(folder: &Path) -> Vec<(u32, WhySetAside)> {
        disk::open_chat(folder, &HashSet::new()).unwrap().set_aside.iter().map(|kept| (kept.proposal.id, kept.why)).collect()
    }

    fn written_from(session: &Session, folder: &Path, entries: &[ChatEntry]) {
        let saved = WhereSaved::In(folder.to_path_buf());
        ChatToWrite::of(session, &saved, SystemTime::now()).expect("the music is saved").write(entries, &[], None).unwrap();
    }

    #[test]
    fn the_chat_is_written_with_the_sessions_set_aside_proposals_and_the_open_one_as_saved_which_stays_open() {
        let mut session = demo_session();
        let rejected = rewrite_bar_1(&mut session);
        session.reject();
        let open = rewrite_bar_1(&mut session);
        let folder = song_in_scratch("chat-with-kept");

        written_from(&session, &folder, &a_card_for(open));

        assert_eq!(kept_in(&folder), [(open, WhySetAside::Saved), (rejected, WhySetAside::Rejected)]);
        assert_eq!(disk::open_chat(&folder, &session.project().kit_tracks()).unwrap().entries, a_card_for(open));
        assert_eq!(session.proposal().map(|open| open.id), Some(open));
    }

    #[test]
    fn a_proposal_too_big_to_save_is_left_out_of_the_chat_written() {
        let mut session = demo_session();
        let notes: String = (0..MAX_SET_ASIDE_NOTES).map(|n| format!("1.1.{:03} C4 1/16 v100\n", n % 960)).collect();
        session.write_notes(NotesWrite::new("Synth", 1, 1, &notes)).unwrap();
        let folder = song_in_scratch("chat-too-big-to-keep");

        written_from(&session, &folder, &[]);
        session.reject();
        let kept_one_too_big = session.set_aside().iter().map(|kept| kept.too_big_to_save).collect::<Vec<_>>();
        written_from(&session, &folder, &[]);

        assert_eq!(kept_one_too_big, [true]);
        assert_eq!(kept_in(&folder), []);
    }

    fn untitled_with_a_conversation_waiting(session: Session) -> AppState {
        let (state, _processor) = app_state_on_an_engine(session, 44_100);
        let said = [ChatEntry::said(Speaker::User, "what is here?")];
        assert!(matches!(where_the_conversation_sent_goes(&state, ChatHolds::of(&said, &[])), Ok(Err(ConversationWaits::ForFirstSave))));
        state
    }

    #[test]
    fn after_a_reload_an_untitled_projects_lost_conversation_is_not_work_to_lose() {
        let state = untitled_with_a_conversation_waiting(demo_session());
        assert!(has_unsaved_work_in(&state.session, &state.where_saved));

        assert!(saved_chat(&state).unwrap().is_none());

        assert!(!has_unsaved_work_in(&state.session, &state.where_saved));
    }

    #[test]
    fn after_a_reload_an_untitled_projects_unsaved_music_is_still_work_to_lose() {
        let mut edited = demo_session();
        edited.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let state = untitled_with_a_conversation_waiting(edited);

        assert!(saved_chat(&state).unwrap().is_none());

        assert!(has_unsaved_work_in(&state.session, &state.where_saved));
    }

    #[test]
    fn the_chat_waits_with_nothing_written_while_the_music_is_unsaved() {
        let mut session = demo_session();
        session.edit(vec![Command::SetTempo { bpm: 90.0 }]).unwrap();
        let saved = WhereSaved::In(song_in_scratch("chat-waits"));

        assert!(matches!(ChatToWrite::of(&session, &saved, SystemTime::now()), Err(ConversationWaits::ForMusicSave)));
    }

    #[test]
    fn a_project_opened_from_its_folder_shows_what_its_chat_kept_and_numbers_new_proposals_after_it() {
        let mut earlier = demo_session();
        let rejected = rewrite_bar_1(&mut earlier);
        earlier.reject();
        let open = rewrite_bar_1(&mut earlier);
        let folder = song_in_scratch("opened-with-kept");
        written_from(&earlier, &folder, &[a_card_for(open), a_card_for(open + 5)].concat());

        let mut session = session_opened_from(Project::demo(), &folder);

        let view = page_json(ProjectView::of(&session));
        let shown: Vec<(u64, &str)> = view["setAside"].as_array().unwrap().iter().map(|kept| (kept["id"].as_u64().unwrap(), kept["why"].as_str().unwrap())).collect();
        assert_eq!(shown, [(u64::from(open), "saved"), (u64::from(rejected), "rejected")]);
        assert_eq!(rewrite_bar_1(&mut session), open + 6, "after every number the chat names");
    }

    #[test]
    fn a_project_whose_chat_cannot_be_read_opens_with_nothing_kept() {
        let folder = song_in_scratch("opened-with-a-damaged-chat");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(storage::CHAT_FILE), "{ not a chat").unwrap();

        let mut session = session_opened_from(Project::demo(), &folder);

        assert_eq!(session.set_aside(), []);
        assert_eq!(rewrite_bar_1(&mut session), 1);
    }
}
