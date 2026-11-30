import type { ClipId, EditCommand, Tick } from "./bridge";
import { barOf } from "./pianoRoll/noteText";

export const splitAtThePlayhead = (clipId: ClipId, playheadTick: Tick, ticksPerBar: Tick): EditCommand => ({
  type: "splitClip",
  clipId,
  bar: barOf(playheadTick, { ticksPerBar }),
});
