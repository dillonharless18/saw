use saw_core::tool_input::refused_while;

use crate::answers::Asked;

pub(crate) fn waits(asked: &Asked) -> Result<(), String> {
    refused_while(asked.recording)
}

pub(crate) fn waits_unless(only_mix: bool, asked: &Asked) -> Result<(), String> {
    if only_mix { Ok(()) } else { waits(asked) }
}

#[cfg(test)]
mod tests;
