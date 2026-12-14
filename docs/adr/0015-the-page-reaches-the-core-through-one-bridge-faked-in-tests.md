# 15. The page reaches the core through one bridge, faked in tests

## Context

The page (React and TypeScript under `ui/`) and the core and engine
(Rust, behind the Tauri shell) run in different processes. Every word
the core says, every rule it keeps and every sample the engine plays is
tested in Rust. The page's tests need to drive the whole page, keyboard
and canvas included, without starting the shell or the audio device.

## Decision

- **One interface, `Bridge` in `ui/bridge.ts`, is the page's only way
  to the core and the engine.** No other module imports Tauri. Audio
  never passes through it: the engine plays on its own, and the page
  hears only where the playhead is and whether it is playing.
- **`tauriBridge` holds no logic.** Each method is one `invoke` of a
  shell command or one `listen` to an event. The command names, their
  argument keys, the payload shapes and the event names are the shell's
  contract (the `#[serde(rename_all = "camelCase")]` types of
  `src-tauri/src/lib.rs`, which mirror the core's `ProjectView`,
  `ProposalView`, `NoteRef`, `Command` and `ChatEntry`), and change only
  together with it. The TypeScript names for numbers (`Tick`, `Pitch`,
  `TrackId` and the rest) are plain aliases, so they change no shape.
- **The core answers with the project as it is now.** An edit, an undo,
  a setting or a proposal answers with the whole `ProjectView` (and the
  notes it touched, where there are any), and the page draws that
  rather than working the change out for itself. The page keeps no table of its own
  either: the sounds, the drum kit's pads and the scales come from the
  core.
- **A refusal is a rejected promise carrying the command's error
  string**, in words for the user, or for Claude when Claude asked
  (ADR 0003). The page shows or passes on those words as they are.
- **The UI tests fake the bridge and nothing else.**
  `ui/testing/fakeBridge.ts` is the one fake: it records each call and
  plays the core's part with stand-ins a test can set (`respond…`,
  `refuse…`, `nextProposal` and the like). Everything inside the page
  runs for real. The fake must satisfy `Bridge`, so a new command
  cannot be left out of it.

- **The shell asks the page only through the same bridge.** When an
  outside app needs what only the page knows (mcp-native 07), the shell
  emits `editor-asked` with a number and an ask (`seen`, or `show` with
  a view change), and the page answers with the `answer_editor` command
  under that number: what is selected, the track showing and the ticks
  in view; what it did to the view; or its refusal in its own words.
  The page answers a `show` with the same `changeView` SAW's assistant's
  `set_view` uses. The fake plays the shell with `askEditor`.
  After each change an outside app makes (mcp-native 10), the shell emits
  `outside-work`: the app's name, the proposal it opened or brought back,
  its settings changes with their steps, its mix lines and the project as
  it is now. The page only listens; the fake plays the shell with
  `outsideWrites`, `outsideSets` and `outsideBringsBack`.

## Consequences

- A new command is a method on `Bridge`, a line in `tauriBridge`, a
  command in the shell, and a method in the fake.
- A hand change that makes a step in the history leaves the page
  through one gate, `handStep` in `ui/App.tsx`, built by `askingFirst`
  (`ui/handStep.ts`), which sends it with `sendHandStep`. A new such
  command is also a kind of `HandStep`, a case in `sendHandStep` and one
  in the shell's `hand_step`. `ui/handStep.test.ts` reads the page's
  sources and fails when anything else calls those methods. While a
  proposal is open and asking is on (ADR 10's switch, now in Settings, ADR 53), the gate
  asks the core `wouldSetAside` first, and on a yes asks the user. With
  asking off it sends the step and the core sets the proposal aside.
  When the user keeps the proposal it sends nothing and rejects with
  `KEPT_THE_PROPOSAL`, which is not a refusal: `show` and `showOrSay`
  take it as nothing changed, and a new caller of the gate must too.
- The fake's answers are stand-ins, not the core's rules: where a test
  needs the core's own words or behaviour, the fake copies them, and
  the core's tests are what pin them. `ui/testing/fakeBridge.test.ts`
  pins what the fake itself answers.
- The page may hold back a hand change it can see from the
  `ProjectView` the core would refuse, and say why in its own words:
  a paste that would start a note past the project's end, or an arrow
  nudge that would take a note out of its clip (the clips each track
  lists). Nothing is sent, so nothing changes. The core keeps the rule
  and refuses the change if it comes some other way, and a drag's
  preview stops at the same bound so it never shows a landing the core
  would refuse.
- No page test runs `tauriBridge`. A wrong command name or argument
  key there is caught only when the app runs.
- One drawing is worked out by the page: the clips an open proposal
  would make, drawn dashed in the clip strip (`proposedClips` in
  `ui/pianoRoll/proposedClips.ts`). Clips ticket 25 chose this so the
  proposal view carries no new field. The page takes the gaps inside
  each part's range, narrowed to whole bars as the core's `FillGaps`
  does, and keeps a gap only where the part adds a note. The view
  cannot say which bars a part takes, so the drawing can differ from
  what accept makes (bug 52). The core keeps the rule; the dashes are a
  picture only.
