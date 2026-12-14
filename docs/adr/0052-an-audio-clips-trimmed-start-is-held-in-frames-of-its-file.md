# 52. An audio clip's trimmed start is held in frames of its file

## Context

ADR 29 put a clip's trimmed start on its placement as `offset_ticks`,
and clips ticket 57 used it for the second part of a split audio clip.
The engine turned those ticks into frames of the file at today's tempo.
Audio plays at its own speed and clips stay on their bars (clips 61), so
a tempo change moved a trimmed clip's start to another place in its
audio, and a clip playing through the change jumped there (bugs 80).
Held in ticks, a split's two parts met on the same sample at any tempo;
held in frames, a trimmed start stays where it was put. Both cannot
hold. The user chose frames for now (2026-12-13); bugs 105 looks again,
against how other DAWs do it.

## Decision

- **The trim is part of the audio source.** `AudioSource` holds
  `trimmed_frames`, at the file's own rate: the clip plays from
  `start_frame + trimmed_frames` to `start_frame + frames`. A start
  moved into the silence past its audio keeps the whole trim, beyond
  `frames`, so moving it back gives back exactly as much.
- **An audio placement's `offset_ticks` stays 0.** Any change that would
  give one an offset (a start moved later, a split, a clip moved or
  resized over another's start or middle) has that offset turned into
  frames at today's tempo where `restore_clips` applies it, so one
  `RestoreClips` still carries both and one undo puts both back. The
  clip's ticks run from 0 and every tick rule of ADR 29 is unchanged.
- **Starting earlier gives back frames.** A start moved earlier by some
  ticks gives back those ticks in frames at today's tempo, and is
  refused past `trimmed_frames` as before. A trim and its reverse at one
  tempo cancel exactly.
- **The page still gets ticks.** A clip's `offsetTicks` for audio is its
  trim in whole ticks at today's tempo, rounded down, so dragging its
  start back stops where its audio starts.
- **Saved as version 9.** An audio clip writes `trimmed_frames` when it
  is not 0, and a file whose trim reaches past the last frame a clip can
  be placed at is damaged. A file from before 9 opens with each audio
  placement's offset turned into frames at that file's own tempo, so it
  sounds as it did. A build from before refuses a version 9 file rather
  than play its trims from the wrong place.

## Consequences

- A trimmed audio clip starts at the same moment of its audio at any
  tempo, and a clip playing through a tempo change reads on with no
  jump, as an untrimmed one already did.
- After a tempo change a split's two parts no longer meet: at a slower
  tempo the first part plays on into audio the second then plays again,
  at a faster one some audio between them is skipped. This reverses
  what clips 57 promised.
- No split or trim of an audio clip can reach "further than a project
  can hold" any more; the check stays for safety.
