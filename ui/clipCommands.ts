import type { AddNote, ClipId, ClipView, EditCommand, HandStep, ProjectView, Tick, TrackId } from "./bridge";
import { commandStep } from "./handStep";
import { gapsBetween } from "./pianoRoll/clipBlocks";
import type { Span } from "./pianoRoll/clipRoom";
import { barOf } from "./pianoRoll/noteText";

export const splitAtThePlayhead = (clipId: ClipId, playheadTick: Tick, ticksPerBar: Tick): EditCommand => ({
  type: "splitClip",
  clipId,
  bar: barOf(playheadTick, { ticksPerBar }),
});

const reachesAGap = ({ startTick, endTick }: Span, clips: readonly ClipView[]) =>
  gapsBetween(clips, endTick).some((gap) => gap.endTick > startTick);

export function noteStep(add: AddNote, clips: readonly ClipView[]): HandStep {
  const plays = { startTick: add.startTick, endTick: add.startTick + add.durationTicks };
  if (!reachesAGap(plays, clips)) return commandStep(add);
  return { type: "commands", commands: [{ type: "fillGaps", trackId: add.trackId, ...plays }, add] };
}

const NO_CLIPS: readonly ClipView[] = [];

export const clipsOf = (project: Pick<ProjectView, "tracks"> | null, trackId: TrackId): readonly ClipView[] =>
  project?.tracks.find((track) => track.id === trackId)?.clips ?? NO_CLIPS;
