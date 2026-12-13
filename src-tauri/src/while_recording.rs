use saw_core::tool_input::{refused_unless, refused_while};

use crate::AppState;

pub(crate) fn claude_waits(state: &AppState) -> Result<(), String> {
    refused_while(state.keys.recording().is_some())
}

pub(crate) fn claude_waits_unless(only_mix: bool, state: &AppState) -> Result<(), String> {
    refused_unless(only_mix, state.keys.recording().is_some())
}
