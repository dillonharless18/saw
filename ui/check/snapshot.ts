import type { ClipView, NoteView, ProjectView, TrackView } from "../bridge";

export interface NoteSeen {
  pitch: number;
  start: number;
  length: number;
  velocity: number;
  lyric: string;
}

export interface ClipSeen {
  id: number;
  name: string;
  start: number;
  end: number;
}

export interface TrackSeen {
  id: number;
  name: string;
  sound: string;
  plugin: string | null;
  volume: number;
  pan: number;
  muted: boolean;
  shownOnOthers: boolean;
  showsOthers: boolean;
  clips: ClipSeen[];
  notes: NoteSeen[];
}

export interface KeySeen {
  root: number;
  scale: string;
  pitchClasses: number[];
}

export interface Snapshot {
  lengthBars: number;
  ticksPerBar: number;
  tempoBpm: number;
  key: KeySeen | null;
  othersShown: boolean;
  proposalOpen: boolean;
  clickVolume: number;
  tracks: TrackSeen[];
}

const noteSeen = ({ pitch, startTick, durationTicks, velocity, lyric }: NoteView): NoteSeen => ({ pitch, start: startTick, length: durationTicks, velocity, lyric });

const clipSeen = ({ id, name, startTick, endTick }: ClipView): ClipSeen => ({ id, name, start: startTick, end: endTick });

const inPlayingOrder = (a: NoteSeen, b: NoteSeen) => a.start - b.start || a.pitch - b.pitch || a.length - b.length;

const trackSeen = (track: TrackView, notes: readonly NoteView[]): TrackSeen => ({
  id: track.id,
  name: track.name,
  sound: track.sound,
  plugin: track.plugin,
  volume: track.volume,
  pan: track.pan,
  muted: track.muted,
  shownOnOthers: track.shownOnOthers,
  showsOthers: track.showsOthers,
  clips: track.clips.map(clipSeen).sort((a, b) => a.start - b.start),
  notes: notes.filter((note) => note.trackId === track.id).map(noteSeen).sort(inPlayingOrder),
});

export const snapshotOf = (project: ProjectView, clickVolume: number): Snapshot => ({
  lengthBars: project.lengthBars,
  ticksPerBar: project.ticksPerBar,
  tempoBpm: project.tempoBpm,
  key: project.key && { root: project.key.root, scale: project.key.scale, pitchClasses: [...project.key.pitchClasses] },
  othersShown: project.othersShown,
  proposalOpen: project.proposal !== null,
  clickVolume,
  tracks: project.tracks.map((track) => trackSeen(track, project.notes)),
});
