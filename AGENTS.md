# SAW — Smart Audio Workshop

A chat-first composing tool: a Tauri desktop app with a React/TypeScript UI and a Rust audio engine.

## Working agreement

How every change here is planned, built, checked, reported and merged, and which decisions are the user's: `docs/agents/working-agreement.md`. Read it before starting any work.

## Agent skills

### Issue tracker

Local markdown under `local_documentation/<feature>/` (gitignored, never committed). See `docs/agents/issue-tracker.md`.

### Triage labels

The five default roles, stored as a `Status:` line in each ticket. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

### Seeing the UI

To look at SAW's screens without the user or the app, run the browser preview with a stand-in engine. See `docs/agents/browser-preview.md`.
