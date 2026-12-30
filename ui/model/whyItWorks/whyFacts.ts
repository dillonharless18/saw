import { isAudioTrack, type NoteView, type ProjectView, type SoundView, type TrackId, type TrackView } from "../../bridge";
import { jsonForContext, quotedName } from "../../quotedName";
import { voiceLeadingChecked } from "../counterpoint/checkRun";
import { LENS_DEFAULT } from "../counterpoint/rules";
import type { Finding } from "../findings";
import { listed } from "../toldWords";
import { requested } from "../toolRequests";
import { chordName, rootName } from "../voicing/chords";
import { keyOf } from "../voicing/keys";
import { numberOf } from "../voicing/nashville";
import type { Key } from "../voicing/rewrites";
import { borrowedChords } from "./borrowed";
import { cadenceAtTheEnd, twoFiveOnes, type Cadence } from "./cadences";
import { progressionOf, type PlacedChord, type TickSpan } from "./progression";
import { syncopations } from "./syncopation";

export interface WhyBars {
  startBar: number;
  endBar: number;
}

export interface WhyFacts {
  bars: WhyBars;
  keySaid: string;
  chords: string[];
  notable: string[];
}

interface Meter {
  ticksPerBeat: number;
  ticksPerBar: number;
}

interface Reading {
  project: ProjectView;
  key: Key | null;
  meter: Meter;
  span: TickSpan;
}

const NO_KEY = "The project has no key set, so no chord's role in a key was read.";
const ROMAN = { authentic: "V to I", half: "V" };

const keyName = (key: Key) => `${rootName(key.tonic)}${key.minor ? " minor" : ""}`;
const keptInsideTheContext = (text: string) => jsonForContext(text).slice(1, -1);

const barOf = (tick: number, meter: Meter) => Math.floor(tick / meter.ticksPerBar) + 1;
const beatOf = (tick: number, meter: Meter) => Math.round(((tick % meter.ticksPerBar) / meter.ticksPerBeat + 1) * 100) / 100;
const whereSaid = (tick: number, meter: Meter) => `bar ${barOf(tick, meter)} beat ${beatOf(tick, meter)}`;

const notesOn = (track: TrackView, { project, span }: Reading) =>
  project.notes.filter((note) => note.trackId === track.id && note.startTick < span.toTick && note.startTick + note.durationTicks > span.fromTick);

const chordSaid = (placed: PlacedChord, key: Key | null) => (key ? `${chordName(placed.chord)} (${numberOf(placed.chord, key.tonic)})` : chordName(placed.chord));

const chordsLine = (track: TrackView, progression: readonly PlacedChord[], { key, meter }: Reading) =>
  `${quotedName(track.name)}: ${progression.map((placed) => `${whereSaid(placed.startTick, meter)} ${chordSaid(placed, key)}`).join(", ")}`;

function cadenceSaid(cadence: Cadence, meter: Meter): string {
  if (cadence.kind === "half") return `${whereSaid(cadence.on.startTick, meter)}: the bars end on ${chordName(cadence.on.chord)}, ${ROMAN.half}: a half cadence, if a phrase ends here.`;
  return `${whereSaid(cadence.to.startTick, meter)}: the bars end ${chordName(cadence.from.chord)} to ${chordName(cadence.to.chord)}, ${ROMAN.authentic}: an authentic cadence, if a phrase ends here.`;
}

function harmonyNotes(track: TrackView, progression: readonly PlacedChord[], key: Key, meter: Meter): string[] {
  const name = quotedName(track.name);
  const twoFiveOne = twoFiveOnes(progression, key).map(
    ([two, five, one]) =>
      `${name}, ${whereSaid(two.startTick, meter)} to ${whereSaid(one.startTick, meter)}: ${[two, five, one].map((placed) => chordName(placed.chord)).join(" ")} is a ii–V–I in ${keyName(key)}, roots falling by fifths to the tonic.`,
  );
  const borrowed = borrowedChords(progression, key).map(
    ({ placed, outside }) =>
      `${name}, ${whereSaid(placed.startTick, meter)}: ${chordName(placed.chord)} is borrowed from ${keyName({ ...key, minor: true })}: its ${listed(outside.map(rootName))} ${outside.length === 1 ? "is" : "are"} not in ${keyName(key)} major.`,
  );
  const cadence = cadenceAtTheEnd(progression, key);
  return [...twoFiveOne, ...borrowed, ...(cadence ? [`${name}, ${cadenceSaid(cadence, meter)}`] : [])];
}

const beatsSaid = (beats: readonly number[]) => listed(beats.map(String));

function syncopationNotes(track: TrackView, notes: readonly NoteView[], { meter, span }: Reading): string[] {
  const starts = syncopations(notes, meter, span);
  const bars = [...new Set(starts.map((tick) => barOf(tick, meter)))];
  return bars.map((bar) => [bar, starts.filter((tick) => barOf(tick, meter) === bar)] as const).map(([bar, ticks]) => {
    const struckAt = ticks.map((tick) => beatOf(tick, meter));
    const heldOver = ticks.map((tick) => Math.ceil(beatOf(tick, meter)));
    return `${quotedName(track.name)}, bar ${bar}: syncopated, struck at beats ${beatsSaid(struckAt)} and held over the next beat, with nothing struck on beats ${beatsSaid(heldOver)}.`;
  });
}

const findingSaid = ({ bar, beat, about, what }: Finding) => keptInsideTheContext(`bar ${bar} beat ${beat}, ${about}: ${what}`);

function voiceLeadingNotes(tracks: readonly TrackView[], { project, span, meter }: Reading): string[] {
  if (tracks.length === 0) return [];
  const startBar = barOf(span.fromTick, meter);
  const endBar = barOf(span.toTick - 1, meter);
  const checked = voiceLeadingChecked(project, { tracks: tracks.map((track) => track.name), startBar, endBar, ruleSet: LENS_DEFAULT });
  if ("refusal" in checked) return [];
  return [...new Set(checked.request.findings.map(findingSaid))];
}

function readingOf(project: ProjectView, bars: WhyBars): Reading {
  const meter = { ticksPerBeat: project.ticksPerBeat, ticksPerBar: project.ticksPerBar };
  const key = project.key ? requested(keyOf(project, "")) : null;
  return { project, key, meter, span: { fromTick: (bars.startBar - 1) * meter.ticksPerBar, toTick: bars.endBar * meter.ticksPerBar } };
}

export function whyFacts(project: ProjectView, bars: WhyBars, kits: ReadonlySet<TrackId>): WhyFacts {
  const reading = readingOf(project, bars);
  const { key, meter, span } = reading;
  const pitched = project.tracks.filter((track) => !isAudioTrack(track) && !kits.has(track.id)).map((track) => ({ track, notes: notesOn(track, reading) }));
  const playing = pitched.filter(({ notes }) => notes.length > 0);
  const harmony = playing.map(({ track, notes }) => ({ track, progression: progressionOf(notes, span) })).filter(({ progression }) => progression.length > 0);
  return {
    bars,
    keySaid: key ? `in ${keyName(key)}` : NO_KEY,
    chords: harmony.map(({ track, progression }) => chordsLine(track, progression, reading)),
    notable: [
      ...(key ? harmony.flatMap(({ track, progression }) => harmonyNotes(track, progression, key, meter)) : []),
      ...playing.flatMap(({ track, notes }) => syncopationNotes(track, notes, reading)),
      ...voiceLeadingNotes(
        playing.map(({ track }) => track),
        reading,
      ),
    ],
  };
}

const LOOKED_FOR = "SAW looked for cadences, a ii–V–I, borrowed chords, syncopation and voice leading.";
const HOW_TO_ANSWER =
  "Answer from these facts in a few plain lines, each naming its bar and beat; when nothing notable was found, say so rather than inventing a reason; word any view of your own as your own; propose no change.";

const barsSaid = ({ startBar, endBar }: WhyBars) => (startBar === endBar ? `bar ${startBar} works` : `bars ${startBar} to ${endBar} work`);

export function whyFactsText(facts: WhyFacts): string {
  const keyed = facts.keySaid.startsWith("in ") ? `, ${facts.keySaid}:` : `. ${facts.keySaid}`;
  return [
    `The user asks why ${barsSaid(facts.bars)}. What SAW's own tools found there${keyed}`,
    facts.chords.length === 0 ? "Chords: none struck (three or more notes together)." : facts.chords.map((line) => `Chords: ${line}`).join("\n"),
    facts.notable.length === 0 ? `Notable: nothing. ${LOOKED_FOR}` : facts.notable.map((line) => `Notable: ${line}`).join("\n"),
    HOW_TO_ANSWER,
  ].join("\n");
}

export const WHY_IT_WORKS = "Why does this work?";

export const whyQuestion = ({ startBar, endBar }: WhyBars): string => (startBar === endBar ? `Why does bar ${startBar} work?` : `Why do bars ${startBar} to ${endBar} work?`);

export function selectedBars(notes: readonly Pick<NoteView, "startTick">[], ticksPerBar: number): WhyBars | null {
  if (notes.length === 0) return null;
  const bars = notes.map((note) => Math.floor(note.startTick / ticksPerBar) + 1);
  return { startBar: Math.min(...bars), endBar: Math.max(...bars) };
}

export const kitsOf = (tracks: readonly TrackView[], sounds: readonly SoundView[]): Set<TrackId> =>
  new Set(tracks.filter((track) => sounds.some((sound) => sound.id === track.sound && sound.kit)).map((track) => track.id));
