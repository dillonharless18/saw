# 195. SAW Check lets the real Claude in for the 20 requests

## Context

api-cost ticket 22. The 20 requests that check Claude (`local_documentation/api-cost/20-requests-to-check-claude.md`)
took the user about 30 minutes a round by hand, and must be run before and after
changes to what SAW sends (api-cost 16), and on other models. The run must send
exactly what SAW's own chat sends: the same system prompt, tools, project
context, caching and history. The user's API key must never be shown, written or
put on a command line. SAW Check (ADRs 152, 154) already runs SAW's own page on
the real Rust core, out of the way, with a scripted Claude.

Driving the page and the core without a window was weighed and set aside: it
needs a browser host for the page and a Rust binding for the core that nothing
has today, and would be a second copy of how the two meet.

## Decision

- **The `requests` script.** `--check-script requests` plays the 20 requests
  (`ui/check/requests.ts`) on the models and effort of `<folder>/requests-plan.json`,
  which `scripts/run-claude-requests.sh` writes.
- **SAW's own provider, watched.** The page asks Claude through
  `claudeAskingAsKept`, unchanged, wrapped in a recorder that only notes each call
  (tool calls, answer, tool results sent back, tokens by kind, dollars by SAW's
  own price list) and sends nothing once the run's limit is spent.
- **The key through a pipe.** The runner asks for the key without showing it,
  makes a named pipe `<folder>/key` (mode 600), writes the key into it from the
  shell (a builtin, so on no command line) and removes it when SAW Check ends.
  `check_key` reads the pipe once and holds the key in memory for the run.
  Without the pipe there is no key, and the scripted Claude answers.
- **One request, one page.** Each request runs on a fresh page: the page reloads,
  and the start song is opened where SAW reopens the last song at launch, so the
  chat, the cards and the undo history start empty as in a freshly started SAW.
  Cards are accepted with their Accept button. The song after each request is
  saved and pictured.
- **What it keeps.** One file per request, model, effort and build in
  `<folder>/kept/`, written after each call, so a run that is stopped keeps what
  it finished, and the next run in the same folder goes on from there, counting
  what the broken-off request had spent. Results name the build's commit, so runs
  on two builds lie side by side in `report.html`.
- **No panels.** While the requests run, every tool that would open a macOS panel
  is refused, and Claude is told so; request 9, which needs one, is left for the
  user.

## Consequences

- The machine judges what it can (the right track changed and no other, notes in
  key and in range, the words in order, nothing changed when nothing should); the
  music itself is left to the user ("listen to this one").
- Real plugins are not loaded: Apple's DLS synth stands in on the Chords
  (request 10). No sound plays; the user opens the songs to listen.
- The first real run is the user's: no test calls the API.
- The stable and dev copies hold none of it: the page's part is in `ui/check/`,
  reached only in Vite's check mode, and the commands are in the `check-copy`
  feature.
