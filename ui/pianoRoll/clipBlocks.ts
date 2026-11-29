import type { ClipId, ClipView } from "../bridge";
import { tickToX, type TimeAxis } from "./geometry";
import { barsText } from "./noteText";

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

const barAt = (tick: number, ticksPerBar: number) => Math.floor(tick / ticksPerBar) + 1;

function blockOf(clip: ClipView, view: TimeAxis, ticksPerBar: number): ClipBlock | null {
  const shownFrom = Math.max(clip.startTick, view.startTick);
  const shownTo = Math.min(clip.endTick, view.endTick);
  if (shownTo <= shownFrom) return null;
  const left = tickToX(shownFrom, view);
  return {
    id: clip.id,
    name: clip.name,
    left,
    width: tickToX(shownTo, view) - left,
    firstBar: barAt(clip.startTick, ticksPerBar),
    lastBar: barAt(clip.endTick - 1, ticksPerBar),
  };
}

export function clipBlocks(clips: readonly ClipView[], view: TimeAxis, ticksPerBar: number): ClipBlock[] {
  return clips.flatMap((clip) => blockOf(clip, view, ticksPerBar) ?? []);
}

export const clipBlockName = ({ name, firstBar, lastBar }: ClipLabel) => `${name}, ${barsText(firstBar, lastBar)}`;
