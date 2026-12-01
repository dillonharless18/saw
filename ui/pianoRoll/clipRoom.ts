import type { ClipView, NoteView, ProjectView } from "../bridge";
import type { NoteLike } from "./geometry";
import { barOf } from "./noteText";

export type Timeline = Pick<ProjectView, "lengthTicks" | "tracks">;

export interface Span {
  startTick: number;
  endTick: number;
}

export interface Room {
  back: number;
  ahead: number;
}

export interface ClipEdge {
  clip: ClipView;
  side: "start" | "end";
}

type Placed = Pick<NoteView, "clipId" | "trackId" | "startTick">;

const holds = (clip: ClipView, note: Placed) =>
  clip.id === note.clipId && clip.startTick <= note.startTick && note.startTick < clip.endTick;

export function clipHolding(note: Placed, timeline: Pick<ProjectView, "tracks">): ClipView | undefined {
  const clips = timeline.tracks.find((track) => track.id === note.trackId)?.clips ?? [];
  return clips.find((clip) => holds(clip, note));
}

const wholeProject = (timeline: Timeline): Span => ({ startTick: 0, endTick: timeline.lengthTicks });

function roomAmong<T extends NoteLike>(notes: readonly T[], spanOf: (note: T) => Span): Room {
  let back = -Infinity;
  let ahead = Infinity;
  for (const note of notes) {
    const span = spanOf(note);
    back = Math.max(back, span.startTick - note.startTick);
    ahead = Math.min(ahead, span.endTick - 1 - note.startTick);
  }
  return { back, ahead };
}

export const roomWithin = (notes: readonly NoteLike[], span: Span): Room => roomAmong(notes, () => span);

export const roomToMove = (notes: readonly (NoteLike & Placed)[], timeline: Timeline): Room =>
  roomAmong(notes, (note) => clipHolding(note, timeline) ?? wholeProject(timeline));

function edgeOf(note: Placed, deltaTicks: number, timeline: Timeline): ClipEdge | null {
  const clip = clipHolding(note, timeline);
  if (!clip) return null;
  const landing = note.startTick + deltaTicks;
  if (landing < clip.startTick) return { clip, side: "start" };
  if (landing >= clip.endTick) return { clip, side: "end" };
  return null;
}

export function edgeCrossed(notes: readonly Placed[], deltaTicks: number, timeline: Timeline): ClipEdge | null {
  for (const note of notes) {
    const edge = edgeOf(note, deltaTicks, timeline);
    if (edge) return edge;
  }
  return null;
}

const barOfEdge = ({ clip, side }: ClipEdge, ticksPerBar: number) =>
  side === "end" ? `ends at bar ${barOf(clip.endTick - 1, { ticksPerBar })}` : `starts at bar ${barOf(clip.startTick, { ticksPerBar })}`;

export const leavingTheClipWords = (edge: ClipEdge, ticksPerBar: number) =>
  `a note would leave the clip “${edge.clip.name}”, which ${barOfEdge(edge, ticksPerBar)}.`;
