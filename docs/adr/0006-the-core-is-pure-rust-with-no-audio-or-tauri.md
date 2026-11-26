# 6. The core is pure Rust, with no audio or Tauri

## Context

SAW's project model, its commands and undo history, and the proposals the
AI makes are the rules of the app. They change often and are test-driven.
Audio output and the desktop shell are slow to start and hard to test.

## Decision

`crates/saw-core` holds the authoritative project model, the command API,
the undo history and proposals, and nothing else. It has no audio code and
no Tauri code. `crates/saw-engine` plays a project, and `src-tauri` is the
shell that joins the page to the core and the engine.

## Consequences

- The core's tests are plain `cargo test` runs with no device or window,
  so they stay fast.
- Anything the core needs from audio or the shell, such as a sample rate,
  is passed in as a value.
