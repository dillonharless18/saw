import type { NoteView, ProjectView, TrackView } from "../bridge";
import { invalidInput, type Checked } from "./toolRequests";

export const WHOLE_TRACK = 0;

export interface Bars {
  track: string;
  startBar: number;
  endBar: number;
}

export interface BarRefusals {
  unnamedTrack: string;
  onlyOneBar: string;
}

type TrackTicks = Pick<TrackBars, "track" | "fromTick" | "toTick">;

export interface TrackBars {
  track: TrackView;
  startBar: number;
  endBar: number;
  fromTick: number;
  toTick: number;
}

const isBar = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= WHOLE_TRACK;

export function barRangeAsked(input: unknown, refusals: BarRefusals): Checked<Bars> {
  const { track, start_bar: startBar, end_bar: endBar } = (input ?? {}) as Record<string, unknown>;
  if (typeof track !== "string" || track.trim() === "") return invalidInput(refusals.unnamedTrack);
  if (!isBar(startBar) || !isBar(endBar)) return invalidInput("start_bar and end_bar must be bars counted from 1, or both 0 for the whole track.");
  if ((startBar === WHOLE_TRACK) !== (endBar === WHOLE_TRACK)) return invalidInput(refusals.onlyOneBar);
  if (endBar < startBar) return invalidInput("end_bar must not come before start_bar.");
  return { request: { track, startBar, endBar } };
}

export function barSpanIn(project: ProjectView, bars: Bars): Checked<TrackBars> {
  const track = project.tracks.find((each) => each.name === bars.track);
  if (!track) return invalidInput(`there is no track named ${bars.track}. Name a track exactly as listed.`);
  if (bars.startBar > project.lengthBars) return invalidInput(`the song has ${project.lengthBars} bars, so bar ${bars.startBar} is past its end.`);
  const startBar = bars.startBar === WHOLE_TRACK ? 1 : bars.startBar;
  const endBar = bars.startBar === WHOLE_TRACK ? project.lengthBars : Math.min(bars.endBar, project.lengthBars);
  return { request: { track, startBar, endBar, fromTick: (startBar - 1) * project.ticksPerBar, toTick: endBar * project.ticksPerBar } };
}

export function spansIn(project: ProjectView, tracks: readonly string[], startBar: number, endBar: number): Checked<TrackBars[]> {
  const spans: TrackBars[] = [];
  for (const track of tracks) {
    const span = barSpanIn(project, { track, startBar, endBar });
    if ("refusal" in span) return span;
    spans.push(span.request);
  }
  return { request: spans };
}

export const notesIn = (project: ProjectView, { track, fromTick, toTick }: TrackTicks): NoteView[] =>
  project.notes.filter((note) => note.trackId === track.id && note.startTick + note.durationTicks > fromTick && note.startTick < toTick);
