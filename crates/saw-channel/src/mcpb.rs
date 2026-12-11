use std::path::{Path, PathBuf};

use serde_json::{Value, json};

mod zip;

pub const MCPB: &str = "SAW.mcpb";
const MANIFEST: &str = "manifest.json";
const LAUNCHER: &str = "server/saw-mcp-helper";
const EXECUTABLE: u32 = 0o100_755;
const READABLE: u32 = 0o100_644;

pub fn mcpb_in(folder: &Path) -> PathBuf {
    folder.join(MCPB)
}

pub fn bundle(helper_link: &Path) -> Vec<u8> {
    let manifest = serde_json::to_string_pretty(&manifest()).unwrap_or_default();
    zip::stored(&[
        zip::Member { name: MANIFEST, mode: READABLE, bytes: manifest.as_bytes() },
        zip::Member { name: LAUNCHER, mode: EXECUTABLE, bytes: launcher(helper_link).as_bytes() },
    ])
}

fn manifest() -> Value {
    json!({
        "manifest_version": "0.3",
        "name": "saw",
        "display_name": "SAW",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Compose in the project open in SAW, the Smart Audio Workshop. Note changes come to SAW as proposals to accept.",
        "author": { "name": "SAW" },
        "server": {
            "type": "binary",
            "entry_point": LAUNCHER,
            "mcp_config": { "command": "/bin/sh", "args": [format!("${{__dirname}}/{LAUNCHER}")], "env": {} },
        },
        "compatibility": { "platforms": ["darwin"] },
    })
}

fn launcher(helper_link: &Path) -> String {
    format!("#!/bin/sh\nexec {} \"$@\"\n", shell_quoted(&helper_link.to_string_lossy()))
}

fn shell_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
use zip::crc_32;

#[cfg(test)]
mod tests;
