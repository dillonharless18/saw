# 91. Every track has a strip of its own, up to the project's track limit

## Context

ADR 16 gave the engine a fixed bank of 64 track strips; every track from
the 64th on was heard through the last one, at the 64th track's level and
pan and on its bus, with its own sends dropped (bug 342). ADR 46 and 49
gave each track with effects, or reaching a latent bus, a chain of its
own in one of 64 places; past them, chains were handed back without a
word, so a track was heard late through a latent bus and lost its
plugins (bug 402), and of the chains on tracks sharing the last strip
only the first heard it. A project holds up to 1000 tracks
(`saw_core::MAX_TRACKS`). The user, 2026-12-23: "make sure that no
matter how many buses you send to, it plays on time."

More chain places alone would not do: a track past the 64th would still
share the last strip, so it could neither keep its own plugins nor be
worked ahead on its own. A cheaper lead than a chain would not either,
for the same reason.

## Decision

- **The track strip bank holds as many strips as a project holds tracks**
  (`LEVEL_SLOTS = saw_core::MAX_TRACKS`), and the tracks' chains have as
  many places. No track shares a strip, and no chain is refused for want
  of a place, so there is no limit below the project's own to tell the
  user about.
- **Buses keep their own 64** (`BUS_SLOTS = saw_core::MAX_BUSES`), no
  longer tied to the track bank. `ChannelStrips`, `PeaksSoFar` and
  `Meters` take their number of slots as a const parameter.
- **Work per frame follows what sounds, not the bank.** The strip bank
  mixes and clears up to the last strip written, and heads and meters
  only strips with a signal; a synth, drum kit or sample player walks its
  voices only up to the last one struck (`UsedUpTo`). The mark never
  comes down: once a 1000th track has sounded, the bank clears and mixes
  1000 strips until the engine is made again, which keeps every write
  path trivially covered. Each skipped term would add +0.0 (or raise a
  peak by nothing), so a project of 64 tracks or fewer renders byte for
  byte as before.
- **Plugin instruments stay at 64 at once,** and the one-note synth keeps
  its 64 voices (a pool by track, not by strip).

## Consequences

- Tracks past the 64th now have their own level, pan, bus, sends, meter
  and plugins (fixes 342 as well as 402).
- A chain costs about 60 KB (its own sources and a run's buffers), so a
  thousand tracks reaching a latent bus hold about 60 MB of chains.
- Each worked-ahead track costs the audio thread about 0.1 µs a frame in
  the test build: a thousand of them pass a frame's 20.8 µs at 48 kHz
  (bug 405).
- A load that puts on more than 256 stand-in chains at once still loses
  the rest (bug 403).

Amended by ADR 93: nothing sent to the engine is dropped any more, so the
last consequence (bug 403) no longer holds.
