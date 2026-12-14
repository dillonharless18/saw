use std::borrow::Cow;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult, PaginatedRequestParams, ProtocolVersion, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use saw_mcp::{VERSIONS, saw_info, tools};

pub const UNREACHABLE: &str = "SAW cannot be reached: either SAW is not open, or \"Let AI Apps Connect\" is off in \
SAW \u{25b8} Settings\u{2026} \u{25b8} AI Apps. Nothing was read or changed. Ask the user to open SAW and turn on Let AI Apps \
Connect there, then try again.";

pub struct Unreachable;

impl ServerHandler for Unreachable {
    fn get_info(&self) -> ServerConfig {
        saw_info()
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(VERSIONS.to_vec())
    }

    async fn list_tools(&self, _: Option<PaginatedRequestParams>, _: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(&self, _: CallToolRequestParams, _: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        Ok(CallToolResult::error(vec![ContentBlock::text(UNREACHABLE)]).into())
    }
}
