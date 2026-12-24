# The browser preview

SAW's window in an ordinary browser tab, with the UI tests' stand-in engine (`ui/testing/fakeBridge.ts`) in place of the Rust core and a scripted Claude in place of the real one. It is for checking the frontend without the user: layout, wording, colour and contrast, spacing, and what a click opens or changes on screen. Anything only the engine or macOS makes (sound and moving meters, the playhead in playback, a real reply from Claude, the save and export panels, the menu bar and the title bar) is checked in the real app. The user split it this way on 2026-12-10.

## Starting it

- `npm run preview:ui` starts Vite on port 1430. No Rust build, and SAW need not be running. Port 1420 stays free for `tauri dev`.
- In Claude's browser pane: `preview_start` with the name `saw-preview` (from `.claude/launch.json`), then navigate to a scene.
- Open `http://localhost:1430/preview/?scene=<name>`. With no scene, or an unknown one, the page lists them.
- When a scene has finished opening, `document.body.dataset.scene` is `"ready"`. Screenshot after that.
- `http://localhost:1430/` is the real app's page with no engine behind it; it shows errors. Use `/preview/`.

## Scenes

The scenes live in `ui/preview/scenes.ts`; add one there when a screen needs it.

| Scene | What it shows |
|---|---|
| `empty` | A new project: one Synth track, four bars, no notes. |
| `tracks` | An eight-bar song in A minor with five tracks (Drums, Bass, Keys, Vox Hook, Pad); Keys showing. |
| `piano-roll` | The same song with Vox Hook showing, the other tracks' notes behind. |
| `mix` | The song mixed: volumes and pans turned, Vox Hook muted, the master changed. |
| `proposal` | A new project after asking Claude for a melody: Claude's reply and the open proposal. |
| `lens` | The song with Keys showing after asking Claude to open up bars 5 to 8: the proposal bar heading the piano roll on a green band, the bars outside 5 to 8 dimmed, and the chat's card one line. |
| `writing` | A new project with Claude's melody proposed and its reply still running: the card says "Writing…" with a moving edge, and Accept waits. |
| `card-states` | A saved song whose earlier chat holds an accepted card, a discarded one and one set aside, each folded to its headline, above an open card ready for you. Reject it and press its Bring back to see a card that reads Brought back below. |
| `thinking` | Claude part-way through a reply, with Stop showing. |
| `formatted-reply` | The song after asking Claude what it would change: a reply drawn with its formatting, a bulleted list, a bold heading line, a numbered list with bold openings and a nested list, `code`, a table and a code block, then musical text left as written. |
| `question-card` | The song after asking Claude for more lift in the chorus: a card asking two questions, the first showing with three choices, the recommended one first, and an Other box. Answer to see the next. |
| `checklist` | The song part-way through Claude building a verse: its plan as a checklist, Drums done, Bass working on now, Chords not started, with Stop showing. |
| `chat-cost` | The proposal scene with each scripted call carrying its token counts: the line under the chat says what the chat cost; click it for the breakdown. |
| `settings` | No API key kept, so the chat shows the key form. |
| `new-project` | The New project dialog, opened from the File menu, over the song. |
| `effects` | The song with Keys showing, through three effects: two the scan found, the second switched off, and one missing. |
| `settings-card` | A new project after asking Claude for three changes in one turn: one "Project changed" card listing them. |
| `connect-an-app` | Settings' AI Apps pane, opened from SAW ▸ Settings… over the song: the switch on, Claude Desktop connected and Cursor allowed. |
| `plugins` | The song with Keys playing an instrument plugin the scan found, on a named sound, and Pad one that is missing. The "Sound menus" switch turns the name buttons into menus. |
| `sound-settings` | The song with Vox Hook's sound settings window open, its Flute made breathier, with more vibrato and a longer release. |
| `mix-view` | The mixed song in Mix (⌘2), as if playing: the song map above a channel strip for each track, Keys through three effects (the second switched off), then Master at the right end. |
| `mix-sends` | The mixed song in Mix with three buses, Echo, Room and Plate: Keys sends to two, Vox Hook to all three (its Add send greyed out), Pad to one, each send's amount on its own slider above Add send. |
| `effect-knob-lane` | The song with Keys showing through SAW's Filter: three lanes under the note editor, each headed by its knob's name with the effect after it and its top and bottom values beside it: Cutoff (a curve rising over four bars), Wobble Rate (drawn as steps, on a labelled line for each rate) and Wobble Depth (no curve: a dashed line where the knob is now, and a hint). The Filter's window is open with Cutoff and Wobble Rate greyed and "follows its curve" under each. |
| `plugin-knob-lanes` | The song with Keys showing through a plugin the scan found (AULowpass) and one that is missing, three lanes shown under the note editor: AULowpass's Cutoff (a curve rising over four bars, read in Hz), a knob AULowpass no longer offers (greyed, "Knob 7", saying its curve is kept and not played), and the missing plugin's knob (greyed, saying the plugin is missing and its curves are kept). The greyed lanes take no clicks and have no Clear. |
| `mix-buses` | The mixed song in Mix, as if playing, with two buses: Drums and Bass go to Drum Bus (through an effect), Vox Hook to Vocals. Drums is soloed, so Drum Bus's S shows on in the lighter, dashed look. |
| `reverb` | The mixed song in Mix after asking Claude to put some reverb on the keys: Claude's card lists a new Reverb bus, AUMatrixReverb (a reverb the scan found) on it, and Keys sending 25% to it, and Mix shows the Reverb strip and Keys' send. |
| `saws-reverb-window` | The mixed song in Mix with SAW's Reverb on the Room bus, its small window opened from the slot: a Size knob and a Mix knob. Turn either to see its value follow. |
| `master-effects` | The mixed song in Mix, as if playing, with the Master strip through three effects: two the scan found, the second switched off, and one missing. |
| `master-effects-write` | The same master effects in Write: listed under the Master row's volume at the foot of the track list, with its Effects… menu. |
| `meters` | The mixed song as if playing: each track's level meter still at one moment, Drums clipping, muted Vox Hook silent. |
| `folded` | The mixed song with Drums, Bass and Pad folded to their name, M, S and Vol; Keys showing and Vox Hook open. |
| `bare-heads` | The mixed song with View ▸ Track Heads' Pan and Notes Behind Switches both off: each open head is its name, M, S, its sound line, and Vol; Duplicate, Delete and the two notes-behind switches are in its right-click menu. |
| `notes-behind` | The mixed song with Keys showing: Drums' notes kept off the other tracks and the others' notes kept off Vox Hook, so each head's Notes line shows both switches on and off. |
| `notes-behind-off` | The same with Show other tracks off: each head's two switches marked as having no effect, an on one with a dashed edge. |
| `appearance` | Settings' Appearance pane, opened from SAW ▸ Settings… over the song: Brightness with Follow My Mac lit, so the page follows the browser's colour scheme, and Colours, the gallery of sixteen colour themes six across with SAW kept. Point at a picture to try it on the page; click one to keep it. |
| `claude-settings` | Settings' Claude pane, opened from SAW ▸ Settings… over the song: what Claude has cost at the top, then Model, Effort and Cheaper Model for Small Jobs. The pane is longer than the box, so its scroll bar shows; only the pane scrolls, between its title and Done. |
| `settings-general` | Settings' General pane, as SAW ▸ Settings… opens it: Ask Before Discarding a Proposal and Undo Claude's Mix Changes. |
| `settings-sound` | Settings' Sound pane: the metronome click's Volume, Pitch and Length, and Try. |
| `claudes-memory` | Settings' Claude's Memory pane: When a Project Reopens, and Remember My Preferences on with three preferences remembered, each with Edit and Delete. |
| `song-map` | The song with Keys showing and the song map above the piano roll: a row per track, the Keys row lit, the cycle on over bars 5 to 8. |
| `tall-song-map` | The song map scene with its five tracks three times over, fifteen rows, and the map dragged taller, to 240 px, so every row shows. Drag its bottom edge, double-click it, or focus it and press Up/Down, to resize it. |
| `big-song` | The song map scene's five tracks twenty times over, a hundred tracks with their notes, for timing clicks on a large project. |
| `wide-panes` | The song with Keys showing, the track list dragged to 400 px and the chat to 460 px. Drag either pane's edge, double-click it, or focus it and press the arrows, to resize it. |
| `lyrics` | The song with Vox Hook showing, a word sung on each of its notes. Double-click a note, or choose one and press L, to type its lyric; Tab moves to the next note. |
| `lyrics-quiet-to-loud` | The song with Vox Hook showing, fourteen sung notes on two rows, a white key and a black key, each row going from velocity 1 to 127: each word is written in whichever of two inks reads on its note. Press ⌘A to see them chosen. |
| `proposed-lyrics` | A new project after asking Claude for a sung line: fourteen proposed notes with words on two rows, a white key and a black key, each going from velocity 1 to 127, the cycle on over bars 3 and 4. Press Original in the proposal bar to see them while the original is heard. |
| `stress-marks` | The `lyrics` scene with Lyrics open in the chat: Your stress marks lists four words, "either" said a way chosen (EYE-ther), "fire" with typed syllables and no mark, "the" marked strong, and "tonight" with both. "either" and "the" each have a Said menu of the ways CMUdict knows. |
| `stress-marks-none` | The same with no word marked: Your stress marks says how a word gets there. |
| `teach-sounds` | The Teach Your Sounds window, opened from View ▸ Teach Your Sounds… and floating over the song: a phrase taught as four sounds (one renamed "pencil tap", two sharing the snare), shown as Track, Kit or Stacks. Record a Phrase, then Stop, teaches a second phrase whose kicks and hats join the sounds taught and adds one new sound, on the open hat. |
| `teach-take` | The song after a beatbox take on Drums with two unclear hits: its nudge's Teach Your Sounds… opens the Teach Your Sounds window on the take, its ten hits on their drums, the unclear two with a dashed edge, above the sounds taught. Drag a hit to another drum, or right-click it, to teach it there; closing the window then asks whether to apply what was taught to the take. |
| `about` | SAW ▸ About SAW over the song: the version, and under Licences each notice SAW ships, CMUdict's in full. |
| `opening-project` | File ▸ Open on the song, with “totoro house” held opening: the loading screen over the window, its name, a bar at 3 of 10 plugins started, and Open's words. Nothing behind it can be clicked or keyed. |
| `drum-rows` | The song with Drums showing on a kit of thirteen pads, a crash every four bars: every pad's row, Show Only Sounds in Use off (the icon switch above the pad names). In a short window the rows scroll up and down. |
| `drum-rows-in-use` | The same with Show Only Sounds in Use on: only the kick, snare, closed hat and crash rows. Delete a row's last hit and the row stays until the switch is flipped again. |
| `drum-rows-many` | The same song on a kit of twenty-three pads, the switch off: the rows scroll, opening at the foot where the kick is. |
| `tone-card` | The song after File ▸ Set the Tone… with four examples picked: The tone card, the examples named, tempo ticked with its half and double offered, the key a tie between A minor and C major (unticked), swing ticked, the lens picker, drum habits, loudness and brightness. |
| `colours-midnight`, `colours-sunset`, `colours-forest`, `colours-sand` | The `lens` scene with a colour theme from the gallery (`ui/themes/gallery.ts`) kept, as if picked in Settings: its panels, words, lit switches, notes, Claude's proposed notes on their green band and the chat's card, all worked out from the theme's seven numbers. Set the browser's colour scheme to see its dark side or its light side. |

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
