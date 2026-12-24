use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use saw_core::tool_input::ViewChangeAsked;
use saw_core::{ClipId, OutsideWork, Session, SteppedChange, TrackId};
use saw_mcp::{Editor, LinesDone, Seen, Selected};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::tools::SelectedDto;
use crate::{AppState, ProjectView, refs};

pub(crate) const EDITOR_ASKED: &str = "editor-asked";
pub(crate) const OUTSIDE_WORK: &str = "outside-work";
const LONGEST_WAIT: Duration = Duration::from_secs(5);

pub(crate) const NO_ANSWER: &str = "SAW's window did not answer, so what the user sees could not be read or changed. \
Nothing was changed or proposed. Try once more; if it fails again, tell the user SAW's window may be closed or busy.";

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
#[expect(clippy::large_enum_variant, reason = "made once per ask and dropped once answered, so boxing the large variant would only add an allocation")]
pub(crate) enum EditorAsk {
    Seen,
    Show { change: ViewChangeAsked },
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct EditorAsked {
    id: u64,
    ask: EditorAsk,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TicksDto {
    start_tick: u64,
    end_tick: u64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum EditorAnswer {
    Seen { selected: SelectedDto, showing: Option<u32>, in_view: Option<TicksDto> },
    Shown { done: Vec<String> },
    Refused { words: String },
}

#[derive(Default)]
pub(crate) struct EditorRoute {
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, Sender<EditorAnswer>>>,
}

impl EditorRoute {
    pub(crate) fn asked(&self, ask: EditorAsk, tell: impl FnOnce(&EditorAsked) -> Result<(), String>, wait: Duration) -> Result<EditorAnswer, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let answered = self.waiting_for(id);
        let waited = tell(&EditorAsked { id, ask }).and_then(|()| answered.recv_timeout(wait).map_err(|_| NO_ANSWER.to_string()));
        self.waiting().remove(&id);
        waited
    }

    pub(crate) fn answer(&self, id: u64, answer: EditorAnswer) {
        let waiter = self.waiting().remove(&id);
        if let Some(waiter) = waiter {
            let _ = waiter.send(answer);
        }
    }

    fn waiting_for(&self, id: u64) -> Receiver<EditorAnswer> {
        let (answers, answered) = channel();
        self.waiting().insert(id, answers);
        answered
    }

    fn waiting(&self) -> MutexGuard<'_, HashMap<u64, Sender<EditorAnswer>>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

const NOT_WHAT_WAS_ASKED: &str = "SAW's window answered something other than what was asked. Nothing was changed or \
proposed. Try once more.";

fn selected_of(selected: SelectedDto) -> Selected {
    match selected {
        SelectedDto::Notes(notes) => Selected::Notes(refs(notes)),
        SelectedDto::Clip(clip) => Selected::Clip(ClipId(clip)),
    }
}

pub(crate) fn seen_of(answer: EditorAnswer) -> Result<Seen, String> {
    match answer {
        EditorAnswer::Seen { selected, showing, in_view } => Ok(Seen {
            selected: selected_of(selected),
            showing: showing.map(TrackId),
            in_view: in_view.map(|ticks| ticks.start_tick..ticks.end_tick),
        }),
        EditorAnswer::Refused { words } => Err(words),
        EditorAnswer::Shown { .. } => Err(NOT_WHAT_WAS_ASKED.to_string()),
    }
}

pub(crate) fn shown_of(answer: EditorAnswer) -> Result<LinesDone, String> {
    match answer {
        EditorAnswer::Shown { done } => Ok(done),
        EditorAnswer::Refused { words } => Err(words),
        EditorAnswer::Seen { .. } => Err(NOT_WHAT_WAS_ASKED.to_string()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SteppedView {
    step: u64,
    changes: Vec<String>,
}

impl From<SteppedChange> for SteppedView {
    fn from(SteppedChange { step, changes }: SteppedChange) -> Self {
        SteppedView { step, changes }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutsideWorkView {
    app: String,
    proposal: Option<u32>,
    brought_back_from: Option<u32>,
    settings: Vec<SteppedView>,
    mixed: Vec<String>,
    project: ProjectView,
}

impl OutsideWorkView {
    pub(crate) fn of(OutsideWork { app, proposal, brought_back_from, settings, mixed }: OutsideWork, project: ProjectView) -> Self {
        let settings = settings.into_iter().map(SteppedView::from).collect();
        OutsideWorkView { app, proposal, brought_back_from, settings, mixed, project }
    }
}

#[tauri::command]
pub(crate) fn answer_editor(state: tauri::State<'_, AppState>, id: u64, answer: EditorAnswer) {
    state.editor.answer(id, answer);
}

pub(crate) struct PageEditor {
    route: Arc<EditorRoute>,
    app: AppHandle,
}

impl PageEditor {
    pub(crate) fn of(app: &AppHandle) -> PageEditor {
        PageEditor { route: Arc::clone(&app.state::<AppState>().editor), app: app.clone() }
    }

    fn ask(&self, ask: EditorAsk) -> impl Future<Output = Result<EditorAnswer, String>> + Send + use<> {
        let (route, app) = (Arc::clone(&self.route), self.app.clone());
        let tell = move |asked: &EditorAsked| app.emit(EDITOR_ASKED, asked).map_err(|_| NO_ANSWER.to_string());
        let waiting = tauri::async_runtime::spawn_blocking(move || route.asked(ask, tell, LONGEST_WAIT));
        async move { waiting.await.map_err(|_| NO_ANSWER.to_string())? }
    }
}

impl Editor for PageEditor {
    fn seen(&self) -> impl Future<Output = Result<Seen, String>> + Send {
        let asking = self.ask(EditorAsk::Seen);
        async move { seen_of(asking.await?) }
    }

    fn show(&self, change: ViewChangeAsked) -> impl Future<Output = Result<LinesDone, String>> + Send {
        let asking = self.ask(EditorAsk::Show { change });
        async move { shown_of(asking.await?) }
    }

    type Shown = ProjectView;

    fn shown(&self, session: &Session) -> ProjectView {
        ProjectView::of(session)
    }

    fn worked(&self, work: OutsideWork, shown: ProjectView) {
        if let Err(error) = self.app.emit(OUTSIDE_WORK, &OutsideWorkView::of(work, shown)) {
            eprintln!("warning: SAW's window was not shown an outside app's work: {error}");
        }
    }
}

#[cfg(test)]
mod tests;
