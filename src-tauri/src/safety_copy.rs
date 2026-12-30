use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use saw_core::storage::{ChatEntry, ChatSummary, ConversationKept, LyricsCard, SafetyCopy, SavedChat, chat_text_to_save, safety_copy_text};
use saw_core::{Project, SavePoint, SetAside};
use saw_disk as disk;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::quit::has_unsaved_work_in;
use crate::where_saved::WhereSaved;
use crate::{AppState, held_through_a_panic, lock};

pub(crate) const PAUSE_BEFORE_COPYING: Duration = Duration::from_secs(3);
const LOOK_EVERY: Duration = Duration::from_secs(1);

const ASK_TITLE: &str = "Use the autosaved version?";
const USE_IT: &str = "Use It";
const DONT_USE: &str = "Don\u{2019}t Use";

#[derive(Default)]
pub(crate) struct SafetyCopies {
    never_saved_place: OnceLock<PathBuf>,
    copying: Mutex<Copying>,
    ended: AtomicBool,
    conversation: Mutex<HeldConversation>,
    brought_back: Mutex<Option<SavedChat>>,
}

#[derive(Default)]
struct Copying {
    watch: Watch,
    kept_at: Option<PathBuf>,
}

#[derive(Clone, Default)]
struct HeldConversation {
    sent: u64,
    entries: Vec<ChatEntry>,
    lyrics: Vec<LyricsCard>,
    summary: Option<ChatSummary>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    opened: u64,
    change: SavePoint,
    conversation: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Watch {
    seen: Option<(Mark, Instant)>,
    copied: Option<Mark>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Due {
    Copy,
    Forget,
    Nothing,
}

pub(crate) fn watched(watch: Watch, mark: Mark, unsaved: bool, now: Instant) -> (Watch, Due) {
    match watch.seen {
        Some((seen, _)) if seen != mark => (Watch { seen: Some((mark, now)), ..watch }, Due::Nothing),
        None => (Watch { seen: Some((mark, now)), ..watch }, Due::Nothing),
        Some(_) if !unsaved => (Watch { copied: None, ..watch }, Due::Forget),
        Some(_) if watch.copied == Some(mark) => (watch, Due::Nothing),
        Some((_, since)) if now.saturating_duration_since(since) >= PAUSE_BEFORE_COPYING => (Watch { copied: Some(mark), ..watch }, Due::Copy),
        Some(_) => (watch, Due::Nothing),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    Ask,
    RemoveAsOlder,
    Nothing,
}

pub(crate) fn offer(copy_written: Option<SystemTime>, saved_written: Option<SystemTime>) -> Offer {
    match (copy_written, saved_written) {
        (None, _) => Offer::Nothing,
        (Some(copy), Some(saved)) if copy <= saved => Offer::RemoveAsOlder,
        (Some(_), _) => Offer::Ask,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum KeptFor {
    Song(String),
    NeverSaved,
}

impl KeptFor {
    pub(crate) fn words(&self) -> String {
        match self {
            KeptFor::Song(name) => format!(
                "SAW did not close normally, and kept a safety copy of \u{201c}{name}\u{201d} with changes you had not saved, and its conversation. {USE_IT} opens the safety copy, marked unsaved. {DONT_USE} opens the song as you last saved it, and removes the safety copy."
            ),
            KeptFor::NeverSaved => format!(
                "SAW did not close normally, and kept a safety copy of a song you had not saved yet, and its conversation. {USE_IT} opens it, marked unsaved. {DONT_USE} removes it."
            ),
        }
    }
}

#[expect(clippy::large_enum_variant, reason = "made once each time a project opens, so boxing the safety copy would only add an allocation")]
pub(crate) enum Opening {
    AsSaved,
    BroughtBack(SafetyCopy),
}

impl SafetyCopies {
    pub(crate) fn keep_never_saved_songs_in(&self, place: PathBuf) {
        let _ = self.never_saved_place.set(place);
    }

    fn never_saved_place(&self) -> Option<&Path> {
        self.never_saved_place.get().map(PathBuf::as_path)
    }
}

fn place_of(where_saved: &WhereSaved, never_saved: Option<&Path>) -> Option<PathBuf> {
    where_saved.folder().or(never_saved).map(Path::to_path_buf)
}

pub(crate) fn hold_conversation(state: &AppState, entries: &[ChatEntry], lyrics: &[LyricsCard], summary: Option<&ChatSummary>) {
    if let Ok(mut held) = lock(&state.safety_copies.conversation, "held conversation") {
        *held = HeldConversation { sent: held.sent + 1, entries: entries.to_vec(), lyrics: lyrics.to_vec(), summary: summary.cloned() };
    }
}

pub(crate) fn conversation_text_now(state: &AppState, set_aside: &[SetAside]) -> Result<String, String> {
    let held = lock(&state.safety_copies.conversation, "held conversation")?.clone();
    chat_text_to_save(&held.entries, &held.lyrics, held.summary.as_ref(), set_aside).map_err(|e| e.to_string())
}

#[cfg(test)]
pub(crate) fn the_brought_back_conversation(state: &AppState) -> &Mutex<Option<SavedChat>> {
    &state.safety_copies.brought_back
}

pub(crate) fn brought_back_conversation(state: &AppState) -> Result<Option<SavedChat>, String> {
    Ok(held_through_a_panic(&state.safety_copies.brought_back).clone())
}

struct Snapshot {
    project: Project,
    set_aside: Vec<SetAside>,
    place: Option<PathBuf>,
    conversation: HeldConversation,
}

fn conversation_sent(state: &AppState) -> Result<u64, String> {
    Ok(lock(&state.safety_copies.conversation, "held conversation")?.sent)
}

fn mark_now(state: &AppState) -> Result<Mark, String> {
    let conversation = conversation_sent(state)?;
    let change = lock(&state.session, "session")?.change_point();
    Ok(Mark { opened: state.opened.load(Ordering::SeqCst), change, conversation })
}

fn snapshot_if_still_at(state: &AppState, mark: Mark) -> Result<Option<Snapshot>, String> {
    let conversation = lock(&state.safety_copies.conversation, "held conversation")?.clone();
    let session = lock(&state.session, "session")?;
    let place = place_of(&*lock(&state.where_saved, "where saved")?, state.safety_copies.never_saved_place());
    let now = Mark { opened: state.opened.load(Ordering::SeqCst), change: session.change_point(), conversation: conversation.sent };
    if now != mark {
        return Ok(None);
    }
    Ok(Some(Snapshot { project: session.project().clone(), set_aside: session.set_aside_to_save(SystemTime::now()), place, conversation }))
}

pub(crate) fn look(state: &AppState, now: Instant) -> Result<(), String> {
    let mut copying = lock(&state.safety_copies.copying, "safety copy")?;
    if state.safety_copies.ended.load(Ordering::SeqCst) {
        return Ok(());
    }
    let unsaved = has_unsaved_work_in(&state.session, &state.where_saved);
    let mark = mark_now(state)?;
    let (watch, due) = watched(copying.watch, mark, unsaved, now);
    copying.watch = watch;
    match due {
        Due::Copy => match snapshot_if_still_at(state, mark)? {
            Some(snapshot) => keep(&mut copying, snapshot),
            None => {
                copying.watch.copied = None;
                Ok(())
            }
        },
        Due::Forget => forget_kept(&mut copying),
        Due::Nothing => Ok(()),
    }
}

fn keep(copying: &mut Copying, snapshot: Snapshot) -> Result<(), String> {
    let Snapshot { project, set_aside, place, conversation: held } = snapshot;
    let Some(place) = place else {
        return Ok(());
    };
    let conversation = ConversationKept { entries: &held.entries, lyrics: &held.lyrics, summary: held.summary.as_ref(), set_aside: &set_aside };
    let written = safety_copy_text(&project, conversation).and_then(|text| disk::keep_safety_copy(&place, &text));
    written.map_err(|error| format!("the safety copy was not written, and is tried again after the next change: {error}"))?;
    copying.kept_at = Some(place);
    Ok(())
}

fn forget_kept(copying: &mut Copying) -> Result<(), String> {
    copying.watch.copied = None;
    let Some(place) = copying.kept_at.take() else {
        return Ok(());
    };
    disk::forget_safety_copy(&place).map_err(|error| format!("the safety copy in {} was not removed: {error}", place.display()))
}

fn tell_if_failed(result: Result<(), String>) {
    if let Err(words) = result {
        eprintln!("{words}");
    }
}

pub(crate) fn forget_after_saving(state: &AppState) {
    tell_if_failed(lock(&state.safety_copies.copying, "safety copy").and_then(|mut copying| forget_kept(&mut copying)));
}

pub(crate) fn end(state: &AppState) {
    state.safety_copies.ended.store(true, Ordering::SeqCst);
    match state.safety_copies.copying.try_lock() {
        Ok(mut copying) => tell_if_failed(forget_kept(&mut copying)),
        Err(_) => eprintln!("SAW quit while a song was opening, so its safety copy is left to be offered next time"),
    }
}

pub(crate) fn leaving<T, E: From<String>>(state: &AppState, open: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    let mut copying = lock(&state.safety_copies.copying, "safety copy")?;
    tell_if_failed(forget_kept(&mut copying));
    let brought_back = std::mem::take(&mut *held_through_a_panic(&state.safety_copies.brought_back));
    let held = std::mem::take(&mut *lock(&state.safety_copies.conversation, "held conversation")?);
    let opened = open().inspect_err(|_| {
        *held_through_a_panic(&state.safety_copies.brought_back) = brought_back;
        if let Ok(mut kept) = lock(&state.safety_copies.conversation, "held conversation") {
            *kept = held;
        }
    })?;
    copying.watch = Watch::default();
    if held_through_a_panic(&state.safety_copies.brought_back).is_some() {
        copying.kept_at = place_of(&held_through_a_panic(&state.where_saved), state.safety_copies.never_saved_place());
    }
    Ok(opened)
}

pub(crate) fn hold_brought_back(state: &AppState, chat: SavedChat) {
    hold_conversation(state, &chat.entries, &chat.lyrics, chat.summary.as_ref());
    *held_through_a_panic(&state.safety_copies.brought_back) = Some(chat);
}

fn forget_at(place: &Path) {
    if let Err(error) = disk::forget_safety_copy(place) {
        eprintln!("the safety copy in {} was not removed: {error}", place.display());
    }
}

fn chosen_at(place: &Path, saved_written: Option<SystemTime>, kept_for: KeptFor, ask: impl FnOnce(&KeptFor) -> bool) -> Option<SafetyCopy> {
    match offer(disk::safety_copy_written(place), saved_written) {
        Offer::Nothing => None,
        Offer::RemoveAsOlder => {
            forget_at(place);
            None
        }
        Offer::Ask => match disk::open_safety_copy(place) {
            Ok(copy) if ask(&kept_for) => Some(copy),
            Ok(_) => {
                forget_at(place);
                None
            }
            Err(error) => {
                eprintln!("the safety copy in {} could not be read, so it was removed: {error}", place.display());
                forget_at(place);
                None
            }
        },
    }
}

pub(crate) fn chosen_on_open(folder: &Path, ask: impl FnOnce(&KeptFor) -> bool) -> Opening {
    let kept_for = KeptFor::Song(saw_core::storage::project_name(folder));
    match chosen_at(folder, disk::project_written(folder), kept_for, ask) {
        Some(copy) => Opening::BroughtBack(copy),
        None => Opening::AsSaved,
    }
}

pub(crate) fn never_saved_chosen_at_launch(state: &AppState, ask: impl FnOnce(&KeptFor) -> bool) -> Option<SafetyCopy> {
    chosen_at(state.safety_copies.never_saved_place()?, None, KeptFor::NeverSaved, ask)
}

pub(crate) fn asked_with_an_alert(app: &AppHandle) -> impl FnOnce(&KeptFor) -> bool + '_ {
    move |kept_for| {
        app.dialog()
            .message(kept_for.words())
            .title(ASK_TITLE)
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(USE_IT.to_string(), DONT_USE.to_string()))
            .blocking_show()
    }
}

pub(crate) fn start_as_kept(app: &AppHandle) {
    if let Some(config) = crate::files::config_folder(app) {
        app.state::<AppState>().safety_copies.keep_never_saved_songs_in(config);
    }
    start_watching(app);
}

pub(crate) fn on_run_event(app: &AppHandle, event: tauri::RunEvent) {
    if let tauri::RunEvent::Exit = event {
        end(&app.state::<AppState>());
    }
}

fn start_watching(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(LOOK_EVERY);
            tell_if_failed(look(&app.state::<AppState>(), Instant::now()));
        }
    });
}

#[cfg(test)]
mod tests;
