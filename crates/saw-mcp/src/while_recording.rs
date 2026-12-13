use saw_core::tool_input::{refused_unless, refused_while};

use crate::answers::Asked;

pub(crate) fn waits(asked: &Asked) -> Result<(), String> {
    refused_while(asked.recording)
}

pub(crate) fn waits_unless(only_mix: bool, asked: &Asked) -> Result<(), String> {
    refused_unless(only_mix, asked.recording)
}

#[cfg(test)]
mod tests;
