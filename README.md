# SAW: Smart Audio Workshop

SAW is a chat-first music composing app for the Mac. You write music in a piano roll, and Claude works on it with you. Claude reads your song, proposes notes, tracks and changes, and you hear each proposal and decide whether to keep it. Nothing Claude writes lands in your song until you accept it.

It's a desktop app built with [Tauri](https://tauri.app). The interface is React and TypeScript, the music model and audio engine are Rust, and the AI is Claude.

> **Status:** in active development, not released. The parts listed below work today; everything else is still being built.

## What it does

**Write music**
- A piano roll and a drum step grid, with a grid you can set, plus snap, quantise, transpose, nudge, velocity, copy, paste and duplicate.
- Tracks with built-in sounds: synth, lead, pluck, bass, sub bass, electric piano, organ, strings, brass, warm pad, bell, flute, alto, tenor and baritone sax, and a drum kit.
- Clips you can name, move between tracks, copy and paste, and loop by dragging a corner.
- A project key and scale, marked on the piano roll.
- Every edit is undoable, one step at a time.

**Work with Claude**
- Ask in plain words: "write a bassline for bars 1 to 4", "make the hi-hats softer", "loop the drums".
- Claude's changes arrive as a **proposal**. Hear it against the original, pick between variations, then accept, reject, or set it aside and bring it back.
- Each track on a proposal gets a short summary of what changed.
- A live status line and a step list show what Claude is doing on long requests. If a request runs long, it stops with what it finished so far and a **Carry on** button.
- **Talk instead of typing:** press 🎙 Talk or ⇧⌘D, and your words appear in the chat box. Speech recognition runs on your Mac, so your voice is never sent anywhere.

**Play and record**
- Play a MIDI keyboard through the track that's showing, and record takes onto it. A cycle (loop) range can be turned on and off with C.
- **Hum to MIDI:** hum or sing a melody, and SAW turns it into notes, optionally snapped to the key.

**Mix**
- A volume fader, mute and solo on each track, a master volume, and a master limiter.

**Use your own AI app (in development)**
- SAW includes an MCP server. An AI app on the same Mac, such as Claude Desktop, can read your song, propose changes and move the view, while SAW stays open in front of you. It's off until you turn it on, and nothing outside your Mac can reach it.

## What it needs

- **macOS.** SAW uses Apple frameworks for MIDI (CoreMIDI), speech recognition, and storing your key in the Keychain. It's developed on Apple Silicon.
- [Rust](https://rustup.rs) (stable) and [Node.js](https://nodejs.org) with npm.
- The Xcode Command Line Tools: `xcode-select --install`.
- An [Anthropic API key](https://console.anthropic.com) for SAW's built-in chat. SAW asks for it the first time you open the chat and keeps it in your macOS Keychain.

## Getting started

```bash
git clone https://github.com/dillonharless18/saw.git
cd saw
npm ci
npm run tauri dev -- --no-watch
```

The first run compiles the Rust workspace, which takes a few minutes. It also builds SAW's two helper programs beside it, `saw-plugin-helper` (each plugin plays in one) and `saw-mcp-helper` (for AI apps); `npm run tauri build` puts both inside `SAW.app`, the plugin helper as its own app, `SAW Plugin Helper.app`, in `Contents/Helpers`. After that, changes to the interface reload on their own. A change to the Rust code needs a full quit and restart.

This is the dev copy, "SAW Dev": it keeps its own settings, apart from the stable copy's. To build the stable copy, `SAW.app`, which no change in the checkout touches until it is built again, run `scripts/build-stable-saw.sh ~/Applications` from a checkout with nothing uncommitted. If SAW is open, the new build goes in when it quits. At a relay milestone the build goes in only after SAW Check of the same commit passes: `--hold`, then `scripts/build-saw-check.sh` and `scripts/run-saw-check.sh`, then `--passed` (ADR 158).

**Permissions macOS will ask for:**
- **Microphone**, for humming and dictation.
- **Speech Recognition**, for dictation. Dictation also needs macOS Dictation turned on, in System Settings → Keyboard → Dictation.

When you run SAW from a terminal, macOS grants the microphone to the terminal app, so allow it there.

**MIDI keyboards:** a class-compliant USB keyboard is picked up within a second of plugging it in. If it doesn't show up, check that it appears in Audio MIDI Setup → MIDI Studio. On Apple Silicon laptops, macOS may first ask whether to allow the accessory to connect.

## Connecting an AI app (optional)

1. In SAW, choose **Edit ▸ Connect an AI App…** and turn on **Let AI Apps Connect**.
2. On the same page, click **Install in Claude Desktop**, or copy the line for Claude Code, or the snippet for Cursor and other apps.
3. The first time an app wants in, SAW asks you. The page lists the apps you allowed, and Take Back takes one back.

Until you turn the switch on, the app is told SAW can't be reached.

## Development

```bash
npx tsc --noEmit -p .    # typecheck
npx vitest run           # interface tests
cargo nextest run --workspace   # Rust tests (see Checks in the working agreement)
npm run test:all         # everything
```

How work is planned, built, reviewed and merged is in [`docs/agents/working-agreement.md`](docs/agents/working-agreement.md), which [`AGENTS.md`](AGENTS.md) points to.

### Layout

| Path | What it is |
|---|---|
| `ui/` | The interface: React and TypeScript. Includes the piano roll, the chat and the tool definitions Claude is sent. |
| `src-tauri/` | The app shell: Tauri commands, menus, the keychain, MIDI and the microphone, dictation, and the MCP on-switch. |
| `crates/saw-core/` | The music model in pure Rust: projects, tracks, clips, notes, undo, proposals, saving and loading. It has no audio and no Tauri. |
| `crates/saw-engine/` | The real-time audio engine: synths, drums, channel strips, effects, live keys, recording, and hearing a hum. |
| `crates/saw-mcp/` | The MCP server's tools, over the core. |
| `crates/saw-channel/` | The private local socket between the MCP helper and the running app. |
| `docs/adr/` | Architecture decision records: why the code is shaped the way it is. |
| `GLOSSARY.md` | The words the app, its docs and its code use. |

### Design in brief

- **The core is pure.** All music logic lives in `saw-core` as functions over values. The shell around it handles I/O, the engine thread and the window ([ADR 6](docs/adr/0006-the-core-is-pure-rust-with-no-audio-or-tauri.md)).
- **Every edit is a command with an exact inverse**, so undo is always exact ([ADR 1](docs/adr/0001-every-edit-is-a-command-with-an-exact-inverse.md)).
- **A proposal is an overlay until accepted** ([ADR 2](docs/adr/0002-a-proposal-is-an-overlay-until-accepted.md)).
- **The audio thread never locks, allocates or frees** ([ADR 13](docs/adr/0013-the-audio-thread-never-locks-allocates-or-frees.md)).
- **Claude is reached through a provider-neutral seam** ([ADR 33](docs/adr/0033-claude-is-reached-through-a-provider-neutral-seam.md)).

## Licence

No licence yet. All rights reserved.
