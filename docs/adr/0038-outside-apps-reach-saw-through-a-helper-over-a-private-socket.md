# 38. Outside apps reach SAW through a helper over a private socket

## Context

An outside app (Claude Desktop, Cursor and the like) starts an MCP
server as a program and speaks MCP over its stdin and stdout. SAW is a
window the user already has open, holding the project in memory, so
the server must run inside SAW. The plan rules out a web address for now:
a page in a browser could reach one. The app may start before SAW, keep
running after SAW quits, or meet SAW with its server switched off, and
the model should be told which, in words, rather than see a broken tool.

## Decision

- **A tiny helper, `saw-mcp-helper`, is the program the outside app
  starts.** It is a `src/bin` binary of the app's package. A bin is not
  bundled by Tauri on its own, and `tauri dev`'s `cargo run` builds only
  SAW (bugs 87). So `tauri.conf.json`'s `build.runner`,
  `src-tauri/cargo-with-helpers.sh`, builds all the package's bins
  before `cargo run`; `tauri build` already passes `--bins`; and
  `bundle.macOS.files` copies the release build into `Contents/MacOS`
  beside SAW. Not `beforeDevCommand`, whose build would race Tauri's wait
  for the dev server on a cold build. Not `externalBin`, whose build
  script demands the sidecar before the package that builds it. A
  `tauri build --debug` or `--target` would copy the wrong helpers.
  Its code is the `saw-channel` crate, which knows nothing of Tauri.
- **The channel is a Unix socket, `mcp.sock`, in SAW's own folder**
  (`~/Library/Application Support/com.saw.app` on macOS), readable and
  writable by the owner alone. Both ends work out the folder from the
  home folder alone, so they agree without being told. Nothing in SAW
  listens on a network address, and a test scans the sources for it.
- **The helper relays lines unchanged.** Behind it is SAW's server when
  the socket answers, or else a stand-in server in the helper with SAW's
  info and tools, whose every tool call answers that SAW is not open or
  its switch is off. The helper tries SAW again on each message while
  the stand-in is behind it. Whenever what is behind changes, it replays
  the app's handshake (`initialize`, then `initialized`, under its own
  id, the answer dropped), so a server met mid-session is ready, and it
  answers each request left waiting: as lost (done or not, unknown) when
  SAW went away, as unreachable when the stand-in held it. The helper's
  core (`relay`) is pure; its shell does the I/O.
- **The on-switch is SAW's listening.** "Let AI Apps Connect", a switch
  on the Connect an AI App page (Edit ▸ Connect an AI App…, mcp-native
  11; superseded by ADR 53: the page is now Settings' AI Apps pane) kept in `settings.json`, starts off (plan
  decision 13). On, SAW binds the socket and serves each connection with
  its own `SawMcp` over the open project. Off, SAW drops the listener,
  every live connection with it, and removes the socket file. A socket
  file left by a crash is cleared; one that answers belongs to another
  copy of SAW and is left alone.
- **The helper's path survives moving and updating the app** through a
  link, `saw-mcp-helper` in the same folder, that SAW points at the
  helper beside itself at every launch. An update in place keeps the
  path; a move is followed at the next launch. Outside apps are given
  the link's path: the Connect page shows it in a line for Claude Code
  and a snippet for other apps, and installs a Claude Desktop extension
  (`SAW.mcpb`, written into the same folder when asked) whose launcher
  script runs the link. The extension carries no copy of the helper, so
  SAW's updates reach Claude Desktop without reinstalling it.
- **The agent follows the open project** (plan decision 6, provisional).
  The shell numbers each project it opens; each connection remembers the
  number it last answered under. After a change, a read starts with a
  line naming the project now open, and a change is refused once with
  that line, so nothing meant for the earlier project lands in this one.

- **The user lets each app in** (plan decisions 14 to 16, mcp-native 09).
  The switch lets apps reach SAW; the first tool call of an app SAW has
  not been allowed to let in asks the user, by the name the app
  announces. That name is a label, not proof of who the app is: the
  switch and the user's yes are the lock. The tool list and the
  instructions stay open, since they carry nothing of the project. The
  apps allowed are kept in `settings.json` and listed on the Connect
  page, where Take Back takes an app's permission back.

## Consequences

- Windows is not built. `tokio` has named pipes
  (`tokio::net::windows::named_pipe`), so a Windows channel swaps the
  socket for a pipe in `saw-channel` and leaves the rest alone. A web
  address for a hosted SAW would be one more channel the same way.
- Until SAW has been launched once from where it now lives, the link may
  point at an old place, and the outside app cannot start the helper. A
  copy of SAW run from where macOS translocates a downloaded app points
  the link at a temporary place, until it is moved to Applications and
  run from there.
- The stand-in lists SAW's tools, so a model told SAW is closed still
  knows what it could do once the user opens it.
