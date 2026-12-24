# 124. Two copies of SAW: a stable build, and a dev copy under its own identifier

## Context

Stable copy ticket 01. The user tests in the one development copy, and every
merge reloads or restarts it. They want a copy that only changes when they
choose, as with test and release environments.

Everything SAW keeps follows its identifier, `com.saw.app` (Tauri's
`app_config_dir`), except two things: the channel to outside apps, whose
folder `saw-channel` named itself, and the keychain item, whose name is
written in the code (`KEYCHAIN_SERVICE`).

## Decision

- **The stable copy** is a release `SAW.app`, built by
  `scripts/build-stable-saw.sh <folder>` from the checkout the script is in,
  at its HEAD, and put in the folder given (`~/Applications`). It keeps
  `com.saw.app`. The commit reaches About SAW through `VITE_SAW_COMMIT`. It is
  built with no signing identity.
- **The script never touches a running SAW.** It copies the build into
  `<folder>/.saw-stable/` first and swaps it in only when nothing runs from
  `<folder>/SAW.app`'s main program. If SAW is open, a waiter (the same script,
  `--swap-when-quit`) swaps it in after SAW quits, and every later run swaps a
  waiting build in first. It replaces only a `SAW.app` it put there itself:
  identifier `com.saw.app`, and the folder's inode as it noted. A failed build
  changes nothing; the same commit is not built twice.
- **The dev copy** is `tauri dev` with `src-tauri/tauri.dev.conf.json` merged
  in: "SAW Dev", `com.saw.app.dev`. `npm run tauri` runs `scripts/tauri.sh`,
  which adds that config to `dev` only.
- **The channel to outside apps follows the identifier.** `build.rs` works
  out the identifier and product name the build is for, from
  `tauri.conf.json` and `TAURI_CONFIG` (the Tauri CLI's `--config`), and gives
  them to the app and to `saw-mcp-helper` at compile time. So each copy has
  its own socket, helper link and `SAW.mcpb`, and its extension in Claude
  Desktop is named for it ("SAW", "SAW Dev").
- **The keychain item stays shared**: both copies read the one saved key.

## Consequences

- The dev copy starts with empty settings. The user's stay with the stable
  copy.
- macOS asks for the keychain once per build of the stable copy, and once per
  Rust rebuild of the dev copy, because each build is signed ad hoc. Asking
  once ever needs a fixed signing identity (not decided).
- A song saved by a newer copy may not open in an older one, so real songs
  belong in the stable copy.
- The plugin helpers needed nothing: their shared memory is named for the
  process that made it.
