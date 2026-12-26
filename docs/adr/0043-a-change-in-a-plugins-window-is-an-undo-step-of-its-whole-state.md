# 43. A change in a plugin's window is an undo step of its whole state

## Context

A plugin opens in its own window, which SAW does not draw (decision 12 of
the plugins plan). What is set there must be saved with the project and,
by the user's word on 2026-12-08 (decision 14), be undoable. Spike 09
found that Audio Units report window edits unevenly: Apple's generic
window sends begin, values and end; AUDelay's own graph sends values and
an end with no begin; one of its buttons sends a single value and nothing
else; a preset arrives only as a change of the whole state. It offered a
rule: a change opens a step, which closes on an end or after about 500 ms
of quiet; a whole-state change is a step of its own; undo's own writes
make no step; all of it in the plugin helper.

The window runs in the plugin's helper, on its main thread. A control
being dragged holds that thread in AppKit's own loop until the mouse is
let go.

## Decision

- **A step carries the plugin's whole state, not parameter values.** The
  helper keeps the last state it knows. When a step closes it reads the
  state, and only if that differs from the last known is it an edit.
  SAW applies each edit as one `SetTrackInstrument` with the new state
  (for an effect, one `SetTrackEffect` naming its place in the track's
  chain, refused if another plugin is in that place),
  so undo and redo, saving and the unsaved mark work as for any edit.
- **Undo's own writes make no step because nothing changed,** not because
  events are muted: after a state is set from SAW, the helper reads it
  back as the last known, so the change it causes closes on an equal
  state.
- **The step rule is format-neutral** (`Steps` in `saw-plugin-host`) and
  works on `Edit`: began, changed, ended, replaced. A format turns its
  own reports into these; Audio Units do so with an `AUEventListener` on
  every parameter and on `ClassInfo` and `PresentPreset`.
- **A whole-state change closes any open step with it.** The state is
  read after both, so a knob turned just before a preset is picked joins
  the preset's step.
- **The helper writes each edit as its own line,** ahead of any reply, and
  SAW reads them on a thread of its own and takes them every 250 ms. SAW
  never asks a helper for its edits, so taking them never waits on one
  whose window is in a drag. What SAW does ask a helper about a window is
  bounded: opening it waits up to 2 s, settling up to 500 ms, and a helper
  still busy is skipped until it has caught up with its replies.
- **Only a plugin whose window has been opened makes an edit** (bugs 358,
  2026-12-21: Synthesizer V emptied itself after loading and was saved
  over the user's sung part). The helper notes whether the window has
  been opened since the plugin was started. Undo and redo give a plugin
  its contents with its window perhaps still open, so they leave that
  mark as it is.
  Until it has, a change of state closes no edit: the helper only takes
  it as the last known, so the song, the save and the safety copy keep
  what they had. Opening the window first closes such an untold step, so
  looking at a plugin that reset itself takes nothing. Instruments and
  effects share the rule. A plugin that changes its sound from the
  track's own notes or program changes is covered by it too: the song
  replays those, so its contents need not carry them. Claude's control
  changes carry the plugin's whole state as it is then, so a plugin
  that had reset itself is saved reset once Claude turns one of its
  controls. While the window
  is open, SAW cannot tell a plugin's own reset from the user's choice
  of a new preset, so that stays an edit with its undo step.
- **A plugin given contents is checked to hold them** 2 s after they are
  given, unless its window has been opened, by length only, since SAW
  never reads inside them and a plugin may write the same contents
  differently: it holds them at their length or at the length it wrote
  them back as right after taking them. If it does not, the helper
  gives them again once and checks after the same wait; still not, it
  says `contents-not-held` once, and SAW tells the user, naming the
  plugin and the track, with a Restart. Restarting gives the contents
  again. Opening the window ends the check. A program change from the
  track's own notes in those first seconds can change the contents'
  length; it is then given the saved contents back once, and the next
  program change plays again.
- **Saving, quitting and leaving settle first.** `settle` closes any open
  step at once and compares the state, so a change made a moment before
  is saved and counted by the unsaved prompt.
- **Undo of a window edit gives the running plugin its state,** rather than
  restarting it, so its window stays open. Only if the plugin's latency or
  tail then differs from what the engine was told is it restarted.
- **The window, the state read and setting a state run beside the plugin's
  render** (ticket 19, the user's word 2026-12-14: no gap is acceptable;
  setting a state since bugs 114). The helper's render thread locks only
  the plugin's sound. A plugin hands the host an `Alongside` at load, which
  reads its whole state, gives it a whole state (undo, redo), builds its
  window and hears its edits while it renders on. Audio Units give one:
  their state is read and set (`ClassInfo`) and their view built on the
  helper's main thread while `AudioUnitRender` runs on another. That this
  is safe for every Audio Unit is not checked against Apple's
  documentation here. Setting a state is the stronger assumption: an Audio
  Unit restoring a state may rebuild what its render uses (a sampler's
  samples, an impulse response) and must guard that itself. That risk is
  accepted, as hosts commonly restore a state from the main thread during
  playback; tests read AUDelay's state and give it a changed state back
  while it renders on another thread. A plugin with no `Alongside` (most
  test fakes) is read and given its state under the render lock as before.
  Its latency and tail are still read under that lock when a step closes,
  a brief hold.

## Consequences

- A plugin that changes without telling (spike 09: a window calling
  `AudioUnitSetParameter` without notifying) makes no step until a save,
  quit or leave settles it; then its change is one step, if its window
  has been opened. Amended by ADR 95: not if knob turns were scheduled
  since the last step and no edit was heard; then the new state is
  taken as known, with no step.
- A change a plugin makes to itself before its window is ever opened is
  lost when the song is closed; it is given the saved contents again
  next time.
- Reading a whole state can be large for a sampler; it happens once per
  closed step, off the audio thread and beside the render, so however slow
  it is, the track plays on.
- A plugin whose latency changes from its window is restarted, which
  closes its window.
- A window is built beside the render, so opening one during playback
  costs that track no slice. Setting a state (undo, redo) also runs beside
  the render for a plugin with an `Alongside`, Audio Units among them, so
  one slow to take a state costs its track no slice either. A reset still
  takes the render lock, a brief hold.
- An edit still on its way when undo gives a plugin its state back is
  dropped: undo wins, and the plugin and the project agree. That holds
  for an edit the helper wrote before its reply to the state given,
  which is drained after the reply too (ADR 164).
