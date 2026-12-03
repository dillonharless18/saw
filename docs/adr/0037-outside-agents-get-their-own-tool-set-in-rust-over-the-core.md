# 37. Outside agents get their own tool set, in Rust over the core

## Context

SAW is becoming an MCP server, so that an AI app the user already uses
can compose in the project open in SAW. SAW's assistant already has
tools, in `ui/model/tools.ts`, with guidance in `ui/chat/systemPrompt.ts`
and a context block sent with each message (`ui/chat/questionContext.ts`).
Those tools live in the page, are bound by the strict-tool limits of one
model API (ADR 31), and assume one chat turn per proposal. An outside
app brings its own model, may speak either of two MCP versions
(2025-11-25 with an `initialize` handshake, 2026-07-28 with none), and
reaches SAW through a connection that is not settled yet: a helper over
a local socket first, maybe a web address for a hosted SAW later.

## Decision

- **Outside agents get a separate tool set, designed for agents.** It
  is not a copy of SAW's assistant's tools: it starts with
  `project_overview` (standing in for the context block),
  `read_bars` and `list_proposals`, and is not bound by the strict-tool
  budget, which stays on SAW's own tools.
- **It lives in Rust, in the `saw-mcp` crate, over `saw-core`,** and
  knows nothing of Tauri, the window or the connection. What a tool
  answers is a pure function of the open `Session`, who asks and what
  they sent (`answers.rs`); the server instructions and tool list are
  values. The shell around them (`server.rs`) is an `rmcp`
  `ServerHandler`.
- **The rules are the core's, shared with SAW's assistant.** Requests
  are checked by `saw_core::tool_input` (the checks moved there in
  mcp-native 02), the music is read and written as note lines (ADR 12),
  and a refusal is worded for the model (ADR 3), coming back as a tool
  result marked as an error so the model reads it.
- **The connection is a swappable piece.** `saw_mcp::serve` runs the
  server over any `rmcp` transport; the host lends the open session
  through the `OpenSession` seam, whose `look` takes a closure, so the
  server never holds the shell's lock across a wait (ADR 9). The desktop
  shell will host it behind a helper on a local socket; tests drive it
  with a scripted fake app over an in-memory pipe.
- **It speaks MCP 2026-07-28 and 2025-11-25,** both through `rmcp`.
  The asking app's announced name (`clientInfo`) words what it is told
  ("a change you proposed" against "the app "Zed" proposed"); it is a
  label, never a permission.
- **Proposing tools change only what is proposed** (mcp-native 05):
  `write_notes`, `copy_bars`, `transform_notes`, `finish_proposal`,
  `bring_back` and `last_proposal`, through `saw_core::OutsideAgent`, so
  an app's calls join one proposal until it finishes it. None accepts or
  rejects. Each tool is one entry of a table (`tools.rs`) holding the
  tool and its answer, which either reads the session (`look`) or
  changes it (`OpenSession::change`, a closure on `&mut Session`, again
  never held across a wait).
- **Settings, track, clip and mix tools change the project at once**
  (mcp-native 06): `set_project`, `change_track`, `change_clip` and
  `mix_track`, as SAW's assistant's do (plan decision 9). They go
  through `OutsideAgent`, which calls the session's own methods, so an
  open proposal is kept or set aside exactly as for SAW's assistant, a
  change is one undo step (a mix change, as for the assistant, is none),
  and each records an `AppChange` naming the app, read by
  `Session::app_changes` for the card that shows it in SAW's window.
  Only `change_track` and `change_clip` are marked destructive, since
  they can delete a track or a clip with its notes.
- **What the user sees is asked of the page** (mcp-native 07). The
  selection, the track showing and the bars in view live only in the
  page, so the server asks an `Editor` seam: `seen` for them, `show` to
  change the view with the same change SAW's assistant's `set_view`
  makes, checked by `tool_input::set_view`. A tool says whether it needs
  the page (`sees`), and the server asks the page before it takes the
  session, so no lock is held while the page answers (ADR 9).
  `selection_and_view` words the selection with the core
  (`Project::selection_in_words`), `transform_notes` with target
  "selection" transforms the notes seen, and `set_view` changes the
  view. With no window (`NoEditor`) each says so in words for the model.
  The shell's `PageEditor` is the seam over the bridge (ADR 15).
- **Reads page by bars.** A result holds at most 40,000 characters,
  under the smallest cap the apps put on one result; a longer read stops
  after the last whole bar that fits and says where to read on from.

## Consequences

- Guidance for outside agents is written twice in spirit: condensed in
  the server instructions (at most 4,096 characters, which one app cuts
  at) and the tool descriptions, apart from SAW's assistant's system
  prompt. Neither names a model or a company.
- The selection and the view reach an outside agent only while SAW's
  window answers; an agent working with no window (plan use (b)) is
  told it cannot see them and names notes by their bars instead.
- A bar holding more notes than one result can carry is refused, not
  cut mid-bar.
