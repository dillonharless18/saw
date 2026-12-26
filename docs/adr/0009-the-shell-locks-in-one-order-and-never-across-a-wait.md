# 9. The shell locks in one order, and never across a wait

## Context

The shell in `src-tauri/src/lib.rs` keeps the session (the project, its
undo history and any open proposal), where the project is saved (its
folder, or none yet and whether a conversation waits for the first save),
the launch notice and the engine's handle behind mutexes. Tauri runs a plain
command on the main thread and an async one on its runtime's threads, and
the playhead is read on a thread of the shell's own, so these can run at
once. A file panel blocks until the user answers it, and
writing a project to disk can take a while. The audio thread must never
wait on any of this.

## Decision

- Only the UI-side threads take these locks. The audio thread is handed
  everything through the engine's lock-free queue: `play_session` loads
  what the session should sound like, the project or the proposal being
  auditioned over it, and it takes effect from the next audio block.
- The locks are taken in one order: the session, then where the project
  is saved, then the plugin helpers, then the engine. `replace_session`
  (new, demo, open, reopen at launch) takes all four before it changes
  the session, so a failed lock never leaves a project half replaced; the
  one exception is the plugin helpers' plan, made before it takes the
  engine, and their start, made after it lets every lock go (see below).
- The audio pool's lock (`audio`, the session's `AudioPool`) is taken last.
  `replace_session` takes it after the voice's, with the others, before it
  changes anything, and puts in the pool the opened project's audio was
  decoded into, with no lock held, before it began. `play_session`, and
  the hand-over after a plugin start, take it
  under the session only to clone the pool out, and lets it go before it
  takes the engine. `audio_peaks` (clips 53) holds the session alone to
  find the file it was asked for, lets it go, then holds the pool's lock
  alone to clone the pool, and works the peaks out with no lock held.
- The lock on the audio file picked for import (`audio_picks`, ticket 52)
  is taken after every other lock it is held with: `replace_session`
  takes it after the pool's and forgets the pick, so a file picked for one
  project is never placed in another; `would_set_aside` takes it under the
  session to find the pick. Picking a file (`take_in`) takes it alone, after
  the copy is decoded, and the file panel is never open with any lock held.
- The keyboard's lock (`KeysShowing`, the track the keys play and the
  live-key queue) comes after the session: `track_showing` holds the
  session while it checks the track, then takes the keyboard's lock. The
  MIDI input's own thread takes only the keyboard's lock, and never holds
  it across anything but pushing the keys, so it waits on no other lock.
- The lock on the MIDI inputs opened (`keyboards`, which holds them open)
  is taken before the keyboard's lock and with no other lock: the
  `keyboards` command holds it only to copy their names, and the
  keyboard watcher (ADR 30) holds it while it lists and opens inputs and
  takes the keyboard's lock under it only to send all-keys-up.
- The recorder (ticket 15) drains the engine's recorded notes on its own
  thread. Since recording 17 the ring and the notes gathered sit behind
  the recorder's own lock (`recorder`), taken before every other lock
  and held across the whole hand-over, by the recorder thread or by a
  leave (New, Open, any quit) that keeps the take; so a leave never sees
  a take ended but not yet joined. A leave lets it go before each wait
  for the audio thread, and nothing takes it under another lock. The
  takes' lock (`takes`, the take running and those set aside) comes after
  the engine and before the voice's: `record` and a leave that ends a
  take hold the engine while they read it. When a
  take ends it takes the keyboard's
  lock alone to learn the track recorded and let it go, then the
  session, then the engine, as an edit does. `record` holds the session
  while it checks the track, takes the keyboard's lock and lets it go,
  then takes the engine. `replace_session` takes the keyboard's lock
  under the three it holds, only to drop the take running; nothing takes
  the engine or the session under the keyboard's lock.
- The voice's lock (the mic seam and the hum running, plugins-and-voice
  04) is taken last, under any of the others, and nothing is taken under
  it but the keyboard's lock, when `record` lets go of a take whose mic
  did not open. `replace_session` takes it with the three before it
  changes anything. The recorder takes the engine and lets it go before
  it takes the voice's lock to gather the mic, and lets that go before
  it stops a take the mic refused. When a hum ends, the recorder takes
  it out under the voice's lock alone, copies the project under the
  session alone, and hears the hum holding neither. For the toolbar's
  readout (plugins-and-voice 05) it asks the engine whether it is
  recording or counting in (plugins-and-voice 17), hears the last tenth of a second under the voice's lock
  alone, and names the note under the session's alone. `record` and
  `mic_name` hold it while the device is opened or named, which is
  short; whether macOS's first mic prompt blocks the open is a hand check.
  For a beatbox take (beatbox 04), `record` takes the voice's lock alone
  first to learn SAW's folder, lets it go, and reads the taught sounds
  holding no lock. Passes that join during a take are taken out under
  the voice's lock alone and heard holding none; the voice's lock is then
  taken alone again to add the take's counts. When a take ends, its
  counts are kept under the voice's lock alone. At setup the voice's lock
  is taken alone to hand it SAW's folder. Claude's context reads the take
  and the last beatbox take under the session, as the hum line did.
  Teaching (beatbox 05) holds its phrase under the voice's lock, so a
  phrase and a take never share the mic; it starts, ends or drops the
  phrase under the voice's lock alone and hears it holding none. Each
  change to the taught sounds is read and kept under the taught sounds'
  own lock alone, taken after the voice's lock is let go, so two
  changes never write at once; a clip played back takes the engine
  alone.
- The editor route's table of open asks (mcp-native 07) is taken with
  no other lock, only to put an ask in or take it out. An outside app's
  call that needs the page asks it before taking the session, and waits
  for the answer, at most five seconds, off the async runtime with no
  lock held.
- The listener for outside apps (mcp-native 08) is held under its own
  lock alone, while the switch starts or stops it. An outside app's
  question of which project is open takes the session, then where the
  project is saved, and reads the number `replace_session` bumps while it
  holds both, so a project is never seen half replaced.
- The permissions for outside apps (mcp-native 09) are held under the
  doorkeeper's own lock alone, only to decide whether a call comes in
  and to note an answer. It is let go before the user is asked, before
  the apps allowed are written to the settings file and before the Connect
  page is told the list changed. Both are sent to the main thread without
  waiting, and each reads the permissions as they are when it runs, so
  the latest wins and the settings file is written by one thread. The question is a dialog with a callback, so
  nothing waits for the user's answer: the app's calls are answered at
  once, telling the model SAW is waiting for the user.
- An outside app's change (mcp-native 10) is shown to the page under the
  same hold of the session that made it: the server works out what the
  app did, and the shell builds the project's view and emits
  `outside-work` before the session is let go. Emitting does not wait for
  the page, and holding on means the view and the proposal and step
  numbers sent with it are from one project, never one half replaced.
- The plugin scan's lock (plugins-and-voice 15, the list of plugins
  found and whether a scan runs) is taken with no other lock, only to
  mark a scan begun or ended or to copy the list out. The scan itself
  runs on its own thread holding no lock. When it ends, that thread
  copies the list, then plans, starts and hands over the plugins it now
  finds, as an edit does.
- Plugin helpers start with no lock held (bugs 112, then bugs 115): a
  start can take up to a minute, and Play, Stop, the playhead, a seek and
  every edit take the engine, the session or the helpers. A path that
  starts helpers works in three steps. It plans under the session and the
  helpers: it stops the helpers no longer wanted, gives running ones their
  new state, copies out what must start, and marks it pending, so another
  path planning meanwhile does not start it again; the engine gets the
  stops and the session's sequence, gathered in a `ForTheEngine` and
  handed over under the engine's lock after. It lets every lock go and
  starts the helpers. Then it takes the session, the helpers and the
  engine again and hands over only what the project still wants: a
  helper whose track now wants another plugin, another state or none is
  dropped, which stops it. `play_session` takes the session's guard and
  gives one back, let go and taken again only when something started, so
  what an edit answers describes the session after the hand-over.
  `replace_session` takes the session, where it is saved and the
  helpers, takes into the song being left the window edits that have
  reached SAW, which waits on no helper, checks the leave (ADR 164),
  stops the engine at once, plans the new project's helpers,
  then takes the engine and the locks after it and swaps the project as
  one step; the start and the hand-over follow with none held. If one of
  those later locks is poisoned, the helpers have moved to the new
  project and the session has not; that follows only a panic, when every
  engine command fails anyway. So does a start whose plan or hand-over
  meets a poisoned lock: it stays pending, and that plugin is not started
  again on its track until Restart, which forgets the track's pending
  starts. A start that hands over a plugin already running there, with
  the same state, is dropped and the running one kept, so a slow start
  never closes a newer helper's window. A path that finds its start
  already pending returns before that helper is up. A plain command runs on the main thread, so an edit made
  in the window that starts a plugin still holds the main thread for its
  own start, though no lock.
- A running plugin's helper is asked with no lock held (bugs 329). Under
  the helpers' lock its `Helper` is lent out of the `KeptHelper`, which
  then reads as running and busy: not down, no window edits or keys taken,
  passed by when windows settle, its controls as last read. The lock is let
  go, the helper is asked, and the helpers' lock is taken again to give it
  back with its answer, found by the ticket it was lent under. A helper's
  channel of window edits sits behind a lock of its own, taken last and
  only to drain it, so the swap can take a lent helper's edits under the
  helpers' lock (ADR 164). A loan whose
  place is gone by then (its track or effect removed, the plugin
  restarted) is dropped, which stops it. Opening another project stops
  and starts afresh every plugin out on loan, even one the new project
  holds unchanged, so its loan too comes back to nothing. A set asked of a
  plugin out on loan waits, holding no lock, for it to come back (at most
  `CONTROLS_ANSWERED_WITHIN`); settling before an edit passes it by, but
  settling for a save, a leave or the quit check waits for every plugin
  out on loan to come back first, so no window edit is missed there. It
  waits as long as a loan can last, a state given included
  (`PLUGINS_START_WITHIN.a_plugin`), holding no lock. This
  covers setting a plugin's controls for Claude and for an outside app,
  reading controls for the lanes, settling plugin windows before an edit,
  a save or a leave, giving an effect its state back when a curve lets go
  of a knob, and opening a plugin's window, for instruments and for
  effects on tracks, buses and the master. A set of controls is worked out
  in the core under the session (`Session::controls_asked`), asked of the
  helper holding nothing, then taken in a new hold of the session
  (`Session::take_controls_set`), which checks again that the same plugin
  is still in that place; a set it refuses is put back by the play that
  follows every change, as below. Window edits settled are applied as
  edits in that later hold. An outside app's set waits on one of the
  async runtime's threads, holding no lock, so the page and SAW's own
  commands go on; unlike a call that asks the page, it is not moved off the
  runtime.
- Giving a running helper a new state (an undo or redo of a knob turned,
  a set refused and put back, another state chosen) rides with the helper
  starts a play plans (bug 618). Under the locks the plan lends the helper
  out, heading for that state, and the loan goes with the starts; the
  state is given with no lock held, by the start deadline
  (`PLUGINS_START_WITHIN.a_plugin`); the hand-over gives the loans back
  before the starts. A state the helper took becomes the one it holds; one
  it refused starts it afresh with the project's state, as a refused
  restate always has. While the loan is out the plan compares the project
  with the state it heads for, so another play wants nothing more of it,
  and a hand-over that gave a state back plays the session again, so a
  state wanted meanwhile (an undo, then a redo) is given next and the last
  one asked for wins. A loan whose place is gone by then (its track or
  effect removed, the plugin restarted, another project opened) comes back
  to nothing and is dropped, as any loan is. A helper out on loan for
  anything else when its state is to change is restarted with that state.
- The quit's two small states, whether macOS waits for a reply
  (`MacosQuitState`) and which ask of the page is unseen or alerted
  (`QuitPromptState`, bugs 89), are each taken with no other lock, only
  to step them, and let go before the page is asked, before macOS is
  replied to and before the native alert is shown. The thread that times
  the page holds no lock while it sleeps.
- No lock is held across a wait. Saving and opening are async commands,
  because their panels block: they never run on the main thread and never
  hold a lock while a panel is up. A save copies the project and its save
  point (`copy_to_save`), lets the session go while the disk is written,
  then marks the session saved at that point, so an edit made meanwhile
  stays unsaved.
- `load_chat` and `save_chat` are not async. They run on the main thread
  in the order the page asks, so each reads or writes the folder of the
  project that was open when the page asked, never one opened since. With
  no folder yet, `save_chat` records whether the conversation sent has
  anything in it, for the quit check. `save_chat` decides whether the
  conversation may be written while it holds the session lock, then where
  the project is saved: only into a folder, and only while the session has
  no unsaved changes, so an edit cannot slip in between the check and the
  decision. Otherwise it answers what the conversation waits for. It lets
  both go before writing the file.
- Every change that can alter what sounds hands the engine the session
  again, a refused edit too, since a refusal still closes an open
  proposal, and a mix or track setting, since the engine plays each track
  at its level. Two paths break this rule, both ticketed: a write whose
  summary fails is made but never handed to the engine (ticket 12), and
  an edit whose engine lock fails is applied but reported as an error
  (ticket 14).
- The playhead sent to the page is the engine's own count of ticks, since
  its frames may still be in an older tempo than the session's.

## Consequences

- A command that meets a poisoned lock answers the page with an error
  naming the lock (`"session lock poisoned"`), not a panic. Outside the
  commands, a poisoned engine lock ends the playhead thread, and a
  poisoned launch-notice lock drops the notice. Quitting reads a session it cannot lock as having nothing
  to save, since nothing could be saved anyway, and where the project is
  saved, if it cannot lock that, as having no conversation waiting.
- Releasing the session while the disk is written lets a project be
  replaced mid-save (ticket 13). Fixing that needs a check that the
  session is still the one copied, not a lock held across the write.
