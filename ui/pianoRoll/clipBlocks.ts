import type { ClipId, ClipView } from "../bridge";
import { tickToX, type TimeAxis } from "./geometry";
import { barsText } from "./noteText";

export interface ClipBars {
  firstBar: number;
  lastBar: number;
}

export interface ClipBlock extends ClipBars {
  id: ClipId;
  left: number;
  width: number;
}

const barAt = (tick: number, ticksPerBar: number) => Math.floor(tick / ticksPerBar) + 1;

function blockOf(clip: ClipView, view: TimeAxis, ticksPerBar: number, lengthTicks: number): ClipBlock | null {
  const endTick = Math.min(clip.startTick + clip.lengthTicks, lengthTicks);
  const shownFrom = Math.max(clip.startTick, view.startTick);
  const shownTo = Math.min(endTick, view.endTick);
  if (shownTo <= shownFrom) return null;
  const left = tickToX(shownFrom, view);
  return {
    id: clip.id,
    left,
    width: tickToX(shownTo, view) - left,
    firstBar: barAt(clip.startTick, ticksPerBar),
    lastBar: barAt(endTick - 1, ticksPerBar),
  };
}

export function clipBlocks(clips: readonly ClipView[], view: TimeAxis, ticksPerBar: number, lengthTicks: number): ClipBlock[] {
  return clips.flatMap((clip) => blockOf(clip, view, ticksPerBar, lengthTicks) ?? []);
}

export const clipBlockName = ({ firstBar, lastBar }: ClipBars) => `Clip, ${barsText(firstBar, lastBar)}`;
