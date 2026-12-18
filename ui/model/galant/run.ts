import type { NotesWrite, NoteView, ProjectView, TrackId, TrackView } from "../../bridge";
import { pitchName, type Meter } from "../../pianoRoll/noteText";
import { barRangeAsked, barSpanIn, notesIn, type TrackBars } from "../barRange";
import { asChecked, type Finding } from "../findings";
import { lensOf, NO_LENS } from "../lenses";
import { MOST_FINDINGS_TOLD } from "../lyricStress";
import { meterOf } from "../lyricStressRun";
import { listed, plural } from "../toldWords";
import { invalidInput, type Checked } from "../toolRequests";
import { rootName } from "../voicing/chords";
import { isKeyAsked, KEY_REFUSAL, keyOf } from "../voicing/keys";
import { noteLine } from "../voicing/voiceChordsRun";
import type { Pitch } from "../voicing/pitches";
import type { Key } from "../voicing/rewrites";
import { EVERY_KEY } from "./degrees";
import { findSchemata, type Found } from "./find";
import { realiseSchema, STYLES, type Placed, type Range, type Style } from "./realise";
import { SCHEMA_IDS, SCHEMATA, schemaOf, type Schema } from "./schemata";

export const GALANT_SCHEMATA = "galant schemata";

export const LENSES_THAT_FIT: readonly string[] = ["classical", "pop"];

const STAGES_MOST_APART_IN_BARS = 2;
const WRITTEN_VELOCITY = 80;
const OCTAVE = 12;
const HALF = 2;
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
  schema: string;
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

export function schemataLeftOut(lensId: string | null): string | null {
  const lens = lensOf(lensId);
  if (lens === NO_LENS || LENSES_THAT_FIT.includes(lens.id)) return null;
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

const isStyle = (value: unknown): value is Style => STYLES.some((style) => style === value);

const isCount = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= 1;

export function insertAsked(input: unknown): Checked<InsertAsked> {
  const { schema, key, melody_track: melodyTrack, bass_track: bassTrack, start_bar: startBar, bars, style } = (input ?? {}) as Record<string, unknown>;
  if (typeof schema !== "string" || !schemaOf(schema)) return invalidInput(`schema must be one of: ${SCHEMA_IDS.join(", ")}.`);
  if (!isKeyAsked(key)) return invalidInput(KEY_REFUSAL);
  if (!isTrackName(melodyTrack) || !isTrackName(bassTrack)) return invalidInput(TRACK_REFUSAL);
  if (!isCount(startBar)) return invalidInput("start_bar must be the bar the schema starts on, counted from 1.");
  if (!isCount(bars)) return invalidInput("bars must be how many bars the schema takes, 1 or more.");
  if (!isStyle(style)) return invalidInput(`style must be one of: ${STYLES.join(", ")}.`);
  return { request: { schema, key: key.trim(), melodyTrack, bassTrack, startBar, bars, style } };
}

export const keyName = ({ tonic, minor }: Key) => `${rootName(tonic)}${minor ? "m" : ""}`;

const sameKey = (one: Key, other: Key) => one.tonic === other.tonic && one.minor === other.minor;

function keysToTry(project: ProjectView): Key[] {
  const projectKey = keyOf(project, "");
  if ("refusal" in projectKey) return [...EVERY_KEY];
  return [projectKey.request, ...EVERY_KEY.filter((key) => !sameKey(key, projectKey.request))];
}

const positionOf = (tick: number, meter: Meter) => ({ bar: Math.floor(tick / meter.ticksPerBar) + 1, beat: Math.floor((tick % meter.ticksPerBar) / meter.ticksPerBeat) + 1 });

const placeSaid = (tick: number, meter: Meter) => {
  const { bar, beat } = positionOf(tick, meter);
  return `bar ${bar} beat ${beat}`;
};

const degreesSaid = (schema: Schema) => `${schema.stages.map((stage) => stage.melody).join(" ")} over ${schema.stages.map((stage) => stage.bass).join(" ")}`;

const harmonySaid = (schema: Schema) => `typical harmony ${schema.stages.map((stage) => stage.harmony).join(", ")}`;

const pitchesSaid = (notes: readonly ({ pitch: Pitch } | null)[]) => notes.map((note) => (note ? pitchName(note.pitch) : "-")).join(" ");

function foundSaid({ schema, key, stages }: Found<NoteView>, meter: Meter): string {
  const from = placeSaid(stages[0].tick, meter);
  const to = placeSaid(stages[stages.length - 1].tick, meter);
  return `${from} to ${to}: ${schema.name} in ${keyName(key)}, melody ${pitchesSaid(stages.map((stage) => stage.top))} over bass ${pitchesSaid(stages.map((stage) => stage.low))} (${degreesSaid(schema)}; ${harmonySaid(schema)})`;
}

function asFindings(found: Found<NoteView>, melodyId: TrackId, bassId: TrackId, meter: Meter): Finding[] {
  const notes = found.stages.flatMap((stage) => [stage.top, stage.low]).filter((note): note is NoteView => note !== null);
  const { bar, beat } = positionOf(found.stages[0].tick, meter);
  return [...new Set([melodyId, bassId])].map((trackId) => ({
    checker: GALANT_SCHEMATA,
    trackId,
    notes: [...new Set(notes.filter((note) => note.trackId === trackId))].map(asChecked),
    bar,
    beat,
    about: `${found.schema.name} in ${keyName(found.key)}`,
    what: `${found.schema.name} in ${keyName(found.key)}: ${degreesSaid(found.schema)}`,
    why: found.schema.purpose,
  }));
}

function toldOfFound(found: readonly Found<NoteView>[], where: string, meter: Meter): string {
  if (found.length === 0) return `Looked for galant schemata ${where}, in every key: none found. Looked for: ${listed(SCHEMATA.map((schema) => schema.name))}.`;
  const schemata = [...new Set(found.map((each) => each.schema))];
  return [
    `Looked for galant schemata ${where}, in every key: ${found.length} found.`,
    ...found.slice(0, MOST_FINDINGS_TOLD).map((each) => foundSaid(each, meter)),
    ...(found.length > MOST_FINDINGS_TOLD ? [`and ${found.length - MOST_FINDINGS_TOLD} more`] : []),
    ...schemata.map((schema) => `What a ${schema.name} is: ${schema.purpose}.`),
  ].join("\n");
}

function spansOf(project: ProjectView, tracks: readonly string[], startBar: number, endBar: number): Checked<TrackBars[]> {
  const spans: TrackBars[] = [];
  for (const track of tracks) {
    const span = barSpanIn(project, { track, startBar, endBar });
    if ("refusal" in span) return span;
    spans.push(span.request);
  }
  return { request: spans };
}

export function schemataFound(project: ProjectView, asked: FindAsked): Checked<SchemataFound> {
  const spans = spansOf(project, [asked.melodyTrack, asked.bassTrack], asked.startBar, asked.endBar);
  if ("refusal" in spans) return spans;
  const [melody, bass] = spans.request;
  const trackIds = [...new Set([melody.track.id, bass.track.id])];
  const leftOut = schemataLeftOut(project.lens);
  if (leftOut) return { request: { told: leftOut, trackIds, findings: [] } };
  const meter = meterOf(project);
  const where = `on ${asked.melodyTrack === asked.bassTrack ? asked.melodyTrack : `${asked.melodyTrack} over ${asked.bassTrack}`}, bars ${melody.startBar} to ${melody.endBar}`;
  const lines = { melody: notesIn(project, melody), bass: notesIn(project, bass), fromTick: melody.fromTick, toTick: melody.toTick };
  const found = findSchemata(lines, SCHEMATA, keysToTry(project), STAGES_MOST_APART_IN_BARS * meter.ticksPerBar);
  return { request: { told: toldOfFound(found, where, meter), trackIds, findings: found.flatMap((each) => asFindings(each, melody.track.id, bass.track.id, meter)) } };
}

export function rangeOfTrack(project: ProjectView, track: TrackView, fallback: Range): Range {
  const pitches = project.notes.filter((note) => note.trackId === track.id).map((note) => note.pitch);
  if (pitches.length === 0) return fallback;
  const lowest = Math.min(...pitches);
  const highest = Math.max(...pitches);
  if (highest - lowest >= OCTAVE) return { lowest, highest };
  const widenedFrom = Math.round((lowest + highest - OCTAVE) / HALF);
  return { lowest: widenedFrom, highest: widenedFrom + OCTAVE };
}

const linesOf = (notes: readonly Placed[], fromTick: number, meter: Meter) =>
  notes.map((note) => noteLine(fromTick + note.startTick, note.pitch, note.durationTicks, WRITTEN_VELOCITY, meter));

const melodyBelowBass = (melody: readonly Placed[], bass: readonly Placed[]) =>
  melody.some((note) => bass.some((low) => low.startTick < note.startTick + note.durationTicks && note.startTick < low.startTick + low.durationTicks && low.pitch >= note.pitch));

export function schemaWritten(project: ProjectView, asked: InsertAsked): Checked<SchemaWritten> {
  const leftOut = schemataLeftOut(project.lens);
  if (leftOut) return { refusal: `${leftOut} Tell the user; change the lens only if they ask.` };
  const schema = schemaOf(asked.schema);
  if (!schema) return invalidInput(`schema must be one of: ${SCHEMA_IDS.join(", ")}.`);
  const key = keyOf(project, asked.key);
  if ("refusal" in key) return key;
  if (schema.majorOnly && key.request.minor) return invalidInput(`the ${schema.name} is written in major keys only; name a major key.`);
  const endBar = asked.startBar + asked.bars - 1;
  if (endBar > project.lengthBars) return invalidInput(`bars ${asked.startBar} to ${endBar} run past the song's end at bar ${project.lengthBars}; make the song longer with set_project first.`);
  const spans = spansOf(project, [asked.melodyTrack, asked.bassTrack], asked.startBar, endBar);
  if ("refusal" in spans) return spans;
  const [melodySpan, bassSpan] = spans.request;
  const meter = meterOf(project);
  const beats = asked.bars * Math.round(meter.ticksPerBar / meter.ticksPerBeat);
  if (beats < schema.stages.length) return invalidInput(`the ${schema.name} has ${schema.stages.length} stages, more than the ${beats} beats in ${plural(asked.bars, "bar")}; give it more bars.`);
  const oneTrack = melodySpan.track.id === bassSpan.track.id;
  const ranges = { melody: rangeOfTrack(project, melodySpan.track, DEFAULT_RANGES.melody), bass: rangeOfTrack(project, bassSpan.track, DEFAULT_RANGES.bass) };
  const { melody, bass, stages } = realiseSchema({ schema, key: key.request, beats, ticksPerBeat: meter.ticksPerBeat, style: asked.style, ranges, oneTrack });
  const named = `${schema.name} in ${keyName(key.request)}`;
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
  const writes = oneTrack ? [write(melodySpan.track, [...bass, ...melody], `melody ${melodySaid} over bass ${bassSaid}`)]
    : [write(melodySpan.track, melody, `melody ${melodySaid}`), write(bassSpan.track, bass, `bass ${bassSaid}`)];
  const where = oneTrack ? `on ${melodySpan.track.name}` : `on ${melodySpan.track.name} over ${bassSpan.track.name}`;
  const below = melodyBelowBass(melody, bass) ? ["The tracks' ranges put the melody at or under the bass somewhere; say so, or pick other tracks."] : [];
  return {
    request: {
      writes,
      told: [
        `Proposed a ${named} ${where}, bars ${asked.startBar} to ${endBar} (${asked.style}): melody ${melodySaid} over bass ${bassSaid}; ${harmonySaid(schema)}. The notes already on those tracks in those bars are replaced.`,
        ...below,
      ].join("\n"),
    },
  };
}
