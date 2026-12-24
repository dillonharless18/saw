# The browser preview

SAW's window in an ordinary browser tab, with the UI tests' stand-in engine (`ui/testing/fakeBridge.ts`) in place of the Rust core and a scripted Claude in place of the real one. It is for checking the frontend without the user: layout, wording, colour and contrast, spacing, and what a click opens or changes on screen. Anything only the engine or macOS makes (sound and moving meters, the playhead in playback, a real reply from Claude, the save and export panels, the menu bar and the title bar) is checked in the real app. The user split it this way on 2026-12-10.

## Starting it

- `npm run preview:ui` starts Vite on port 1430. No Rust build, and SAW need not be running. Port 1420 stays free for `tauri dev`.
- In Claude's browser pane: `preview_start` with the name `saw-preview` (from `.claude/launch.json`), then navigate to a scene.
- Open `http://localhost:1430/preview/?scene=<name>`. With no scene, or an unknown one, the page lists them.
- When a scene has finished opening, `document.body.dataset.scene` is `"ready"`. Screenshot after that.
- `http://localhost:1430/` is the real app's page with no engine behind it; it shows errors. Use `/preview/`.

## Scenes

Each scene is a file of its own in `ui/preview/scenes/`, and the file's name is the scene's name: `ui/preview/scenes/lens.ts` opens at `?scene=lens`. The preview finds the files by itself, so a scene is added by adding a file and nothing else. A scene's file exports `shows`, one line saying what it shows, and `scene(name)`, which builds it, mostly with `sceneOf` and the song, tracks and helpers in `ui/preview/sceneParts.ts`. Data only the new scene uses goes in the scene's file, not in `sceneParts.ts`; `scenes/` holds scene files and nothing else, since every `.ts` file there is taken for a scene. A scene in a gallery colour theme is named `colours-<theme>`. `http://localhost:1430/preview/` lists every scene with its `shows` line; so does `grep -h "export const shows" ui/preview/scenes/*.ts`.

Asking Claude anything after a scene's script gets one fixed reply saying the replies are scripted. No API key and no network are used.

## What it can't show truthfully

- **Fonts and rendering.** The page uses the browser's fonts and text rendering, not the macOS web view's, so widths, wrapping and weights can differ a little.
- **Window chrome.** No title bar, traffic lights or macOS menu bar; the File menu exists only as the native menu.
- **Native panels.** Save, open, export and the audio file picker are macOS panels; the stand-in answers them without showing anything.
- **Sound and time.** Nothing is heard. The meters don't move (the `meters` scene holds them still at one moment), and Play doesn't move the playhead. Record does nothing without a MIDI keyboard, and there is none.
- **Plugins.** No plugins are found, except the stand-in effects of the `effects` scene and the stand-in instrument of the `plugins` scene, and no plugin windows open.
- **Claude.** Replies are scripted, not Claude's.
- **The stand-in engine.** It answers as the UI tests need, which is close to the core but not the core: a result that depends on the engine's rules (a refusal, how notes are written) is checked in the real app.
- **Light mode and window size** follow the browser: set the pane's colour scheme and size to match what is being checked.

Nothing in the preview is written to disk: the stand-in engine keeps everything in memory, and a reload starts the scene again. The one exception is the browser's own storage: a dismissed headphones notice (`saw.headphonesTold`, from `ui/voiceNotices.ts`) stays dismissed at `localhost:1430` until the site's data is cleared.
