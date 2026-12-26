use std::borrow::Cow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, ListToolsResult, PaginatedRequestParams,
    ProtocolVersion, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RunningService, ServerInitializeError};
use rmcp::transport::IntoTransport;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use saw_core::{ControlsChanged, ControlsToSet, OutsideWork, Proposer, Session};
use serde_json::Value;

use crate::answers::{Asked, ControlsAnswered, answering, asking_app, no_plugins_running};
use crate::changing::controls_wanted;
use crate::doorkeeper::{Gate, NoGate};
use crate::editor::{Editor, NoEditor, shown_in_words};
use crate::instructions::INSTRUCTIONS;
use crate::opened::{Asks, Opened, another_project_opened, headed, heading};
use crate::permission::Connection;
use crate::proposing::brought_back_from;
use crate::tools::{Answered, Answers, CHANGE_TRACK, tools};

pub const VERSIONS: [ProtocolVersion; 2] = [ProtocolVersion::V_2025_11_25, ProtocolVersion::V_2026_07_28];

pub trait OpenSession: Send + Sync + 'static {
    fn look<R>(&self, at: impl FnOnce(&Session) -> R) -> Result<R, String>;
    fn change<R, S, P>(&self, edit: impl FnOnce(&mut Session) -> R, seen: impl FnOnce(R, &Session) -> S, publish: impl FnOnce(S) -> P) -> Result<P, String>;
    fn opened(&self) -> Opened;
    fn recording(&self) -> bool;
    fn set_plugin_controls(&self, to_set: &ControlsToSet) -> Result<ControlsChanged, String>;
}

const BROKEN: &str = "SAW hit an internal error earlier and takes no changes until it is restarted. Nothing was changed or proposed. \
Tell the user to quit and reopen SAW.";

impl OpenSession for Mutex<Session> {
    fn look<R>(&self, at: impl FnOnce(&Session) -> R) -> Result<R, String> {
        let session = self.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(at(&session))
    }

    fn change<R, S, P>(&self, edit: impl FnOnce(&mut Session) -> R, seen: impl FnOnce(R, &Session) -> S, publish: impl FnOnce(S) -> P) -> Result<P, String> {
        let mut session = self.lock().map_err(|_| BROKEN.to_string())?;
        let edited = edit(&mut session);
        let seen = seen(edited, &session);
        drop(session);
        Ok(publish(seen))
    }

    fn opened(&self) -> Opened {
        Opened::default()
    }

    fn recording(&self) -> bool {
        false
    }

    fn set_plugin_controls(&self, to_set: &ControlsToSet) -> Result<ControlsChanged, String> {
        no_plugins_running(to_set)
    }
}

impl<T: OpenSession> OpenSession for Arc<T> {
    fn look<R>(&self, at: impl FnOnce(&Session) -> R) -> Result<R, String> {
        self.as_ref().look(at)
    }

    fn change<R, S, P>(&self, edit: impl FnOnce(&mut Session) -> R, seen: impl FnOnce(R, &Session) -> S, publish: impl FnOnce(S) -> P) -> Result<P, String> {
        self.as_ref().change(edit, seen, publish)
    }

    fn opened(&self) -> Opened {
        self.as_ref().opened()
    }

    fn recording(&self) -> bool {
        self.as_ref().recording()
    }

    fn set_plugin_controls(&self, to_set: &ControlsToSet) -> Result<ControlsChanged, String> {
        self.as_ref().set_plugin_controls(to_set)
    }
}

pub struct SawMcp<S, E = NoEditor, G: Gate = NoGate> {
    open: S,
    editor: E,
    visit: Visit<G>,
    last_opened: Mutex<Option<u64>>,
}

struct Visit<G: Gate> {
    gate: G,
    connection: Connection,
}

static NEXT_CONNECTION: AtomicU64 = AtomicU64::new(1);

impl<G: Gate> Visit<G> {
    fn knock(&self, app: &str) -> Result<(), String> {
        self.gate.knock(self.connection, app)
    }
}

impl<G: Gate> Drop for Visit<G> {
    fn drop(&mut self) {
        self.gate.left(self.connection);
    }
}

impl<S: OpenSession> SawMcp<S> {
    pub fn over(open: S) -> Self {
        let visit = Visit { gate: NoGate, connection: NEXT_CONNECTION.fetch_add(1, Ordering::Relaxed) };
        SawMcp { open, editor: NoEditor, visit, last_opened: Mutex::default() }
    }
}

impl<S: OpenSession, E: Editor, G: Gate> SawMcp<S, E, G> {
    pub fn seeing<Seeing: Editor>(self, editor: Seeing) -> SawMcp<S, Seeing, G> {
        SawMcp { open: self.open, editor, visit: self.visit, last_opened: self.last_opened }
    }

    pub fn guarded_by<Guard: Gate>(self, gate: Guard) -> SawMcp<S, E, Guard> {
        let visit = Visit { gate, connection: self.visit.connection };
        SawMcp { open: self.open, editor: self.editor, visit, last_opened: self.last_opened }
    }

    pub async fn answered(&self, tool: &str, fields: &Value, app: String) -> Answered {
        self.visit.knock(&app)?;
        let by = &Proposer::App(app);
        let saw_tool = answering(tool)?;
        let seen = if (saw_tool.sees)(fields) { Some(self.editor.seen().await?) } else { None };
        let heading = heading(self.another_project_opened(), asks(saw_tool.answers))?;
        let mut asked = Asked { tool, fields, by, at: SystemTime::now(), seen: seen.as_ref(), recording: self.open.recording(), controls: None };
        let controls = self.controls_answered(&asked)?;
        asked.controls = controls.as_ref();
        headed(&heading, self.answered_now(saw_tool.answers, &asked).await)
    }

    fn controls_answered(&self, asked: &Asked<'_>) -> Result<Option<ControlsAnswered>, String> {
        if asked.tool != CHANGE_TRACK {
            return Ok(None);
        }
        let Some(wanted) = self.open.look(|session| controls_wanted(session, asked))? else { return Ok(None) };
        let changed = self.open.set_plugin_controls(&wanted.to_set);
        Ok(Some(ControlsAnswered { asked: wanted, changed }))
    }

    async fn answered_now(&self, answers: Answers, asked: &Asked<'_>) -> Answered {
        match answers {
            Answers::Reads(answer) => self.open.look(|session| answer(session, asked))?,
            Answers::Changes(answer) => self.open.change(
                |session| worked_on(session, asked, answer),
                |(answered, work), session| (answered, work.map(|work| (work, self.editor.shown(session)))),
                |(answered, worked)| {
                    if let Some((work, shown)) = worked {
                        self.editor.worked(work, shown);
                    }
                    answered
                },
            )?,
            Answers::Shows(change) => {
                let change = change(asked)?;
                Ok(shown_in_words(&change, &self.editor.show(change.clone()).await?))
            }
        }
    }

    fn another_project_opened(&self) -> Option<String> {
        let opened = self.open.opened();
        let mut last = self.last_opened.lock().unwrap_or_else(PoisonError::into_inner);
        let notice = another_project_opened(*last, &opened);
        *last = Some(opened.number);
        notice
    }
}

fn worked_on(session: &mut Session, asked: &Asked, answer: fn(&mut Session, &Asked) -> Answered) -> (Answered, Option<OutsideWork>) {
    session.act_at(asked.at);
    let mark = session.work_mark();
    let answered = answer(session, asked);
    let work = asked.by.app_name().map(|app| OutsideWork { brought_back_from: brought_back_from(asked, &answered), ..session.outside_work_since(&mark, app) });
    (answered, work)
}

pub fn saw_info() -> ServerConfig {
    ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
        .with_server_info(Implementation::new("saw", env!("CARGO_PKG_VERSION")))
        .with_instructions(INSTRUCTIONS)
}

fn asks(answers: Answers) -> Asks {
    match answers {
        Answers::Reads(_) => Asks::ToRead,
        Answers::Changes(_) | Answers::Shows(_) => Asks::ToChange,
    }
}

fn result_of(answered: Answered) -> CallToolResult {
    match answered {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(refusal) => CallToolResult::error(vec![ContentBlock::text(refusal)]),
    }
}

impl<S: OpenSession, E: Editor, G: Gate> ServerHandler for SawMcp<S, E, G> {
    fn get_info(&self) -> ServerConfig {
        saw_info()
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(VERSIONS.to_vec())
    }

    async fn list_tools(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(&self, request: CallToolRequestParams, context: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        let fields = Value::Object(request.arguments.unwrap_or_default());
        let app = asking_app(context.client_info().map(|app| app.name));
        Ok(result_of(self.answered(&request.name, &fields, app).await).into())
    }
}

pub async fn serve<S, Ed, G, T, E, A>(saw: SawMcp<S, Ed, G>, connection: T) -> Result<RunningService<RoleServer, SawMcp<S, Ed, G>>, Box<ServerInitializeError>>
where
    S: OpenSession,
    Ed: Editor,
    G: Gate,
    T: IntoTransport<RoleServer, E, A>,
    E: std::error::Error + Send + Sync + 'static,
{
    saw.serve(connection).await.map_err(Box::new)
}

#[cfg(test)]
mod tests;
