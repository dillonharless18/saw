import type { ClipId, ClipView } from "../bridge";
import { overlap, tickSpan, type TimeAxis } from "./geometry";
import { barOf, barsText } from "./noteText";

export interface ClipLabel {
  name: string;
  firstBar: number;
  lastBar: number;
}

export interface ClipBlock extends ClipLabel {
  id: ClipId;
  left: number;
  width: number;
}

function blockOf(clip: ClipView, view: TimeAxis, ticksPerBar: number): ClipBlock | null {
  const shown = overlap(clip, view);
  if (!shown) return null;
  const { x: left, width } = tickSpan(shown, view);
  return {
    id: clip.id,
    name: clip.name,
    left,
    width,
    firstBar: barOf(clip.startTick, { ticksPerBar }),
    lastBar: barOf(clip.endTick - 1, { ticksPerBar }),
  };
}

export function clipBlocks(clips: readonly ClipView[], view: TimeAxis, ticksPerBar: number): ClipBlock[] {
  return clips.flatMap((clip) => blockOf(clip, view, ticksPerBar) ?? []);
}

export const clipBlockName = ({ name, firstBar, lastBar }: ClipLabel) => `${name}, ${barsText(firstBar, lastBar)}`;
