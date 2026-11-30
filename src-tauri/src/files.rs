use std::path::{Path, PathBuf};

use saw_core::storage::{self, ChatEntry, StorageError};
use saw_core::{Project, SavePoint, Session};
use serde::Serialize;
use tauri::menu::{IsMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::where_saved::{ConversationWaits, Music, WhereSaved};
use crate::{AppState, ProjectView, lock, replace_project};

const PROJECTS_FOLDER_IN_MUSIC: &str = "SAW";
const UNTITLED: &str = "Untitled";

const LAST_PROJECT_MARKER: &str = "last-project.txt";

fn projects_folder_in(music: &Path) -> PathBuf {
    music.join(PROJECTS_FOLDER_IN_MUSIC)
}

fn last_project_marker_in(config: &Path) -> PathBuf {
    config.join(LAST_PROJECT_MARKER)
}

fn projects_folder(app: &AppHandle) -> Option<PathBuf> {
    app.path().audio_dir().ok().map(|music| projects_folder_in(&music))
}

fn last_project_marker(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|config| last_project_marker_in(&config))
}

fn remember_as_last(app: &AppHandle, folder: &Path) {
    if let Some(marker) = last_project_marker(app) {
        storage::remember_last(&marker, folder);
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
    let name = storage::project_name(&folder);
    let (project, point) = end_drag_and_copy_to_save(&mut *lock(&state.session, "session")?);
    storage::save(&folder, &project).map_err(|e| could_not_save_words(&name, &e))?;
    remember_as_last(&app, &folder);
    let project = mark_saved_in(&state, point, folder)?;
    Ok(Some(NamedProject { project, name }))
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

fn known_folder(state: &AppState) -> Result<Option<PathBuf>, String> {
    Ok(lock(&state.where_saved, "where saved")?.folder().map(Path::to_path_buf))
}

fn mark_saved_in(state: &AppState, point: SavePoint, folder: PathBuf) -> Result<ProjectView, String> {
    let mut session = lock(&state.session, "session")?;
    session.mark_saved(point);
    *lock(&state.where_saved, "where saved")? = WhereSaved::In(folder);
    Ok(ProjectView::of(&session))
}

#[derive(Serialize)]
pub(crate) struct NamedProject {
    project: ProjectView,
    name: String,
}

#[tauri::command(async)]
pub(crate) fn open_saved_project(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<Option<NamedProject>, String> {
    let mut panel = app.dialog().file().set_parent(&window).set_title("Open project");
    if let Some(folder) = projects_folder(&app).filter(|folder| folder.is_dir()) {
        panel = panel.set_directory(folder);
    }
    let Some(folder) = panel.blocking_pick_folder().and_then(|chosen| chosen.into_path().ok()) else {
        return Ok(None);
    };
    let name = storage::project_name(&folder);
    let project = storage::open(&folder).map_err(|e| could_not_open_words(&name, &e))?;
    remember_as_last(&app, &folder);
    let project = replace_project(&state, project, Some(folder))?;
    Ok(Some(NamedProject { project, name }))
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

#[tauri::command]
pub(crate) fn load_chat(state: tauri::State<'_, AppState>) -> Result<Vec<ChatEntry>, String> {
    let Some(folder) = known_folder(&state)? else {
        return Ok(Vec::new());
    };
    storage::open_chat(&folder).map_err(|e| chat_not_shown_words(&e))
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
pub(crate) fn save_chat(state: tauri::State<'_, AppState>, entries: Vec<ChatEntry>) -> Result<ChatSaved, String> {
    let folder = match where_the_conversation_sent_goes(&state, &entries)? {
        Ok(folder) => folder,
        Err(waits) => return Ok(waits.into()),
    };
    storage::save_chat(&folder, &entries).map_err(|e| chat_not_saved_words(&e))?;
    Ok(ChatSaved::Written)
}

fn where_the_conversation_sent_goes(
    state: &AppState,
    conversation: &[ChatEntry],
) -> Result<Result<PathBuf, ConversationWaits>, String> {
    let session = lock(&state.session, "session")?;
    let mut where_saved = lock(&state.where_saved, "where saved")?;
    *where_saved = std::mem::take(&mut *where_saved).with_conversation_sent(conversation);
    Ok(where_saved.conversation_goes(Music::of(&session)).map(Path::to_path_buf))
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

pub(crate) fn reopen_last_project(app: &AppHandle, state: &AppState) {
    let Some(marker) = last_project_marker(app) else {
        return;
    };
    let Some(folder) = storage::last_project(&marker) else {
        return;
    };
    let name = storage::project_name(&folder);
    let reopened = storage::open(&folder)
        .map_err(|e| why_not_reopened(e, &folder, || folder.exists()))
        .and_then(|project| replace_project(state, project, Some(folder.clone())));
    if let Err(why) = reopened {
        storage::forget_last(&marker);
        if let Ok(mut notice) = state.launch_notice.lock() {
            *notice = Some(not_reopened_notice(&name, &why));
        }
    }
}

#[tauri::command]
pub(crate) fn launch_notice(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(lock(&state.launch_notice, "launch notice")?.take())
}

#[tauri::command]
pub(crate) fn set_window_title(window: tauri::WebviewWindow, title: String) -> Result<(), String> {
    window.set_title(&title).map_err(|e| e.to_string())
}

const FILE_MENU_CHOSEN: &str = "file-menu";
pub(crate) const FILE_MENU_ITEMS: [(&str, &str, &str); 4] = [
    ("new", "New…", "CmdOrCtrl+N"),
    ("open", "Open…", "CmdOrCtrl+O"),
    ("save", "Save", "CmdOrCtrl+S"),
    ("saveAs", "Save As…", "CmdOrCtrl+Shift+S"),
];

pub(crate) fn add_file_items(app: &AppHandle, menu: &Menu<tauri::Wry>) -> tauri::Result<()> {
    let [new, open, save, save_as] = own_file_items(app)?;
    let (after_open, after_save) = two_separators(app)?;
    let items: [&dyn IsMenuItem<tauri::Wry>; 6] = [&new, &open, &after_open, &save, &save_as, &after_save];

    match stock_file_menu(menu)? {
        Some(file) => file.prepend_items(&items),
        None => insert_own_file_menu(app, menu, all_but_the_foot_separator(&items)),
    }
}

pub(crate) fn file_item_chosen(app: &AppHandle, id: &str) {
    if let Err(error) = app.emit(FILE_MENU_CHOSEN, id) {
        eprintln!("warning: the File menu's {id} did not reach the window: {error}");
    }
}

fn own_file_items(app: &AppHandle) -> tauri::Result<[MenuItem<tauri::Wry>; 4]> {
    let [new, open, save, save_as] = FILE_MENU_ITEMS
        .map(|(id, text, shortcut)| MenuItem::with_id(app, id, text, true, Some(shortcut)));
    Ok([new?, open?, save?, save_as?])
}

fn two_separators(app: &AppHandle) -> tauri::Result<(PredefinedMenuItem<tauri::Wry>, PredefinedMenuItem<tauri::Wry>)> {
    Ok((PredefinedMenuItem::separator(app)?, PredefinedMenuItem::separator(app)?))
}

fn insert_own_file_menu(app: &AppHandle, menu: &Menu<tauri::Wry>, items: &[&dyn IsMenuItem<tauri::Wry>]) -> tauri::Result<()> {
    menu.insert(
        &Submenu::with_items(app, FILE_MENU_TITLE, true, items)?,
        FILE_MENU_POSITION_AFTER_THE_APP_MENU,
    )
}

const FILE_MENU_TITLE: &str = "File";
const FILE_MENU_POSITION_AFTER_THE_APP_MENU: usize = 1;

fn stock_file_menu(menu: &Menu<tauri::Wry>) -> tauri::Result<Option<Submenu<tauri::Wry>>> {
    Ok(menu.items()?.into_iter().find_map(|item| match item {
        MenuItemKind::Submenu(submenu) if submenu.text().is_ok_and(|text| text == FILE_MENU_TITLE) => Some(submenu),
        _ => None,
    }))
}

fn all_but_the_foot_separator<T>(items: &[T]) -> &[T] {
    &items[..items.len() - 1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{demo_session, keys_of, page_json};
    use saw_core::{Command, LiveSetting};

    #[test]
    fn the_pages_words_for_a_saved_or_opened_project_are_the_ones_written_here() {
        assert_eq!(
            keys_of(&page_json(NamedProject {
                project: ProjectView::of(&demo_session()),
                name: String::new(),
            })),
            ["name", "project"]
        );
    }

    #[test]
    fn the_file_menus_items_are_the_ones_the_page_listens_for() {
        assert_eq!(FILE_MENU_CHOSEN, "file-menu");
        assert_eq!(FILE_MENU_ITEMS.map(|(id, _, _)| id), ["new", "open", "save", "saveAs"]);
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

    #[test]
    fn the_file_menus_items_read_and_are_reached_as_on_a_mac() {
        assert_eq!(
            FILE_MENU_ITEMS,
            [
                ("new", "New…", "CmdOrCtrl+N"),
                ("open", "Open…", "CmdOrCtrl+O"),
                ("save", "Save", "CmdOrCtrl+S"),
                ("saveAs", "Save As…", "CmdOrCtrl+Shift+S"),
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
}
