import type { ClipId, ClipView, ResizeClip, Tick, WaveformSource } from "../bridge";
import { clamp } from "./extent";
import type { TimeAxis } from "./geometry";

export interface Edges {
  startTick: Tick;
  endTick: Tick;
}

export interface Resizing extends Edges {
  clipId: ClipId;
}

type Placed = Pick<ClipView, "startTick" | "lengthTicks" | "endTick"> & Partial<Pick<ClipView, "waveform">>;

const fullEnd = (clip: Placed): Tick => clip.startTick + clip.lengthTicks;

const atAnEndItHas = (clip: Placed, endTick: Tick) => endTick === clip.endTick || endTick === fullEnd(clip);

const firstBarLineAfter = (tick: Tick, ticksPerBar: Tick): Tick => (Math.floor(tick / ticksPerBar) + 1) * ticksPerBar;

const lastBarLineBefore = (tick: Tick, ticksPerBar: Tick): Tick => (Math.ceil(tick / ticksPerBar) - 1) * ticksPerBar;

const ticksDragged = (travelPx: number, axis: TimeAxis): Tick => (travelPx * (axis.endTick - axis.startTick)) / axis.width;

const nearestBarLine = (tick: Tick, ticksPerBar: Tick): Tick => Math.round(tick / ticksPerBar) * ticksPerBar;

const ticksOfFrames = (frames: number, waveform: WaveformSource): Tick => Math.round(frames / waveform.framesATick);

const endItsAudioReaches = ({ startTick, waveform }: Placed, ticksPerBar: Tick): Tick =>
  waveform ? firstBarLineAtOrAfter(startTick + ticksOfFrames(waveform.endFrame - waveform.firstFrame, waveform), ticksPerBar) : Infinity;

const startOfItsAudio = ({ startTick, waveform }: Placed): Tick =>
  waveform ? startTick - ticksOfFrames(waveform.firstFrame - waveform.sourceStartFrame, waveform) : 0;

const firstBarLineAtOrAfter = (tick: Tick, ticksPerBar: Tick): Tick => Math.ceil(tick / ticksPerBar) * ticksPerBar;

export function resizedEnd(clip: Placed, travelPx: number, axis: TimeAxis, ticksPerBar: Tick, lengthTicks: Tick): Tick {
  const shortest = firstBarLineAfter(clip.startTick, ticksPerBar);
  const longest = Math.min(lengthTicks, Math.max(clip.endTick, endItsAudioReaches(clip, ticksPerBar)));
  return clamp(nearestBarLine(clip.endTick + ticksDragged(travelPx, axis), ticksPerBar), shortest, Math.max(shortest, longest));
}

export function resizedStart(clip: Placed, travelPx: number, axis: TimeAxis, ticksPerBar: Tick): Tick {
  const latest = Math.max(0, lastBarLineBefore(clip.endTick, ticksPerBar));
  const earliest = Math.max(0, Math.min(clip.startTick, startOfItsAudio(clip)));
  return clamp(nearestBarLine(clip.startTick + ticksDragged(travelPx, axis), ticksPerBar), earliest, latest);
}

export function resizeDrop(clip: Pick<ClipView, "id"> & Placed, { startTick, endTick }: Edges): ResizeClip | null {
  const endKept = atAnEndItHas(clip, endTick);
  if (endKept && startTick === clip.startTick) return null;
  return { type: "resizeClip", clipId: clip.id, startTick, endTick: endKept ? fullEnd(clip) : endTick };
}

const startMoved = (waveform: WaveformSource | null, ticks: Tick): WaveformSource | null =>
  waveform && { ...waveform, firstFrame: Math.max(waveform.sourceStartFrame, waveform.firstFrame + ticks * waveform.framesATick) };

const resizedTo = (clip: ClipView, { startTick, endTick }: Edges): ClipView => ({
  ...clip,
  startTick,
  lengthTicks: endTick - startTick,
  endTick,
  waveform: startMoved(clip.waveform, startTick - clip.startTick),
});

export function clipsWhileResizing(clips: readonly ClipView[], resizing: Resizing | null): readonly ClipView[] {
  if (!resizing) return clips;
  return clips.map((clip) => (clip.id === resizing.clipId ? resizedTo(clip, resizing) : clip));
}
