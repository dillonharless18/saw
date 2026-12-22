import { isAudioTrack, type NoteView, type ProjectLens, type ProjectView, type TrackView } from "../bridge";
import { isKitTrack } from "../tracks";
import { voiceLeadingCheck } from "./counterpoint/check";
import { LENS_DEFAULT, RULE_IDS, RULE_NAMES, rulesFor, type RuleId } from "./counterpoint/rules";
import { voicesOf } from "./counterpoint/voices";
import { schemataLeftOut } from "./galant/run";
import { bpmWorded, lensOf, NO_LENS, type BpmRange, type Feel, type Lens } from "./lenses";
import { meterOf } from "./lyricStressRun";
import { plural } from "./toldWords";

export interface FlagsChanged {
  track: string;
  rule: RuleId;
  now: number;
  then: number;
}

export interface LensPreview {
  voiceLeading: string[];
  schemata: string;
  tempoAndFeel: string[];
}

const PERCENT = 100;
const OFFBEAT_FROM = 42;
const OFFBEAT_TO = 72;
const SWUNG_FROM = 58;
const OFFBEATS_TO_READ = 4;

const notesOf = (project: ProjectView, track: TrackView): NoteView[] => project.notes.filter((note) => note.trackId === track.id);

const pitchedTracks = (project: ProjectView): TrackView[] => project.tracks.filter((track) => !isAudioTrack(track) && !isKitTrack(project, track));

function flagsByRule(project: ProjectView, track: TrackView, lens: ProjectLens): Map<RuleId, number> {
  const voices = voicesOf([{ id: track.id, name: track.name, notes: notesOf(project, track) }]);
  const { rules } = rulesFor(LENS_DEFAULT, lens);
  const found = voiceLeadingCheck({ voices, meter: meterOf(project), keyRoot: project.key?.root ?? null, rules });
  return new Map(RULE_IDS.map((rule) => [rule, found.filter((each) => each.rule === rule).length]));
}

export function voiceLeadingDifference(project: ProjectView, then: ProjectLens): FlagsChanged[] {
  return pitchedTracks(project)
    .filter((track) => notesOf(project, track).length > 0)
    .flatMap((track) => {
      const now = flagsByRule(project, track, project.lens);
      const after = flagsByRule(project, track, then);
      return RULE_IDS.map((rule) => ({ track: track.name, rule, now: now.get(rule) ?? 0, then: after.get(rule) ?? 0 })).filter((each) => each.now !== each.then);
    });
}

export function flagsChangedWorded({ track, rule, now, then }: FlagsChanged): string {
  const count = Math.abs(now - then);
  const flags = plural(count, `${RULE_NAMES[rule]} flag`);
  const one = count === 1;
  return then < now ? `${track}: ${flags} ${one ? "goes" : "go"} away.` : `${track}: ${flags} ${one ? "appears" : "appear"}.`;
}

const median = (values: readonly number[]): number => {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
};

const notesNotAudio = (project: ProjectView): NoteView[] => {
  const notAudio = new Set(project.tracks.filter((track) => !isAudioTrack(track)).map((track) => track.id));
  return project.notes.filter((note) => notAudio.has(note.trackId));
};

export function songFeel(project: ProjectView): Feel | null {
  const offbeats = notesNotAudio(project)
    .map((note) => ((note.startTick % project.ticksPerBeat) / project.ticksPerBeat) * PERCENT)
    .filter((percent) => percent >= OFFBEAT_FROM && percent <= OFFBEAT_TO);
  if (offbeats.length < OFFBEATS_TO_READ) return null;
  return median(offbeats) >= SWUNG_FROM ? "swung" : "straight";
}

const within = (bpm: number, { low, high }: BpmRange): boolean => bpm >= low && bpm <= (high ?? Infinity);

function tempoLine(project: ProjectView, tempo: readonly BpmRange[] | undefined): string[] {
  if (tempo === undefined) return [];
  const bpm = Math.round(project.tempoBpm);
  return tempo.some((range) => within(project.tempoBpm, range))
    ? [`Your song's ${bpm} bpm fits this groove's ${bpmWorded(tempo)}.`]
    : [`Your song is at ${bpm} bpm; this groove runs at ${bpmWorded(tempo)}: Claude will suggest a tempo, never change it on its own.`];
}

function feelLine(project: ProjectView, feel: Feel | undefined): string[] {
  const songs = songFeel(project);
  if (feel === undefined || songs === null || songs === feel) return [];
  return [`Your song's 8ths are ${songs}; this groove is ${feel}: Claude will suggest the change, never make it on its own.`];
}

function tempoAndFeel(project: ProjectView, lens: Lens): string[] {
  const groove = lens.parts.find((part) => part.kind === "groove");
  if (groove === undefined) return ["No Groove & drums part, so tempo and feel are left to the song."];
  const lines = [...tempoLine(project, groove.beat.tempo), ...feelLine(project, groove.beat.feel)];
  return lines.length > 0 ? lines : ["Nothing in this groove's tempo or feel differs from your song."];
}

const schemataWorded = (project: ProjectView, then: ProjectLens): string => {
  const offered = schemataLeftOut(then) === null;
  const asNow = offered === (schemataLeftOut(project.lens) === null) ? ", as now" : "";
  return `Galant schemata: ${offered ? "offered" : "not offered"}${asNow}.`;
};

function voiceLeadingWorded(project: ProjectView, then: ProjectLens): string[] {
  if (!pitchedTracks(project).some((track) => notesOf(project, track).length > 0)) return ["No notes to check voice leading on yet."];
  const changed = voiceLeadingDifference(project, then);
  return changed.length === 0 ? ["No voice-leading flags change."] : changed.map(flagsChangedWorded);
}

export function lensPreview(project: ProjectView, then: ProjectLens): LensPreview {
  const lens = lensOf(then);
  return {
    voiceLeading: voiceLeadingWorded(project, then),
    schemata: schemataWorded(project, then),
    tempoAndFeel: lens === NO_LENS ? ["No lens, so tempo and feel are left to the song."] : tempoAndFeel(project, lens),
  };
}
