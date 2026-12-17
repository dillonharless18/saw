import type { NotesWrite, NoteView, ProjectView, TrackView } from "../../bridge";
import { lengthName, pitchName, positionText, positionTyped, type Meter } from "../../pianoRoll/noteText";
import type { Checked } from "../toolRequests";
import { chordName, chordNamed, chordOf, fourTones, type Chord } from "./chords";
import { substitutionsFor, substitutionsText } from "./families";
import { isDoubled, OCTAVE, pitchClassOf, pitchOf, spreadOf, type Pitch, type PitchClass } from "./pitches";
import { firstVoicing, largestMove, movingLine, nextVoicing, type Choices } from "./voiceLead";
import { DEFAULT_RANGES, fretsText, INSTRUMENTS, type Instrument, type Range, type Voicing } from "./voicings";
import { groupName, type VoicingGroup } from "./vSystem";

export const WHOLE_TRACK = 0;
export const FROM_THE_TRACK = "";
export const DEFAULT_PITCH = "";
const GROUP_COUNT = 14;
const GROUP_PREFIX = "V-";
const GROUPS = Array.from({ length: GROUP_COUNT }, (_, at) => `${GROUP_PREFIX}${at + 1}`);
export const STYLES = ["smooth", "close", "open", "wide", "moving_line", ...GROUPS] as const;
export type Style = (typeof STYLES)[number];

const FEWEST_CHORD_TONES = 3;
const LISTED_VELOCITY = 80;
const MOST_CHORDS_TOLD = 48;
const SHORTEST_LINE_BEATS = 2;
const OPEN_GROUPS: ReadonlySet<VoicingGroup> = new Set([2, 4]);
const FIRST_WIDE_GROUP = 5;

export interface Bars {
  track: string;
  startBar: number;
  endBar: number;
}

export interface VoiceChordsAsked extends Bars {
  chords: string;
  instrument: Instrument;
  style: Style;
  lowest: string;
  highest: string;
  summary: string;
}

const refused = (why: string) => ({ refusal: `INVALID_INPUT: ${why}` });

const isBar = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= WHOLE_TRACK;
const isOneOf = <T extends string>(choices: readonly T[], value: unknown): value is T => choices.some((choice) => choice === value);

export function barsAsked(input: unknown): Checked<Bars> {
  const { track, start_bar: startBar, end_bar: endBar } = (input ?? {}) as Record<string, unknown>;
  if (typeof track !== "string" || track.trim() === "") return refused("track must name a track exactly as listed.");
  if (!isBar(startBar) || !isBar(endBar)) return refused("start_bar and end_bar must be bars counted from 1, or both 0 for the whole track.");
  if ((startBar === WHOLE_TRACK) !== (endBar === WHOLE_TRACK)) return refused("give both start_bar and end_bar, or 0 for both for the whole track.");
  if (endBar < startBar) return refused("end_bar must not come before start_bar.");
  return { request: { track, startBar, endBar } };
}

export function voiceChordsAsked(input: unknown): Checked<VoiceChordsAsked> {
  const bars = barsAsked(input);
  if ("refusal" in bars) return bars;
  const { chords, instrument, style, lowest, highest, summary } = (input ?? {}) as Record<string, unknown>;
  if (typeof chords !== "string") return refused('chords must be a chord list, or "" to voice the chords already on the track.');
  if (!isOneOf(INSTRUMENTS, instrument)) return refused(`instrument must be one of: ${INSTRUMENTS.join(", ")}.`);
  if (!isOneOf(STYLES, style)) return refused(`style must be one of: ${STYLES.join(", ")}.`);
  if (typeof lowest !== "string" || typeof highest !== "string") return refused('lowest and highest must be note names such as C3, or "" for the instrument\'s usual range.');
  if (typeof summary !== "string" || summary.trim() === "") return refused("summary must say in plain words what the proposal changes.");
  return { request: { ...bars.request, chords, instrument, style, lowest, highest, summary } };
}

const meterOf = (project: ProjectView): Meter => ({ ticksPerBeat: project.ticksPerBeat, ticksPerBar: project.ticksPerBar });

interface Span {
  track: TrackView;
  startBar: number;
  endBar: number;
  fromTick: number;
  toTick: number;
}

export function spanOf(project: ProjectView, bars: Bars): Checked<Span> {
  const track = project.tracks.find((each) => each.name === bars.track);
  if (!track) return refused(`there is no track named ${bars.track}. Name a track exactly as listed.`);
  if (bars.startBar > project.lengthBars) return refused(`the song has ${project.lengthBars} bars, so bar ${bars.startBar} is past its end.`);
  const startBar = bars.startBar === WHOLE_TRACK ? 1 : bars.startBar;
  const endBar = bars.startBar === WHOLE_TRACK ? project.lengthBars : Math.min(bars.endBar, project.lengthBars);
  return { request: { track, startBar, endBar, fromTick: (startBar - 1) * project.ticksPerBar, toTick: endBar * project.ticksPerBar } };
}

export interface ChordEvent {
  startTick: number;
  durationTicks: number;
  velocity: number;
  chord: Chord | null;
  tones: PitchClass[] | null;
  played: Pitch[] | null;
  notes: NoteView[];
}

const byPitch = (one: Pitch, other: Pitch) => one - other;
const distinctClasses = (pitches: readonly Pitch[]) => [...new Set(pitches.map(pitchClassOf))];

const hasThreeClasses = (notes: readonly NoteView[]) => distinctClasses(notes.map((note) => note.pitch)).length >= FEWEST_CHORD_TONES;

export function chordNotesOf(together: readonly NoteView[]): NoteView[] {
  const unsung = together.filter((note) => note.lyric === "").sort((one, other) => byPitch(one.pitch, other.pitch));
  const top = unsung[unsung.length - 1];
  const below = unsung.slice(0, -1);
  const topIsAMelody = below.length > 0 && below.every((note) => note.durationTicks !== top.durationTicks) && hasThreeClasses(below);
  return topIsAMelody ? below : unsung;
}

function heardAsChord(notes: NoteView[]): ChordEvent | null {
  const pitches = notes.map((note) => note.pitch).sort(byPitch);
  const classes = distinctClasses(pitches);
  if (classes.length < FEWEST_CHORD_TONES) return null;
  const chord = chordNamed(classes, pitchClassOf(pitches[0]));
  const tones = chord ? fourTones(chord) : classes.length === 4 ? classes : null;
  return {
    startTick: notes[0].startTick,
    durationTicks: Math.max(...notes.map((note) => note.durationTicks)),
    velocity: Math.round(notes.reduce((total, note) => total + note.velocity, 0) / notes.length),
    chord,
    tones,
    played: pitches.length === 4 ? pitches : null,
    notes,
  };
}

export function chordsHeard(notes: readonly NoteView[], span: Pick<Span, "fromTick" | "toTick">): ChordEvent[] {
  const struck = new Map<number, NoteView[]>();
  for (const note of notes) {
    if (note.startTick < span.fromTick || note.startTick >= span.toTick) continue;
    struck.set(note.startTick, [...(struck.get(note.startTick) ?? []), note]);
  }
  return [...struck.entries()]
    .sort(([one], [other]) => one - other)
    .flatMap(([, together]) => {
      const event = heardAsChord(chordNotesOf(together));
      return event ? [event] : [];
    });
}

const LISTED_CHORD = /^(\S+)\s+(\S+)\s+(\d+(?:\.\d+)?)$/;

function chordListed(line: string, project: ProjectView, span: Span): Checked<ChordEvent> {
  const parts = LISTED_CHORD.exec(line.trim());
  if (!parts) return refused(`"${line.trim()}" isn't a chord line: write bar.beat, the chord and its length in beats, such as "5.1 Dm7 4".`);
  const at = positionTyped(parts[1], meterOf(project), project.lengthTicks);
  if ("refused" in at) return refused(`"${line.trim()}": ${at.refused}`);
  if (at.tick < span.fromTick || at.tick >= span.toTick) return refused(`"${line.trim()}" starts outside bars ${span.startBar} to ${span.endBar}.`);
  const read = chordOf(parts[2]);
  if ("refused" in read) return refused(read.refused);
  const durationTicks = Math.round(Number(parts[3]) * project.ticksPerBeat);
  if (durationTicks <= 0) return refused(`"${line.trim()}" needs a length of more than 0 beats.`);
  return { request: { startTick: at.tick, durationTicks, velocity: LISTED_VELOCITY, chord: read.chord, tones: fourTones(read.chord), played: null, notes: [] } };
}

export function chordsListed(text: string, project: ProjectView, span: Span): Checked<ChordEvent[]> {
  const events: ChordEvent[] = [];
  for (const line of text.split(/[\n;]/).filter((each) => each.trim() !== "")) {
    const listed = chordListed(line, project, span);
    if ("refusal" in listed) return listed;
    events.push(listed.request);
  }
  return { request: events.sort((one, other) => one.startTick - other.startTick) };
}

export function rangeAsked(asked: Pick<VoiceChordsAsked, "instrument" | "lowest" | "highest">): Checked<Range> {
  const usual = DEFAULT_RANGES[asked.instrument];
  const lowest = asked.lowest === DEFAULT_PITCH ? usual.lowest : pitchOf(asked.lowest);
  const highest = asked.highest === DEFAULT_PITCH ? usual.highest : pitchOf(asked.highest);
  if (lowest === null || highest === null) return refused('lowest and highest must be note names such as C3 or F#5, or "".');
  if (highest - lowest < OCTAVE) return refused("the range from lowest to highest must be at least an octave.");
  return { request: { lowest, highest } };
}

const doubled = (voicing: Voicing) => isDoubled(voicing.pitches);
const spread = (voicing: Voicing) => spreadOf(voicing.pitches);
const doubledInside = (voicing: Voicing) => {
  const [bass, tenor, alto, soprano] = voicing.pitches.map(pitchClassOf);
  return tenor === bass || tenor === alto || tenor === soprano || alto === bass || alto === soprano;
};
const groupOfStyle = (style: Style): VoicingGroup => Number(style.slice(GROUP_PREFIX.length));

export function fitsStyle(style: Style): (voicing: Voicing) => boolean {
  switch (style) {
    case "smooth":
      return () => true;
    case "moving_line":
      return (voicing) => !doubled(voicing) || doubledInside(voicing);
    case "close":
      return (voicing) => (doubled(voicing) ? spread(voicing) <= OCTAVE : voicing.group === 1);
    case "open":
      return (voicing) => (doubled(voicing) ? spread(voicing) > OCTAVE : voicing.group !== null && OPEN_GROUPS.has(voicing.group));
    case "wide":
      return (voicing) => (doubled(voicing) ? spread(voicing) > OCTAVE : voicing.group !== null && voicing.group >= FIRST_WIDE_GROUP);
    default:
      return (voicing) => voicing.group === groupOfStyle(style);
  }
}

export interface Voiced {
  event: ChordEvent;
  steps: Pitch[][];
  voicing: Voicing | null;
}

const lineFits = (event: ChordEvent, ticksPerBeat: number) => event.durationTicks >= SHORTEST_LINE_BEATS * ticksPerBeat;

export function voiceEvents(events: readonly ChordEvent[], choices: Choices, style: Style, ticksPerBeat: number): Voiced[] {
  let from: Pitch[] | null = null;
  return events.map((event) => {
    if (!event.tones) return { event, steps: [], voicing: null };
    const toVoice = { tones: event.tones, bass: event.chord?.bass ?? null };
    const voicing = from ? nextVoicing(from, toVoice, choices) : firstVoicing(toVoice, choices, event.played);
    if (!voicing) return { event, steps: [], voicing: null };
    const steps = style === "moving_line" && event.chord && lineFits(event, ticksPerBeat) ? movingLine(voicing.pitches, event.chord) : [voicing.pitches];
    from = lastOf(steps);
    return { event, steps, voicing };
  });
}

const quoted = (lyric: string) => (lyric === "" ? "" : ` "${lyric.replace(/["\\]/g, (found) => `\\${found}`)}"`);

const noteLine = (startTick: number, pitch: Pitch, durationTicks: number, velocity: number, meter: Meter, lyric = "") =>
  `${positionText(startTick, meter)} ${pitchName(pitch)} ${lengthName(durationTicks)} v${velocity}${quoted(lyric)}`;

function linesOf({ event, steps }: Voiced, meter: Meter): string[] {
  const moving = steps[0].findIndex((pitch, at) => steps.some((step) => step[at] !== pitch));
  const part = Math.floor(event.durationTicks / steps.length);
  return steps[0].flatMap((pitch, voice) => {
    if (voice !== moving) return [noteLine(event.startTick, pitch, event.durationTicks, event.velocity, meter)];
    return steps.map((step, at) => {
      const length = at === steps.length - 1 ? event.durationTicks - part * at : part;
      return noteLine(event.startTick + part * at, step[voice], length, event.velocity, meter);
    });
  });
}

const eventName = (event: ChordEvent) => (event.chord ? chordName(event.chord) : event.notes.map((note) => note.pitch).sort(byPitch).map(pitchName).join(" "));

function toldOf({ event, steps, voicing }: Voiced, meter: Meter, fits: (voicing: Voicing) => boolean): string {
  const where = positionText(event.startTick, meter);
  if (!voicing) return `${where} ${eventName(event)}: left as it is (${event.tones ? "no voicing fits the range and instrument" : "SAW can't name these notes as a chord"})`;
  const frets = voicing.frets ? `, frets ${fretsText(voicing.frets)}` : "";
  const line = steps.length > 1 ? `, moving line ${steps.map((step) => step.map(pitchName).join(" ")).slice(1).join(" → ")}` : "";
  const outside = fits(voicing) ? "" : ", none in the style asked fits here";
  return `${where} ${eventName(event)}: ${voicing.pitches.map(pitchName).join(" ")} (${groupName(voicing.group)}${frets}${outside})${line}`;
}

const lastOf = <T>(items: readonly T[]) => items[items.length - 1];

function largestMoveOf(voiced: readonly Voiced[]): number {
  const led = voiced.filter((each) => each.voicing);
  return led.reduce((most, each, at) => (at === 0 ? most : Math.max(most, largestMove(lastOf(led[at - 1].steps), each.steps[0]))), 0);
}

export interface VoicedWrite {
  write: NotesWrite;
  told: string;
}

const capped = (lines: readonly string[], most: number, what: string) =>
  lines.length > most ? [...lines.slice(0, most), `and ${lines.length - most} more ${what}`] : [...lines];

const within = (event: ChordEvent, listed: ChordEvent) => event.startTick >= listed.startTick && event.startTick < listed.startTick + listed.durationTicks;

function replacedNotes(heard: readonly ChordEvent[], voiced: readonly Voiced[], fromTheTrack: boolean): Set<NoteView> {
  const wasVoiced = (event: ChordEvent) => voiced.some((each) => each.event === event && each.voicing);
  const underAListedChord = (event: ChordEvent) => voiced.some((each) => within(event, each.event));
  return new Set(heard.filter(fromTheTrack ? wasVoiced : underAListedChord).flatMap((event) => event.notes));
}

function keptLines(onTrack: readonly NoteView[], span: Span, replaced: ReadonlySet<NoteView>, meter: Meter): string[] {
  return onTrack
    .filter((note) => note.startTick >= span.fromTick && note.startTick < span.toTick && !replaced.has(note))
    .map((note) => noteLine(note.startTick, note.pitch, note.durationTicks, note.velocity, meter, note.lyric));
}

function toldText(voiced: readonly Voiced[], where: string, asked: VoiceChordsAsked, meter: Meter, fits: (voicing: Voicing) => boolean): string {
  const count = voiced.filter((each) => each.voicing).length;
  const head = `Voiced ${count} of ${voiced.length} chords on ${where} (${asked.instrument}, ${asked.style}); the largest move of any voice between chords is ${largestMoveOf(voiced)} semitones.`;
  return [head, ...capped(voiced.map((each) => toldOf(each, meter, fits)), MOST_CHORDS_TOLD, "chords")].join("\n");
}

export function voicedWrite(project: ProjectView, asked: VoiceChordsAsked): Checked<VoicedWrite> {
  const span = spanOf(project, asked);
  if ("refusal" in span) return span;
  const range = rangeAsked(asked);
  if ("refusal" in range) return range;
  const { track, startBar, endBar } = span.request;
  const fromTheTrack = asked.chords === FROM_THE_TRACK;
  const onTrack = project.notes.filter((note) => note.trackId === track.id);
  const heard = chordsHeard(onTrack, span.request);
  const events = fromTheTrack ? { request: heard } : chordsListed(asked.chords, project, span.request);
  if ("refusal" in events) return events;
  const where = `${track.name}, bars ${startBar} to ${endBar}`;
  if (events.request.length === 0) return refused(`there are no chords (three or more different notes struck together) on ${where}. Give a chord list instead.`);
  const choices: Choices = { instrument: asked.instrument, range: range.request, fits: fitsStyle(asked.style) };
  const voiced = voiceEvents(events.request, choices, asked.style, project.ticksPerBeat);
  const meter = meterOf(project);
  const kept = keptLines(onTrack, span.request, replacedNotes(heard, voiced, fromTheTrack), meter);
  const voicedLines = voiced.flatMap((each) => (each.voicing ? linesOf(each, meter) : []));
  return {
    request: {
      write: { track: track.name, startBar, endBar, notes: [...kept, ...voicedLines].join("\n"), variation: null, summary: asked.summary },
      told: toldText(voiced, where, asked, meter, choices.fits),
    },
  };
}

const MOST_CHORDS_SUGGESTED = 24;

export function substitutionsTold(project: ProjectView, bars: Bars): Checked<string> {
  const span = spanOf(project, bars);
  if ("refusal" in span) return span;
  const { track, startBar, endBar } = span.request;
  const heard = chordsHeard(project.notes.filter((note) => note.trackId === track.id), span.request);
  const where = `${track.name}, bars ${startBar} to ${endBar}`;
  if (heard.length === 0) return { request: `No chords (three or more different notes struck together) on ${where}.` };
  const meter = meterOf(project);
  const byName = new Map<string, { chord: Chord | null; at: string[] }>();
  for (const event of heard) {
    const name = eventName(event);
    const entry = byName.get(name) ?? { chord: event.chord, at: [] };
    byName.set(name, { ...entry, at: [...entry.at, positionText(event.startTick, meter)] });
  }
  const lines = [...byName.entries()].map(([name, { chord, at }]) => {
    const subs = chord ? substitutionsFor(chord) : [];
    const offered = subs.length > 0 ? substitutionsText(subs) : chord ? "none SAW knows" : "SAW can't name these notes as a chord";
    return `${name} at ${at.join(", ")}: ${offered}`;
  });
  return { request: [`Chords on ${where} and what could stand in for each:`, ...capped(lines, MOST_CHORDS_SUGGESTED, "chords")].join("\n") };
}
