import type { AddNote, ClipId, ClipView, CreateClip, EditCommand, HandStep, ProjectView, Tick, TrackId } from "./bridge";
import { commandStep } from "./handStep";
import { gapsBetween } from "./pianoRoll/clipBlocks";
import type { Span } from "./pianoRoll/clipRoom";
import { barOf } from "./pianoRoll/noteText";

export const splitAtThePlayhead = (clipId: ClipId, playheadTick: Tick, ticksPerBar: Tick): EditCommand => ({
  type: "splitClip",
  clipId,
  bar: barOf(playheadTick, { ticksPerBar }),
});

export const emptyClipOver = (trackId: TrackId, { startTick, endTick }: Span): CreateClip => ({
  type: "createClip",
  trackId,
  startTick,
  endTick,
  name: "",
});

const reachesAGap = ({ startTick, endTick }: Span, clips: readonly ClipView[]) =>
  gapsBetween(clips, endTick).some((gap) => gap.endTick > startTick);

const fillsFor = (trackId: TrackId, span: Span, clips: readonly ClipView[]): EditCommand[] =>
  reachesAGap(span, clips) ? [{ type: "fillGaps", trackId, ...span }] : [];

const endOf = (add: AddNote): Tick => add.startTick + add.durationTicks;

export function noteStep(add: AddNote, clips: readonly ClipView[]): HandStep {
  const fills = fillsFor(add.trackId, { startTick: add.startTick, endTick: endOf(add) }, clips);
  if (fills.length === 0) return commandStep(add);
  return { type: "commands", commands: [...fills, add] };
}

const spanInTheProject = (adds: readonly AddNote[], lengthTicks: Tick): Span => ({
  startTick: Math.min(...adds.map((add) => add.startTick)),
  endTick: Math.min(lengthTicks, Math.max(...adds.map(endOf))),
});

export function oneEditOfNotes(adds: readonly AddNote[], clips: readonly ClipView[], lengthTicks: Tick): HandStep {
  const [first] = adds;
  const fills = first === undefined ? [] : fillsFor(first.trackId, spanInTheProject(adds, lengthTicks), clips);
  return { type: "commands", commands: [...fills, ...adds] };
}

const NO_CLIPS: readonly ClipView[] = [];

export const clipsOf = (project: Pick<ProjectView, "tracks"> | null, trackId: TrackId): readonly ClipView[] =>
  project?.tracks.find((track) => track.id === trackId)?.clips ?? NO_CLIPS;

export const clipOnTrack = (
  project: Pick<ProjectView, "tracks"> | null,
  trackId: TrackId | null,
  clipId: ClipId | null,
): ClipView | undefined => (trackId === null ? undefined : clipsOf(project, trackId).find((clip) => clip.id === clipId));

export const isPlaced = (project: Pick<ProjectView, "tracks">, clipId: ClipId): boolean =>
  project.tracks.some((track) => track.clips.some((clip) => clip.id === clipId));
