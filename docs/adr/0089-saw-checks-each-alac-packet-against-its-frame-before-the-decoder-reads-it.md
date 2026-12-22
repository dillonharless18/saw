# 89. SAW checks each ALAC packet against its frame before the decoder reads it

## Context

Set the Tone decodes a picked mp3, m4a, aac or mp4 example in SAW's own
process, through `symphonia`. A release build aborts on a panic
(`panic = "abort"`), so a decoder that panics on a packet ends SAW and
loses unsaved work; SAW cannot catch it. The ALAC decoder sizes its
frame from the track's settings and expects each packet to fit it.

Three ways to keep that out of SAW's process were weighed:

- decode examples in a helper process, as plugins are hosted: a second
  bundled program with its own signing, entitlements and wire format;
- leave ALAC out of the decoders SAW builds: m4a examples in Apple
  Lossless could no longer be picked;
- check each packet before the decoder sees it.

## Decision

- **The cookie is bounded.** An ALAC track whose settings state a frame
  length outside 1 to 65,536 frames a packet is refused before the
  decoder is made (`AlacCookie::of`).
- **Every packet is walked first.** `AlacCookie::packet_in_bounds` reads
  the packet's elements with symphonia's own `BitReaderLtr`, bit for bit
  as the locked decoder does, including the bodies of compressed elements,
  so each element's header is read where the decoder reads it. A packet
  is out of bounds when an element states more samples than the frame
  holds, or a predictor order not below its sample count. Such a packet is
  skipped, as symphonia's own damaged packets are. A walk that runs out of
  bits, or meets what the decoder refuses, lets the packet through: the
  decoder then stops at the same place.
- **The walk mirrors one decoder version.** Upgrading `symphonia` means
  reading the new `symphonia-codec-alac` against `alac.rs` again; a test
  fails when `Cargo.lock` moves that crate off 0.5.5.

## Consequences

- No example file reaches the ALAC decoder's unchecked indexing; a file
  with such packets is measured from its other packets.
- The other decoders (mp3, aac) run unchecked, as before.
- The check covers release builds, whose arithmetic wraps. A dev build
  checks overflow, so the decoder (and the walk) can still panic there on
  arithmetic; a dev build unwinds rather than aborts.
- A helper process stays the way to contain every decoder at once, if
  one of them is found to panic too.
