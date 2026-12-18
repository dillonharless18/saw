import { pitchClassOf } from "../voicing/pitches";
import type { Key } from "../voicing/rewrites";
import { heardAs, sameKey } from "./degrees";
import { fitsKey, heardForms, type Schema, type Stage } from "./schemata";

export interface Sounding {
  pitch: number;
  startTick: number;
  durationTicks: number;
}

export interface Moment<Note extends Sounding> {
  tick: number;
  top: Note | null;
  low: Note | null;
}

export interface Found<Note extends Sounding> {
  schema: Schema;
  heard: Schema;
  key: Key;
  stages: Moment<Note>[];
}

export type Readings<Note extends Sounding> = [Found<Note>, ...Found<Note>[]];

export interface Lines<Note extends Sounding> {
  melody: readonly Note[];
  bass: readonly Note[];
  fromTick: number;
  toTick: number;
}

const soundsAt = (tick: number) => (note: Sounding) => note.startTick <= tick && tick < note.startTick + note.durationTicks;

const extremeAt = <Note extends Sounding>(notes: readonly Note[], tick: number, higher: (one: Note, other: Note) => boolean) =>
  notes.filter(soundsAt(tick)).reduce<Note | null>((kept, note) => (kept === null || higher(note, kept) ? note : kept), null);

export function momentsOf<Note extends Sounding>({ melody, bass, fromTick, toTick }: Lines<Note>): Moment<Note>[] {
  const changes = [...melody, ...bass].flatMap((note) => [Math.max(note.startTick, fromTick), note.startTick + note.durationTicks]).filter((tick) => tick < toTick);
  const moments: Moment<Note>[] = [];
  for (const tick of [...new Set(changes)].sort((one, other) => one - other)) {
    const top = extremeAt(melody, tick, (one, other) => one.pitch > other.pitch);
    const low = extremeAt(bass, tick, (one, other) => one.pitch < other.pitch);
    const last = moments.at(-1);
    if (!last || last.top !== top || last.low !== low) moments.push({ tick, top, low });
  }
  return moments;
}

const holds = (note: Sounding | null, key: Key, degree: string) => note !== null && heardAs(key, degree).includes(pitchClassOf(note.pitch));

const reaches = <Note extends Sounding>(moment: Moment<Note>, key: Key, stage: Stage) => holds(moment.top, key, stage.melody) && holds(moment.low, key, stage.bass);

const bassAllowedBetween = <Note extends Sounding>(moment: Moment<Note>, key: Key, from: Stage, to: Stage) =>
  moment.low === null || holds(moment.low, key, from.bass) || holds(moment.low, key, to.bass);

function nextStageAt<Note extends Sounding>(moments: readonly Moment<Note>[], after: number, key: Key, from: Stage, to: Stage, mostApart: number): number | null {
  const fromTick = moments[after].tick;
  for (let at = after + 1; at < moments.length && moments[at].tick - fromTick <= mostApart; at += 1) {
    if (reaches(moments[at], key, to)) return at;
    if (!bassAllowedBetween(moments[at], key, from, to)) return null;
  }
  return null;
}

function stagesFrom<Note extends Sounding>(moments: readonly Moment<Note>[], start: number, schema: Schema, key: Key, mostApart: number): number[] | null {
  if (!reaches(moments[start], key, schema.stages[0])) return null;
  const at = [start];
  for (let stage = 1; stage < schema.stages.length; stage += 1) {
    const next = nextStageAt(moments, at[at.length - 1], key, schema.stages[stage - 1], schema.stages[stage], mostApart);
    if (next === null) return null;
    at.push(next);
  }
  return at;
}

function foundIn<Note extends Sounding>(moments: readonly Moment<Note>[], schema: Schema, key: Key, mostApart: number): Found<Note>[] {
  const found: Found<Note>[] = [];
  let start = 0;
  while (start < moments.length) {
    const at = stagesFrom(moments, start, schema, key, mostApart);
    if (at) found.push({ schema, heard: schema, key, stages: at.map((index) => moments[index]) });
    start = at ? at[at.length - 1] + 1 : start + 1;
  }
  return found;
}

const foundHeard = <Note extends Sounding>(moments: readonly Moment<Note>[], schema: Schema, key: Key, mostApart: number): Found<Note>[] =>
  heardForms(schema).flatMap((form) => foundIn(moments, form, key, mostApart).map((found) => ({ ...found, schema, heard: form })));

const inKey = <Note extends Sounding>(moments: readonly Moment<Note>[], schemata: readonly Schema[], mostApart: number) => (key: Key) =>
  schemata.filter((schema) => fitsKey(schema, key)).flatMap((schema) => foundHeard(moments, schema, key, mostApart));

const byStart = <Note extends Sounding>(one: Found<Note>, other: Found<Note>) => one.stages[0].tick - other.stages[0].tick;

export function findSchemata<Note extends Sounding>(lines: Lines<Note>, schemata: readonly Schema[], keys: readonly Key[], mostApart: number): Found<Note>[] {
  return keys.flatMap(inKey(momentsOf(lines), schemata, mostApart)).sort(byStart);
}

const onSameNotes = <Note extends Sounding>(one: Found<Note>, other: Found<Note>) =>
  one.stages.length === other.stages.length && one.stages.every((stage, at) => stage === other.stages[at]);

const inSongKey = <Note extends Sounding>(songKey: Key | null) => (reading: Found<Note>) => songKey !== null && sameKey(reading.key, songKey);

function songKeyFirst<Note extends Sounding>([first, ...rest]: Readings<Note>, songKey: Key | null): Readings<Note> {
  const inKey = inSongKey<Note>(songKey);
  const leading = [first, ...rest].find(inKey) ?? first;
  return [leading, ...[first, ...rest].filter((reading) => reading !== leading)];
}

export function readingsOf<Note extends Sounding>(found: readonly Found<Note>[], songKey: Key | null): Readings<Note>[] {
  const byPlace: Readings<Note>[] = [];
  for (const each of found) {
    const readings = byPlace.find(([first]) => onSameNotes(first, each));
    if (readings) readings.push(each);
    else byPlace.push([each]);
  }
  return byPlace.map((readings) => songKeyFirst(readings, songKey));
}
