# 189. One collection keeps every plugin helper, and chains group effects on top

## Context

Architecture review 2026-12-28 (reuse, finding 1); architecture-review ticket 09. Instruments were kept in `plugin_helpers.rs` and effects in `effect_helpers.rs`, and about ten operations and three notices were written once for each, the instrument version calling the effect version and joining the answers. A fix reached one side only (bug 192), and one fact had two names (`reported_changed`, `latency_changed`).

## Decision

- **`KeptHelpers`** (`src-tauri/src/kept_helpers.rs`) holds every kept plugin keyed by `HelperAt`, with its `reported_changed`. It owns what both kinds share: giving back, reading, settling, edits, keys, knobs grabbed, controls known, what is lent, stopped, missing or slow, leaving for another song, and the news told. The three notices are worded once, by `HeldOn`.
- **An entry is `KeptPlugin`: an instrument's `KeptHelper<LatencyAndTail>` or an effect's `KeptEffect`.** The two keep their own types: an instrument restarts when its latency or tail changes and an effect only on latency, and only an effect can be SAW's own, take back a state a curve let go of, or ring out.
- **Chains are a grouping on top** (`effect_helpers.rs`): a chain keeps its switches and slots; it starts whole, so it is planned, restated and found running as a whole, from its places in the collection; it rings out when taken off.
- **The list keeps instruments before effects**, each in the order kept, so every list it returns reads as before the merge.

Considered and not taken:
- **One helper type for both kinds**, its report compared by kind at run time: it would make every effect-only call (SAW's own, curves, ringing out) a case instruments must refuse.
- **Two instances of one generic collection**: each operation would still be written once, but a swap, a settle or a read would again walk two lists and join them.

## Consequences

- A rule both kinds share is changed in one place.
- `KeptPlugin` answers each shared call for both kinds by one `match`; a call added to `KeptHelper` that the collection needs is added there too.
- A strip's effects are in the collection exactly while it has a chain: `kept_chain` keeps both, `rings_out` takes both off, and the chain's own calls rely on it.
- Planning stays per kind: tracks one helper each (`helper_changes`), strips a chain each (`chain_changes`).
