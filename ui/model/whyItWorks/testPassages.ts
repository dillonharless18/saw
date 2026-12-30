import type { NoteView, ProjectView } from "../../bridge";
import { pitchesOf } from "../../testing/chordsForTests";
import { emptyProject, track } from "../../testing/fakeBridge";

export const BEAT = emptyProject.ticksPerBeat;
export const BAR = emptyProject.ticksPerBar;
export const HALF_BEAT = BEAT / 2;
export const KEYS = 1;
export const BASS = 2;
export const IN_C = { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] } as ProjectView["key"];
export const IN_A_MINOR = { root: 9, scale: "minor", pitchClasses: [9, 11, 0, 2, 4, 5, 7] } as ProjectView["key"];

let nextId = 1;

export const noteOn = (trackId: number, pitch: number, startTick: number, durationTicks: number): NoteView => ({
  clipId: trackId,
  noteId: nextId++,
  trackId,
  pitch,
  startTick,
  durationTicks,
  velocity: 90,
  lyric: "",
});

export const struck = (trackId: number, names: string, startTick: number, durationTicks = BAR): NoteView[] =>
  pitchesOf(names).map((pitch) => noteOn(trackId, pitch, startTick, durationTicks));

export const barsOf = (trackId: number, ...chords: readonly string[]): NoteView[] => chords.flatMap((names, at) => struck(trackId, names, at * BAR));

export const line = (trackId: number, names: string, fromTick: number, durationTicks = BEAT): NoteView[] =>
  pitchesOf(names).map((pitch, at) => noteOn(trackId, pitch, fromTick + at * durationTicks, durationTicks));

export const songOf = (notes: readonly NoteView[], key: ProjectView["key"] = IN_C): ProjectView => ({
  ...emptyProject,
  lengthBars: 8,
  lengthTicks: 8 * BAR,
  key,
  tracks: [track(KEYS, "Keys"), track(BASS, "Bass")],
  trackId: KEYS,
  notes: [...notes],
});
