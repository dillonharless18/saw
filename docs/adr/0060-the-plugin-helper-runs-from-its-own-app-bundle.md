# 60. The plugin helper runs from its own app bundle

## Context

Bug 121 found that macOS keeps a bare helper executable Prohibited from
having an app: the `LSUIElement` in the Info.plist linked into the program is
ignored, and for up to about 400 ms after launch LaunchServices pushes
Prohibited over the helper's own Accessory setting. A plugin that needs a
launched app could be refused when many helpers started at once, as when a
project with many plugin tracks opens. The same program inside an `.app`
bundle, with the same Info.plist, never flipped (bug 121, findings 3 to 5;
ticket 122 measured 6,057 flips in 960 bare helpers and none in 960 bundled).

## Decision

- The plugin helper always runs as
  `SAW Plugin Helper.app/Contents/MacOS/saw-plugin-helper`, with
  `src-tauri/helper/Info.plist` as the bundle's Info.plist.
- **Shipped:** the bundle is `SAW.app/Contents/Helpers/SAW Plugin Helper.app`.
  Tauri does not sign files it copies with `bundle.macOS.files`, so
  `build.beforeBundleCommand` runs `src-tauri/bundle-plugin-helper.sh`, which
  copies the release helper Tauri built into
  `target/release/SAW Plugin Helper.app` and
  signs it with `APPLE_SIGNING_IDENTITY`, the identity Tauri signs SAW with,
  or ad hoc when none is set. The helper is signed without the hardened
  runtime, so that it can still load plugins signed by others.
- **Dev and tests:** SAW finds no app around itself, so it copies the
  `saw-plugin-helper` built beside it into
  `helper-bundles/<program>-<key>/SAW Plugin Helper.app` in the same folder,
  the key a hash of the program's size, its modified time and the Info.plist.
  It builds in a temporary folder and renames it into place, so many
  processes at once get the one bundle. At launch, and in the tests, it then
  removes that program's older bundles; an export run later does not, so a
  helper rebuilt while SAW runs never takes away the bundle SAW launched
  with. The tests bundle the fake and the real helper the same way. A copy, not a link,
  so macOS sees a program inside a bundle. Nothing is signed beyond the
  linker's own ad hoc signature, so no identity, keychain or manual step is
  needed.

## Consequences

- Activity Monitor shows each helper as SAW Plugin Helper.
- A release build is only checked by hand: no test runs Tauri's bundler.
- Notarization would refuse the helper as signed: it has no hardened runtime
  and no secure timestamp. Notarizing SAW means signing the helper with the
  hardened runtime and the `com.apple.security.cs.disable-library-validation`
  entitlement instead.
- An identity reached only through `APPLE_CERTIFICATE`, which Tauri puts in a
  keychain of its own during bundling, is not there yet when the script runs.
- `saw-mcp-helper` stays a bare program beside SAW; it hosts no plugins.
