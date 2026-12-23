import type { ClipId, ClipPlacement, Tick } from "../bridge";
import { repeatsOf } from "./clipLoop";
import { byStartTick, overlap, tickSpan, type TickRange, type TimeAxis } from "./geometry";
import { barOf, barsText } from "./noteText";

export interface ClipLabel {
  name: string;
  firstBar: number;
  lastBar: number;
}

export type DrawnBlock = ClipLabel & {
  left: number;
  width: number;
};

export type ClipBlock = DrawnBlock & {
  id: ClipId;
  missing: boolean;
};

export const NEW_CLIP = "New clip";
export const PROPOSED_CLIP = "Proposed clip";

function placedOn(name: string, span: TickRange, view: TimeAxis, ticksPerBar: number): DrawnBlock | null {
  const shown = overlap(span, view);
  if (!shown) return null;
  const { x: left, width } = tickSpan(shown, view);
  return {
    name,
    left,
    width,
    firstBar: barOf(span.startTick, { ticksPerBar }),
    lastBar: barOf(span.endTick - 1, { ticksPerBar }),
  };
}

const isMissing = (clip: ClipPlacement) => clip.kind === "missingAudio";

function blockOf(clip: ClipPlacement, view: TimeAxis, ticksPerBar: number): ClipBlock | null {
  const placed = placedOn(clip.name, clip, view, ticksPerBar);
  return placed && { id: clip.id, missing: isMissing(clip), ...placed };
}

export function clipBlocks(clips: readonly ClipPlacement[], view: TimeAxis, ticksPerBar: number): ClipBlock[] {
  return clips.flatMap((clip) => blockOf(clip, view, ticksPerBar) ?? []);
}

export const REPEATS = "Repeats of";

function repeatBlockOf(clip: ClipPlacement, view: TimeAxis, ticksPerBar: number): ClipBlock | null {
  const repeats = repeatsOf(clip);
  const placed = repeats && placedOn(`${REPEATS} \u201c${clip.name}\u201d`, repeats, view, ticksPerBar);
  return placed ? { id: clip.id, missing: isMissing(clip), ...placed } : null;
}

export function repeatBlocks(clips: readonly ClipPlacement[], view: TimeAxis, ticksPerBar: number): ClipBlock[] {
  return clips.flatMap((clip) => repeatBlockOf(clip, view, ticksPerBar) ?? []);
}

const WHOLE_IN_PERCENT = 100;

export const wholeSongInPercent = (lengthTicks: Tick): TimeAxis => ({ startTick: 0, endTick: lengthTicks, width: WHOLE_IN_PERCENT });

export const overviewBlocks = (clips: readonly ClipPlacement[], lengthTicks: Tick, ticksPerBar: number): ClipBlock[] =>
  clipBlocks(clips, wholeSongInPercent(lengthTicks), ticksPerBar);

export const drawnBlock = (drawn: TickRange, view: TimeAxis, ticksPerBar: number): DrawnBlock | null =>
  placedOn(NEW_CLIP, drawn, view, ticksPerBar);

export const proposedBlock = (proposed: TickRange, view: TimeAxis, ticksPerBar: number): DrawnBlock | null =>
  placedOn(PROPOSED_CLIP, proposed, view, ticksPerBar);

export const clipBlockName = ({ name, firstBar, lastBar }: ClipLabel) => `${name}, ${barsText(firstBar, lastBar)}`;

export const ITS_AUDIO_FILE_IS_MISSING = "its audio file is missing";

export const SILENT_UNTIL_ITS_FILE_IS_BACK = "Its audio file is missing or cannot be read, so it is silent. Put the file back in the project folder and open the project again.";

export const placedClipName = (block: ClipBlock) => (block.missing ? `${clipBlockName(block)}: ${ITS_AUDIO_FILE_IS_MISSING}` : clipBlockName(block));


export function gapsBetween(clips: readonly ClipPlacement[], lengthTicks: number): TickRange[] {
  const gaps: TickRange[] = [];
  let covered = 0;
  for (const clip of [...clips].sort(byStartTick)) {
    if (clip.startTick > covered) gaps.push({ startTick: covered, endTick: Math.min(clip.startTick, lengthTicks) });
    covered = Math.max(covered, clip.endTick, clip.loopEndTick);
  }
  if (covered < lengthTicks) gaps.push({ startTick: covered, endTick: lengthTicks });
  return gaps.filter((gap) => gap.startTick < gap.endTick);
}
