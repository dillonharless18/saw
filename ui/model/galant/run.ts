import type { NotesWrite, NoteView, ProjectLens, ProjectView, TrackId, TrackView } from "../../bridge";
import { pitchName } from "../../pianoRoll/noteText";
import { barRangeAsked, notesIn, spansIn, type TrackBars } from "../barRange";
import { asChecked, type Finding } from "../findings";
import { harmonyOf, LENSES, lensOf, NO_LENS, type Lens } from "../lenses";
import { barOf, beatOf, MOST_FINDINGS_TOLD, type Meter } from "../lyricStress";
import { meterOf } from "../lyricStressRun";
import { listed, plural } from "../toldWords";
import { invalidInput, isOneOf, type Checked } from "../toolRequests";
import { rootName } from "../voicing/chords";
import { isKeyAsked, KEY_REFUSAL, keyOf } from "../voicing/keys";
import { noteLine } from "../noteLines";
import { OCTAVE, type Pitch } from "../voicing/pitches";
import type { Key } from "../voicing/rewrites";
import { EVERY_KEY, sameKey } from "./degrees";
import { findSchemata, readingsOf, type Found, type Readings } from "./find";
import type { Range } from "../voicing/voicings";
import { realiseSchema, STYLES, type Placed, type Style } from "./realise";
import { fitsKey, harmonyIn, SCHEMA_IDS, SCHEMATA, schemaOf, type Schema } from "./schemata";

export const GALANT_SCHEMATA = "galant schemata";

const offersSchemata = (lens: Lens): boolean => harmonyOf(lens)?.offersSchemata ?? true;

export const LENSES_THAT_FIT: readonly string[] = LENSES.filter(offersSchemata).map((lens) => lens.id);

const STAGES_MOST_APART_IN_BARS = 2;
const WRITTEN_VELOCITY = 80;
const HALF = 2;
const TWO_OCTAVES = 2 * OCTAVE;
const DEFAULT_RANGES = { melody: { lowest: 60, highest: 84 }, bass: { lowest: 36, highest: 60 } };

export interface FindAsked {
  melodyTrack: string;
  bassTrack: string;
  startBar: number;
  endBar: number;
}

export interface SchemataFound {
  told: string;
  trackIds: TrackId[];
  findings: Finding[];
}

export interface InsertAsked {
  schema: Schema;
  key: string;
  melodyTrack: string;
  bassTrack: string;
  startBar: number;
  bars: number;
  style: Style;
}

export interface SchemaWritten {
  writes: NotesWrite[];
  told: string;
}

export function schemataLeftOut(lensId: ProjectLens): string | null {
  const lens = lensOf(lensId);
  if (lens === NO_LENS || offersSchemata(lens)) return null;
  const fitting = LENSES_THAT_FIT.map((id) => lensOf(id)?.name ?? id);
  return `The ${lens.name} lens leaves the galant schemata out, so they are not offered; they are offered under the ${listed(fitting, "or")} lens, or with no lens.`;
}

const isTrackName = (value: unknown): value is string => typeof value === "string" && value.trim() !== "";

const TRACK_REFUSAL = "melody_track and bass_track must name tracks exactly as listed (the same track for both is fine).";

export function findAsked(input: unknown): Checked<FindAsked> {
  const { melody_track: melodyTrack, bass_track: bassTrack, ...bars } = (input ?? {}) as Record<string, unknown>;
  if (!isTrackName(melodyTrack) || !isTrackName(bassTrack)) return invalidInput(TRACK_REFUSAL);
  const range = barRangeAsked({ ...bars, track: melodyTrack }, { unnamedTrack: TRACK_REFUSAL, onlyOneBar: "give both start_bar and end_bar, or 0 for both to look through the whole song." });
  if ("refusal" in range) return range;
  return { request: { melodyTrack, bassTrack, startBar: range.request.startBar, endBar: range.request.endBar } };
}

const isCount = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= 1;

export function insertAsked(input: unknown): Checked<InsertAsked> {
  const { schema, key, melody_track: melodyTrack, bass_track: bassTrack, start_bar: startBar, bars, style } = (input ?? {}) as Record<string, unknown>;
  const known = typeof schema === "string" ? schemaOf(schema) : undefined;
  if (!known) return invalidInput(`schema must be one of: ${SCHEMA_IDS.join(", ")}.`);
  if (!isKeyAsked(key)) return invalidInput(KEY_REFUSAL);
  if (!isTrackName(melodyTrack) || !isTrackName(bassTrack)) return invalidInput(TRACK_REFUSAL);
  if (!isCount(startBar)) return invalidInput("start_bar must be the bar the schema starts on, counted from 1.");
  if (!isCount(bars)) return invalidInput("bars must be how many bars the schema takes, 1 or more.");
  if (!isOneOf(STYLES, style)) return invalidInput(`style must be one of: ${STYLES.join(", ")}.`);
  return { request: { schema: known, key: key.trim(), melodyTrack, bassTrack, startBar, bars, style } };
}

const keyName = ({ tonic, minor }: Key) => `${rootName(tonic)}${minor ? "m" : ""}`;

function songKeyOf(project: ProjectView): Key | null {
  const songKey = keyOf(project, "");
  return "refusal" in songKey ? null : songKey.request;
}

const keysToTry = (songKey: Key | null): Key[] => (songKey ? [songKey, ...EVERY_KEY.filter((key) => !sameKey(key, songKey))] : [...EVERY_KEY]);

const placeSaid = (tick: number, meter: Meter) => `bar ${barOf(tick, meter)} beat ${beatOf(tick, meter)}`;

export const tracksSaid = (melodyTrack: string, bassTrack: string) => (melodyTrack === bassTrack ? melodyTrack : `${melodyTrack} over ${bassTrack}`);

const degreesSaid = (schema: Schema) => `${schema.stages.map((stage) => stage.melody).join(" ")} over ${schema.stages.map((stage) => stage.bass).join(" ")}`;

const harmonySaid = (schema: Schema, key: Key) => `typical harmony ${harmonyIn(schema, key).join(", ")}`;

const pitchesSaid = (notes: readonly ({ pitch: Pitch } | null)[]) => notes.map((note) => (note ? pitchName(note.pitch) : "-")).join(" ");

const readingSaid = ({ schema, key }: Found<NoteView>) => `${schema.name} in ${keyName(key)}`;

const readingDetails = ({ heard, key }: Found<NoteView>) => `${degreesSaid(heard)}; ${harmonySaid(heard, key)}`;

const songKeySaid = (songKey: Key | null) => (songKey ? ` (the song is in ${keyName(songKey)})` : "");

function foundSaid(readings: Readings<NoteView>, songKey: Key | null, meter: Meter): string {
  const { stages } = readings[0];
  const from = placeSaid(stages[0].tick, meter);
  const to = placeSaid(stages[stages.length - 1].tick, meter);
  const notes = `melody ${pitchesSaid(stages.map((stage) => stage.top))} over bass ${pitchesSaid(stages.map((stage) => stage.low))}`;
  if (readings.length === 1) return `${from} to ${to}: ${readingSaid(readings[0])}, ${notes} (${readingDetails(readings[0])})`;
  const said = readings.map((reading) => `a ${readingSaid(reading)} (${readingDetails(reading)})`);
  return `${from} to ${to}: ${notes}, the same notes read as ${listed(said, "or as")}; which it is depends on the key of the music around it${songKeySaid(songKey)}`;
}

function asFindings(readings: Readings<NoteView>, melodyId: TrackId, bassId: TrackId, meter: Meter): Finding[] {
  const { stages } = readings[0];
  const notes = stages.flatMap((stage) => [stage.top, stage.low]).filter((note): note is NoteView => note !== null);
  const tick = stages[0].tick;
  return [...new Set([melodyId, bassId])].map((trackId) => ({
    checker: GALANT_SCHEMATA,
    trackId,
    notes: [...new Set(notes.filter((note) => note.trackId === trackId))].map(asChecked),
    bar: barOf(tick, meter),
    beat: beatOf(tick, meter),
    about: listed(readings.map(readingSaid), "or"),
    what: listed(readings.map((reading) => `${readingSaid(reading)}: ${degreesSaid(reading.heard)}`), "or"),
    why: listed(readings.map((reading) => reading.schema.purpose), "or"),
  }));
}

function toldOfFound(readingsByPlace: readonly Readings<NoteView>[], where: string, songKey: Key | null, meter: Meter): string {
  if (readingsByPlace.length === 0) return `Looked for galant schemata ${where}, in every key: none found. Looked for: ${listed(SCHEMATA.map((schema) => schema.name))}.`;
  const schemata = [...new Set(readingsByPlace.flat().map((reading) => reading.schema))];
  return [
    `Looked for galant schemata ${where}, in every key: ${readingsByPlace.length} found.`,
    ...readingsByPlace.slice(0, MOST_FINDINGS_TOLD).map((readings) => foundSaid(readings, songKey, meter)),
    ...(readingsByPlace.length > MOST_FINDINGS_TOLD ? [`and ${readingsByPlace.length - MOST_FINDINGS_TOLD} more`] : []),
    ...schemata.map((schema) => `What a ${schema.name} is: ${schema.purpose}.`),
  ].join("\n");
}

export function schemataFound(project: ProjectView, asked: FindAsked): Checked<SchemataFound> {
  const spans = spansIn(project, [asked.melodyTrack, asked.bassTrack], asked.startBar, asked.endBar);
  if ("refusal" in spans) return spans;
  const [melody, bass] = spans.request;
  const trackIds = [...new Set([melody.track.id, bass.track.id])];
  const leftOut = schemataLeftOut(project.lens);
  if (leftOut) return { request: { told: leftOut, trackIds, findings: [] } };
  const meter = meterOf(project);
  const where = `on ${tracksSaid(asked.melodyTrack, asked.bassTrack)}, bars ${melody.startBar} to ${melody.endBar}`;
  const lines = { melody: notesIn(project, melody), bass: notesIn(project, bass), fromTick: melody.fromTick, toTick: melody.toTick };
  const songKey = songKeyOf(project);
  const readingsByPlace = readingsOf(findSchemata(lines, SCHEMATA, keysToTry(songKey), STAGES_MOST_APART_IN_BARS * meter.ticksPerBar), songKey);
  const findings = readingsByPlace.flatMap((readings) => asFindings(readings, melody.track.id, bass.track.id, meter));
  return { request: { told: toldOfFound(readingsByPlace, where, songKey, meter), trackIds, findings } };
}

function widenedTo(span: number, { lowest, highest }: Range): Range {
  if (highest - lowest >= span) return { lowest, highest };
  const widenedFrom = Math.round((lowest + highest - span) / HALF);
  return { lowest: widenedFrom, highest: widenedFrom + span };
}

export function rangeOfTrack(project: ProjectView, track: TrackView, fallback: Range): Range {
  const pitches = project.notes.filter((note) => note.trackId === track.id).map((note) => note.pitch);
  if (pitches.length === 0) return fallback;
  return widenedTo(OCTAVE, { lowest: Math.min(...pitches), highest: Math.max(...pitches) });
}

export function rangesOnOneTrack(range: Range): { melody: Range; bass: Range } {
  const { lowest, highest } = widenedTo(TWO_OCTAVES, range);
  const lowerHalf = Math.floor((highest - lowest + 1) / HALF);
  return { bass: { lowest, highest: lowest + lowerHalf - 1 }, melody: { lowest: lowest + lowerHalf, highest } };
}

const linesOf = (notes: readonly Placed[], fromTick: number, meter: Meter) =>
  notes.map((note) => noteLine(fromTick + note.startTick, note.pitch, note.durationTicks, WRITTEN_VELOCITY, meter));

const melodyBelowBass = (melody: readonly Placed[], bass: readonly Placed[]) =>
  melody.some((note) => bass.some((low) => low.startTick < note.startTick + note.durationTicks && note.startTick < low.startTick + low.durationTicks && low.pitch >= note.pitch));

interface Placing {
  schema: Schema;
  key: Key;
  endBar: number;
  melody: TrackBars;
  bass: TrackBars;
  beats: number;
}

function placingOf(project: ProjectView, asked: InsertAsked, meter: Meter): Checked<Placing> {
  const leftOut = schemataLeftOut(project.lens);
  if (leftOut) return { refusal: `${leftOut} Tell the user; change the lens only if they ask.` };
  const { schema } = asked;
  const key = keyOf(project, asked.key);
  if ("refusal" in key) return key;
  if (!fitsKey(schema, key.request)) return invalidInput(`the ${schema.name} is written in major keys only; name a major key.`);
  const endBar = asked.startBar + asked.bars - 1;
  if (endBar > project.lengthBars) return invalidInput(`bars ${asked.startBar} to ${endBar} run past the song's end at bar ${project.lengthBars}; make the song longer with set_project first.`);
  const spans = spansIn(project, [asked.melodyTrack, asked.bassTrack], asked.startBar, endBar);
  if ("refusal" in spans) return spans;
  const beats = asked.bars * Math.round(meter.ticksPerBar / meter.ticksPerBeat);
  if (beats < schema.stages.length) return invalidInput(`the ${schema.name} has ${schema.stages.length} stages, more than the ${beats} beats in ${plural(asked.bars, "bar")}; give it more bars.`);
  const [melody, bass] = spans.request;
  return { request: { schema, key: key.request, endBar, melody, bass, beats } };
}

export function schemaWritten(project: ProjectView, asked: InsertAsked): Checked<SchemaWritten> {
  const meter = meterOf(project);
  const placing = placingOf(project, asked, meter);
  if ("refusal" in placing) return placing;
  const { schema, key, endBar, melody: melodySpan, bass: bassSpan, beats } = placing.request;
  const oneTrack = melodySpan.track.id === bassSpan.track.id;
  const ranges = oneTrack
    ? rangesOnOneTrack(rangeOfTrack(project, melodySpan.track, { lowest: DEFAULT_RANGES.bass.lowest, highest: DEFAULT_RANGES.melody.highest }))
    : { melody: rangeOfTrack(project, melodySpan.track, DEFAULT_RANGES.melody), bass: rangeOfTrack(project, bassSpan.track, DEFAULT_RANGES.bass) };
  const { melody, bass, stages } = realiseSchema({ schema, key, beats, ticksPerBeat: meter.ticksPerBeat, style: asked.style, ranges });
  const named = `${schema.name} in ${keyName(key)}`;
  const melodySaid = pitchesSaid(stages.map((stage) => ({ pitch: stage.melody })));
  const bassSaid = pitchesSaid(stages.map((stage) => ({ pitch: stage.bass })));
  const write = (track: TrackView, notes: readonly Placed[], lineSaid: string): NotesWrite => ({
    track: track.name,
    startBar: asked.startBar,
    endBar,
    notes: linesOf(notes, melodySpan.fromTick, meter).join("\n"),
    variation: null,
    summary: `A ${named}: ${lineSaid}`,
  });
  const writes = oneTrack
    ? [write(melodySpan.track, [...bass, ...melody], `melody ${melodySaid} over bass ${bassSaid}`)]
    : [write(melodySpan.track, melody, `melody ${melodySaid}`), write(bassSpan.track, bass, `bass ${bassSaid}`)];
  const below = melodyBelowBass(melody, bass) ? ["The tracks' ranges put the melody at or under the bass somewhere; say so, or pick other tracks."] : [];
  const told = `Proposed a ${named} on ${tracksSaid(melodySpan.track.name, bassSpan.track.name)}, bars ${asked.startBar} to ${endBar} (${asked.style}): melody ${melodySaid} over bass ${bassSaid}; ${harmonySaid(schema, key)}. The notes already on those tracks in those bars are replaced.`;
  return { request: { writes, told: [told, ...below].join("\n") } };
}
