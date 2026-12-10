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

const roomIn = (span: Span, note: Pick<NoteLike, "startTick">): Room => ({
  back: span.startTick - note.startTick,
  ahead: span.endTick - 1 - note.startTick,
});

function roomAmong<T extends NoteLike>(notes: readonly T[], spanOf: (note: T) => Span): Room {
  let back = -Infinity;
  let ahead = Infinity;
  for (const note of notes) {
    const room = roomIn(spanOf(note), note);
    back = Math.max(back, room.back);
    ahead = Math.min(ahead, room.ahead);
  }
  return { back, ahead };
}

export const roomWithin = (notes: readonly NoteLike[], span: Span): Room => roomAmong(notes, () => span);

export const roomToMove = (notes: readonly (NoteLike & Placed)[], timeline: Timeline): Room =>
  roomAmong(notes, (note) => clipHolding(note, timeline) ?? wholeProject(timeline));

function edgeOf(note: Placed, deltaTicks: number, timeline: Timeline): ClipEdge | null {
  const clip = clipHolding(note, timeline);
  if (!clip) return null;
  const room = roomIn(clip, note);
  if (deltaTicks < room.back) return { clip, side: "start" };
  if (deltaTicks > room.ahead) return { clip, side: "end" };
  return null;
}

export function edgeCrossed(notes: readonly Placed[], deltaTicks: number, timeline: Timeline): ClipEdge | null {
  for (const note of notes) {
    const edge = edgeOf(note, deltaTicks, timeline);
    if (edge) return edge;
  }
  return null;
}

export const edgeTick = ({ clip, side }: ClipEdge) => (side === "end" ? clip.endTick : clip.startTick);

const barOfEdge = ({ clip, side }: ClipEdge, ticksPerBar: number) =>
  side === "end" ? `ends at bar ${barOf(clip.endTick - 1, { ticksPerBar })}` : `starts at bar ${barOf(clip.startTick, { ticksPerBar })}`;

const theClipCalled = (name: string, unnamed = "its clip") => (name === "" ? unnamed : `the clip \u201c${name}\u201d`);

const isCutByTheProjectEnd = (clip: ClipView) => clip.startTick + clip.lengthTicks > clip.endTick;

export const PAST_THE_PROJECT_END = "a note would start beyond the end of the project. Make the project longer first.";

export function edgeCrossedWords(edge: ClipEdge, ticksPerBar: number): string {
  if (edge.side === "end" && isCutByTheProjectEnd(edge.clip)) return PAST_THE_PROJECT_END;
  return `a note would leave ${theClipCalled(edge.clip.name)}, which ${barOfEdge(edge, ticksPerBar)}.`;
}

export const HELD_AT_AN_EDGE = "Notes stay in";

export function heldAtEdgeWords(edge: ClipEdge, ticksPerBar: number): string {
  const where = barOfEdge(edge, ticksPerBar);
  if (edge.side === "end" && isCutByTheProjectEnd(edge.clip)) {
    return `${HELD_AT_AN_EDGE} the project, which ${where}. Make the project longer to move them further.`;
  }
  return `${HELD_AT_AN_EDGE} ${theClipCalled(edge.clip.name, "their clip")}, which ${where}. Resize the clip to move them further.`;
}
