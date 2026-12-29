# 152. SAW Check: a third copy, built with a check-only feature

## Context

Stable copy ticket 03, from spike 02. An agent is to check each milestone's
build unattended. A copy that does that must not read the user's keychain
(bug 488's box), make sound, open or save the user's songs in `~/Music/SAW`,
load their plugins, come to the front, or claim SAW's files with macOS. And
the stable and dev copies must carry none of what makes that so.

## Decision

- **"SAW Check", `com.saw.app.check`.** `src-tauri/tauri.check.conf.json` is
  merged in by the Tauri CLI, as the dev copy's is (ADR 124):
  `tauri build --config src-tauri/tauri.check.conf.json --bundles app`. It
  turns on the `saw` crate's `check-copy` feature (`build.features`) and builds
  the page in Vite's `check` mode (`npm run build -- --mode check`).
- **The identifier and the feature go together.** `build.rs` refuses the check
  identifier without the feature, and the feature under any other identifier.
- **Left out, not skipped.** With the feature: the keychain module and its two
  commands are not compiled; the engine runs on a silent clock
  (`saw_engine::start_silent_clock`, a thread that runs the processor in real
  time into a buffer no device plays) and `start_default_output` is not
  called; the plugin list is Apple's own Audio Units (`apples_own`, maker
  `appl`, Info.plists read from `/System/Library/Components` only); the songs
  folder is the one given. Without the feature none of `src-tauri/src/check_copy`
  is compiled, and the page's `ui/check/` is reached only behind
  `import.meta.env.MODE === "check"`, which Vite folds to false.
- **A folder given at launch, or no start.** `--check-folder <absolute dir>`:
  songs go in `<dir>/songs`, pictures in `<dir>/pictures`, and SAW's own app
  data (settings, layouts, preferences, lenses, learned stresses, summaries)
  in `<dir>/app-data`, so no run starts from another's (bug 689). Without it,
  SAW Check prints why and exits with 2 before opening anything.
- **Out of the way.** Accessory activation policy, no activation at launch,
  a window that is not focused, sits below normal windows and has an
  incognito web view.
- **The page.** A key that is a stand-in (the keychain is never asked), a
  scripted Claude, and a launch run: once the chat box is drawn, picture the
  window (`check_keep_picture`) and quit (`check_done`, the normal exit).
  Ticket 04's script player takes the launch run's place.

## Consequences

- Shown on the built binaries (2026-12-25): the stable release and dev
  binaries contain none of the check-only strings; the check binary has no
  keychain symbol or key name and no sound-output thread.
- Proved once: the window, never brought forward, draws and is pictured.
- macOS and WebKit still make `~/Library/WebKit/com.saw.app.check` and
  `~/Library/Preferences/com.saw.app.check.plist` (bug 608).
- No crackle-type bug (129) can be caught: nothing is played.
- The silent clock publishes no "when heard" moment, so the playhead the page
  draws while playing is not checked against what a device would play.
- Its release build shares `target/release` with the stable build, so each
  rebuilds the `saw` crate and Tauri's config-dependent crates after the other.
