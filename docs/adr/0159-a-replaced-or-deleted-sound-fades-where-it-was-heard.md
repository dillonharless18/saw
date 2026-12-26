# 159. A replaced or deleted sound fades out where it was heard

## Context

Bugs 340 and 341, and 96 (pinned by `known_bug_96_…`, now `effect_latency::a_drum_struck_again_fades_its_old_sound_out_through_the_tracks_latent_effects_in_line`). A drum hit or audio region replaced on the same voice faded out on the leftover path (ADR 16) at the level it was heard at, straight onto the master: it skipped its track's bus, effects and their latency, and was sent dry (bug 47) about one latency early on a latent track. A track deleted while it sounded did the same, and what it sent was one snapshot replaced at the next load, so a second edit during the tail cut its sends in one frame.

## Decision

- **A replaced sound fades on its own track's strip.** The drum kit and the sample player keep the route of the sound they replaced (`Route::Track(slot)`, or the leftover route it already had) and its fade unscaled. It goes through the strip as the sound did a frame before: the fader and pan as they glide, the bus it heads to, the effects and their latency (worked ahead with the track), and the sends. `Route::as_it_left` and the gains a strike or a region's start took (`heard_at`) are gone.
- **A deleted track's tail keeps its strip's levels: gains and heading.** `Route::Leftover` carries `StripLevels`, taken from the slot as it was before the load (`ChannelStrips::carry_over_to` keeps them, on the heap, made once with the bank). The leftover path is summed by destination, so the tail goes on into the bus its track headed to, at the gains it had, and sends as before (bug 47).
- **What deleted tracks sent is kept through later loads.** `HeldSends` keeps each load's deletions side by side, by slot and load as `SentAs::Deleted` names them, in a ring of 256; the oldest go first when it is full, and all go at a load while nothing sounds.
- **An owed sample names a track strip or the leftover** (`OwedTo::Strip { slot, .. }`, `OwedTo::Leftover { levels, sent_as }`), so the larger leftover route is not held twice; the room owed stays inside ADR 92's 3.5 MB.

Considered and not taken:
- **Keeping a deleted track's strip and chain alive until its tail ends.** It is what a deleted track on effects of its own, or on a latent bus, still needs (bug 631): today the chain is taken off and its worked-ahead sources play dry on the leftover path. It means a strip, chain and sends that outlive their track; too large to go with this change. Since done, without a strip, by ADR 162.
- **Freezing a replaced fade at the level it was struck at,** as before. It stays on its strip, so it follows the fader like the sound it replaced; the bit-exact drum renders moved by at most one rounding step (6e-8) and were recorded again.

## Consequences

- Re-striking a pad, or replacing an audio region on a full voice, sounds through the track's effects, bus and sends with no step, also on a latent track or bus.
- A deleted track on a plain bus rings out through it; on its own effects or a latent bus it does not yet (bug 631, since done by ADR 162).
- A track deleted while its heading glides to another bus keeps the heading as it was at the load, split between the two.
- A voice replaced twice within one fade, across two tracks, hears the older fade on the newer sound's strip (bug 633).
- If a deleted track's bus is also deleted, the tail fades with the bus; a new bus taking that bus's slot during the tail would hear the rest of it.
- The audio thread's processor is about 13.5 KB larger.
- A deleted tail's sends are looked up among at most 256 kept entries each frame it sounds: bounded, and short in practice, as a load while nothing sounds empties them.
