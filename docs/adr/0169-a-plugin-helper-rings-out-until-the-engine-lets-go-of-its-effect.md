# 169. A plugin helper rings out until the engine lets go of its effect

## Context

Bug 641, after ADR 162. A deleted track's chain rang out through SAW's own effects but not through a third-party plugin: the app ended a plugin's helper as soon as it took the chain off (`Drop for Helper`), so the engine was told not to ring such a chain out, and its tail jumped to dry. Bug 640: a load while nothing sounded forgot what deleted tracks sent, so a tail still ringing out after Stop lost its sends.

## Decision

- **Each plugin effect carries a token the app can watch** (`HeldByTheEngine`, the `Weak` half of an `Arc<()>` held by `EffectInAHelper`). The token goes when the engine's chain is freed, which happens on the handle's side (the reporter frees what the audio thread handed back every 33 ms). Nothing new runs on the audio thread.
- **Any chain the app takes off or replaces keeps its helpers ringing out** until the engine lets go of each effect, its helper dies, or 60 s have passed (the engine lets a chain go at most 30 s after it was last fed, or a second after it falls quiet), whichever is first; and at once when another song opens. SAW quitting ends them as it ends every helper. A replaced chain follows the same rule, so it no longer goes silent for the callback before the engine swaps it.
- **A helper ringing out is closed to the song.** Its window is closed at once (a new `CloseWindow` request: the plugin drops its window, and the host makes no undo step of a change left in it). The edits, keys, knobs, notices, reads and settles look only at the chains kept, so nothing it says changes the song. One lent out at the delete goes back to ringing out when given back, its answer unused, and its window closed.
- **Every effect rings out**, so `Effect::rings_on_after_its_track_is_deleted` is gone.
- **What deleted tracks sent is forgotten** at a load while nothing sounds only once no chain rings out after it (bug 640). How such a load settles gains, headings, sends and buses is unchanged.

Considered and not taken:
- **A message from the audio thread when it lets a chain go.** The engine already hands the chain back and the handle frees it; a token freed with it says the same with no new queue.
- **Keeping only a deleted track's helpers.** The app knows only that a strip's effects are no longer wanted; one rule for every chain taken off is simpler and helps a replaced chain too.

## Consequences

- A deleted track's plugin reverb or delay rings out like SAW's own, also in a chain mixing both. Undo starts the plugin again from the song's state while the old tail rings out through the old helper.
- A helper that crashes or answers late while ringing out is silent for that run (ADR 41); a crashed one is stopped at the watcher's next look (every 250 ms).
- A helper stays running up to 60 s past its chain when the engine never hands the chain back (its hand-back ring full, or no audio running).
- After Stop, a load keeps the deleted tracks' sends while any chain rings out; they are forgotten at the first silent load after the last one is let go.
