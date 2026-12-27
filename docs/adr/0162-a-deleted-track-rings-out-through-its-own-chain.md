# 162. A deleted track rings out through its own effect chain

## Context

Bug 631, after ADR 159. A track deleted while it sounded rang out on the leftover path with its fader, pan, bus and sends, but not through its own effects: the engine gave the chain silence, and the app's take-off handed it back, so the tail jumped from wet to dry in one frame and a reverb or echo stopped dead. On a latent chain the worked-ahead tail skipped the chain's delay too.

## Decision

- **A load that takes a track's slot away moves its chain to a short list of chains ringing out** (64 at most), with the levels and the deleted-send key (`SentAs::Deleted { slot, at_load }`) that the same `after_a_load` call gives its sounds. The key ties the tail to its chain; nothing else needs the track.
- **The track strips hold those keys.** A leftover sound with one is summed for its chain, not heard or sent on the leftover path; an owed instrument sample with one is added to the chain. The chain is told the transport, worked after the owed are settled, headed in line (its `latency_after_it` kept) and sent by its deleted-send key in line, like a track's chain. Its worked-ahead sources go on at their lead but start no notes.
- **It is let go** once nothing has fed it and it has been under -100 dBFS for its lead (its latency and the latency after it) and one second. An effect that never falls quiet is faded out over the engine's fade 30 s after the chain was last fed. It is handed back on the ring it already used; the audio thread allocates and frees nothing.
- **The app's take-off ahead of the load.** The app sends `TakeEffectsOff` for a deleted track just before the `Load` that deletes it. The audio thread peeks at its queue without taking anything: if the next `Load` waiting has no such track, the chain is left for that load. Any other take-off is as before, in the same order. A chain put on such a track ahead of that load (the handle puts an empty stand-in in place of a track's own effects taken off while it still routes to a latent bus) is handed straight back, so the track's own chain is the one that rings out. The stand-ins the engine lets go of by itself never peek.
- **Only effects that can outlive their track ring out** (`Effect::rings_on_after_its_track_is_deleted`, true by default). A plugin running in a helper says no: the app ends the helper when it stops the chain, so its tail would go silent. Such a chain is taken off as before and its tail plays on dry (bug 641). Superseded by ADR 169: the app keeps the helper until the engine lets go, and every effect rings out.

Considered and not taken:
- **Deferring every take-off to the end of the queue.** Simpler, but it would move a kept track's take-off after a load in the same queue, changing what is heard when effects are removed from a track that stays.
- **A strip that outlives its track** (ADR 159's alternative). The tail needs only the chain, its levels and its sends' key, all of which the leftover route already carried.

## Consequences

- Deleting a track with its own effects or on a latent bus while it sounds rings its tail out through them, in time, with the effects' own tail; with no deletion nothing changes (the bit-exact renders and exports are untouched).
- Undoing the delete while it rings gives the track a fresh chain (the app puts its effects on again) while the old tail rings out through the old one.
- If the audio thread takes its commands between the app's take-off and its `Load` (the two are pushed one after the other, not at once), the peek finds no `Load` and that tail plays dry as before. Rare: the gap is the handle working out the routing.
- Past 64 chains ringing out at once, a deleted track's chain is handed back and its tail plays dry as before.
- A chain ringing out keeps the lead it had at the delete; if its bus's latency changes during the tail, it stays lined up to the old one.
- A `Load` held back in the handle's waiting queue (over 256 commands at once) is not seen by the peek; that deletion's tail plays dry as before.
- A load while the transport is stopped forgets what deleted tracks sent, so a chain still ringing out then keeps its heading but loses its sends: a delete just after Stop, or any edit after Stop while a deleted track's tail rings (bug 640; fixed by ADR 169).
- Each bank of strips is about 1.5 KB larger.
