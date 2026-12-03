use std::borrow::Cow;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, ListToolsResult, PaginatedRequestParams,
    ProtocolVersion, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RunningService, ServerInitializeError};
use rmcp::transport::IntoTransport;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use saw_core::{Proposer, Session};
use serde_json::Value;

use crate::answers::{Asked, answering, asking_app};
use crate::editor::{Editor, NoEditor, shown_in_words};
use crate::instructions::INSTRUCTIONS;
use crate::opened::{Asks, Opened, another_project_opened, headed, heading};
use crate::tools::{Answered, Answers, SawTool, tools};

pub const VERSIONS: [ProtocolVersion; 2] = [ProtocolVersion::V_2025_11_25, ProtocolVersion::V_2026_07_28];

pub trait OpenSession: Send + Sync + 'static {
    fn look<R>(&self, at: impl FnOnce(&Session) -> R) -> Result<R, String>;
    fn change<R>(&self, at: impl FnOnce(&mut Session) -> R) -> Result<R, String>;
    fn opened(&self) -> Opened;
}

const BROKEN: &str = "SAW hit an internal error earlier and takes no changes until it is restarted. Nothing was changed or proposed. \
Tell the user to quit and reopen SAW.";

impl OpenSession for Mutex<Session> {
    fn look<R>(&self, at: impl FnOnce(&Session) -> R) -> Result<R, String> {
        let session = self.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(at(&session))
    }

    fn change<R>(&self, at: impl FnOnce(&mut Session) -> R) -> Result<R, String> {
        let mut session = self.lock().map_err(|_| BROKEN.to_string())?;
        Ok(at(&mut session))
    }

    fn opened(&self) -> Opened {
        Opened::default()
    }
}

impl<T: OpenSession> OpenSession for Arc<T> {
    fn look<R>(&self, at: impl FnOnce(&Session) -> R) -> Result<R, String> {
        self.as_ref().look(at)
    }

    fn change<R>(&self, at: impl FnOnce(&mut Session) -> R) -> Result<R, String> {
        self.as_ref().change(at)
    }

    fn opened(&self) -> Opened {
        self.as_ref().opened()
    }
}

pub struct SawMcp<S, E = NoEditor> {
    open: S,
    editor: E,
    last_opened: Mutex<Option<u64>>,
}

impl<S: OpenSession> SawMcp<S> {
    pub fn over(open: S) -> Self {
        SawMcp { open, editor: NoEditor, last_opened: Mutex::default() }
    }
}

impl<S: OpenSession, E: Editor> SawMcp<S, E> {
    pub fn seeing<Seeing: Editor>(self, editor: Seeing) -> SawMcp<S, Seeing> {
        SawMcp { open: self.open, editor, last_opened: self.last_opened }
    }

    async fn answered(&self, tool: &str, fields: &Value, by: &Proposer) -> Answered {
        let saw_tool = answering(tool)?;
        let heading = heading(self.another_project_opened(), asks(saw_tool.answers))?;
        headed(&heading, self.answered_now(saw_tool, Asked { tool, fields, by, at: SystemTime::now(), seen: None }).await)
    }

    async fn answered_now(&self, saw_tool: SawTool, asked: Asked<'_>) -> Answered {
        let seen = if (saw_tool.sees)(asked.fields) { Some(self.editor.seen().await?) } else { None };
        let asked = Asked { seen: seen.as_ref(), ..asked };
        match saw_tool.answers {
            Answers::Reads(answer) => self.open.look(|session| answer(session, &asked))?,
            Answers::Changes(answer) => self.open.change(|session| answer(session, &asked))?,
            Answers::Shows(change) => {
                let change = change(&asked)?;
                Ok(shown_in_words(&self.editor.show(change).await?))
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

impl<S: OpenSession, E: Editor> ServerHandler for SawMcp<S, E> {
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
        let by = asking_app(context.client_info().map(|app| app.name));
        Ok(result_of(self.answered(&request.name, &fields, &by).await).into())
    }
}

pub async fn serve<S, Ed, T, E, A>(saw: SawMcp<S, Ed>, connection: T) -> Result<RunningService<RoleServer, SawMcp<S, Ed>>, Box<ServerInitializeError>>
where
    S: OpenSession,
    Ed: Editor,
    T: IntoTransport<RoleServer, E, A>,
    E: std::error::Error + Send + Sync + 'static,
{
    saw.serve(connection).await.map_err(Box::new)
}
