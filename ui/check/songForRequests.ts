import type { AddNote, Bridge, EditCommand, FoundPlugin, ProjectView, TrackId } from "../bridge";
import { commandsStep, sendHandStep } from "../handStep";
import { BASS, CHORDS, DRUMS, LEAD } from "./requests";
import { freshProject, lastTrack, sure } from "./steps";

export const START_SONG = "requests-start";
const BARS_OF_MUSIC = 8;
const BARS = 10;
const TEMPO = 100;
const C_MAJOR = { root: 0, scale: "major" };
const KICK = 36;
const SNARE = 38;
const CLOSED_HAT = 42;
const BEATS = 4;
const EIGHTHS = 8;
const BASS_ROOTS = [36, 43, 45, 41];
const TRIADS = [
  [60, 64, 67],
  [59, 62, 67],
  [57, 60, 64],
  [57, 60, 65],
];
const TUNE = [
  [64, 65, 67, 65],
  [62, 65, 67, 71],
  [64, 67, 69, 67],
  [65, 64, 62, 60],
];
const EMPTY_CLIP = "Empty";

type NoteAt = Omit<AddNote, "type" | "trackId">;

interface Part {
  name: string;
  sound: string;
  notes: (bar: number, beat: number) => NoteAt[];
}

const eachBar = (each: (at: number, bar: number) => NoteAt[]) => (bar: number) =>
  Array.from({ length: BARS_OF_MUSIC }, (_, at) => each(at, bar)).flat();

const hit = (pitch: number, startTick: number, durationTicks: number, velocity: number): NoteAt => ({ pitch, startTick, durationTicks, velocity });

const drums = (bar: number, beat: number) =>
  eachBar((at) => [
    hit(KICK, at * bar, beat / 2, 100),
    hit(KICK, at * bar + 2 * beat, beat / 2, 100),
    hit(SNARE, at * bar + beat, beat / 2, 90),
    hit(SNARE, at * bar + 3 * beat, beat / 2, 90),
    ...Array.from({ length: EIGHTHS }, (_, eighth) => hit(CLOSED_HAT, at * bar + (eighth * beat) / 2, beat / 4, 70)),
  ])(bar);

const ofTheFour = <T,>(list: readonly T[], at: number): T => list[at % list.length]!;

const bass = (bar: number, beat: number) =>
  eachBar((at) => Array.from({ length: BEATS }, (_, onBeat) => hit(ofTheFour(BASS_ROOTS, at), at * bar + onBeat * beat, beat, 95)))(bar);

const chords = (bar: number) => eachBar((at) => ofTheFour(TRIADS, at).map((pitch) => hit(pitch, at * bar, bar, 80)))(bar);

const tune = (bar: number, beat: number) =>
  eachBar((at) => ofTheFour(TUNE, at).map((pitch, onBeat) => hit(pitch, at * bar + onBeat * beat, beat, 100)))(bar);

const PARTS: readonly Part[] = [
  { name: DRUMS, sound: "drums", notes: drums },
  { name: BASS, sound: "bass", notes: bass },
  { name: CHORDS, sound: "synth", notes: chords },
  { name: LEAD, sound: "lead", notes: tune },
];

export interface SongMaker {
  bridge: Bridge;
  show: (project: ProjectView) => void;
  wait: (ms: number) => Promise<void>;
}

const SCANNED_WITHIN_MS = 30_000;
const LOOK_EVERY_MS = 250;

async function instrumentsFound(maker: SongMaker): Promise<FoundPlugin[]> {
  let told = await maker.bridge.plugins();
  for (let waited = 0; told.scanning && waited < SCANNED_WITHIN_MS; waited += LOOK_EVERY_MS) {
    await maker.wait(LOOK_EVERY_MS);
    told = await maker.bridge.plugins();
  }
  return told.found;
}

export const applesInstrument = (found: readonly FoundPlugin[]): FoundPlugin | undefined =>
  found.find((plugin) => /dls/i.test(plugin.name)) ?? found.find((plugin) => /apple/i.test(plugin.maker)) ?? found.at(0);

async function stepped(maker: SongMaker, commands: EditCommand[]): Promise<ProjectView> {
  const { project } = await sendHandStep(maker.bridge, commandsStep(commands));
  maker.show(project);
  return project;
}

async function trackFor(maker: SongMaker, part: Part, project: ProjectView): Promise<TrackId> {
  const { project: added } = await sendHandStep(maker.bridge, { type: "addTrack", sound: part.sound });
  const track = lastTrack(added).id;
  const notes = part.notes(project.ticksPerBar, project.ticksPerBeat).map((note): EditCommand => ({ type: "addNote", trackId: track, ...note }));
  await stepped(maker, [{ type: "renameTrack", trackId: track, name: part.name }, ...notes]);
  return track;
}

export async function songForRequests(maker: SongMaker): Promise<ProjectView> {
  const project = await freshProject(maker);
  const firstTracks = project.tracks.map((track) => track.id);
  await stepped(maker, [{ type: "setLength", bars: BARS }, { type: "setTempo", bpm: TEMPO }, { type: "setKey", key: C_MAJOR }]);
  const made = new Map<string, TrackId>();
  for (const part of PARTS) made.set(part.name, await trackFor(maker, part, project));
  const instrument = applesInstrument(await instrumentsFound(maker));
  sure(instrument !== undefined, "SAW Check found no instrument plugin for the Chords");
  const bar = project.ticksPerBar;
  return stepped(maker, [
    ...firstTracks.map((trackId): EditCommand => ({ type: "removeTrack", trackId })),
    { type: "setTrackPlugin", trackId: made.get(CHORDS)!, pluginId: instrument.id },
    { type: "createClip", trackId: made.get(LEAD)!, startTick: BARS_OF_MUSIC * bar, endTick: BARS * bar, name: EMPTY_CLIP },
  ]);
}
