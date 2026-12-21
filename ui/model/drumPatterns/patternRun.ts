import type { AddNote, EditCommand, HandStep, NotesWrite, NoteView, ProjectView, TrackId } from "../../bridge";
import { clipsOf, oneEditOfNotes } from "../../clipCommands";
import { repeatsUnderAStart, repeatWords } from "../../pianoRoll/clipLoop";
import { pitchName } from "../../pianoRoll/noteText";
import { barRangeAsked, barSpanIn, type Bars, type TrackBars } from "../barRange";
import { lineOf } from "../noteLines";
import { inPlainWords, invalidInput, isOneOf, type Checked } from "../toolRequests";
import { meterOf } from "../voicing/voiceChordsRun";
import { DRUM_PATTERNS, PAD_WORDS, padsOf, patternHits, PATTERN_IDS, type PatternId, type Struck } from "./patterns";

export interface PatternAsked extends Bars {
  pattern: PatternId;
}

export interface PatternWritten {
  write: NotesWrite;
  told: string;
}

export function patternAsked(input: unknown): Checked<PatternAsked> {
  const bars = barRangeAsked(input, {
    unnamedTrack: "track must name a drum kit's track exactly as listed.",
    onlyOneBar: "start_bar and end_bar must both be bars counted from 1, or both 0 for the whole song.",
  });
  if ("refusal" in bars) return bars;
  const { pattern } = (input ?? {}) as Record<string, unknown>;
  if (!isOneOf(PATTERN_IDS, pattern)) return invalidInput(`pattern must be one of: ${PATTERN_IDS.join(", ")}.`);
  return { request: { ...bars.request, pattern } };
}

const isKit = (project: ProjectView, span: TrackBars) => project.sounds.some((sound) => sound.id === span.track.sound && sound.kit);

const wordOfPadName = (name: string): string => name.replace(/ /g, "-");

const pitchesOfPads = (project: ProjectView): ReadonlyMap<string, number> => new Map(project.pads.map((pad) => [wordOfPadName(pad.name), pad.pitch]));

const padWordAt = (project: ProjectView, pitch: number): string | undefined => {
  const pad = project.pads.find((each) => each.pitch === pitch);
  return pad && wordOfPadName(pad.name);
};

interface Played extends Struck {
  pitch: number;
}

interface Planned {
  span: TrackBars;
  hits: Played[];
  replaced: NoteView[];
  kept: NoteView[];
}

function pitched(project: ProjectView, hits: readonly Struck[]): Checked<Played[]> {
  const pitches = pitchesOfPads(project);
  const missing = hits.find((hit) => !pitches.has(hit.pad));
  if (missing) return invalidInput(`the kit has no ${missing.pad} pad.`);
  return { request: hits.map((hit) => ({ ...hit, pitch: pitches.get(hit.pad) ?? 0 })) };
}

function placedHits(project: ProjectView, pattern: PatternId, { track, fromTick, startBar, endBar }: TrackBars): Checked<Played[]> {
  const written = patternHits(pattern, endBar - startBar + 1, project.timeSignature);
  if ("refusal" in written) return invalidInput(written.refusal);
  const placed = written.request.map((hit) => ({ ...hit, tick: hit.tick + fromTick }));
  const looped = repeatsUnderAStart(
    placed.map((hit) => hit.tick),
    clipsOf(project, track.id),
  );
  if (looped) return invalidInput(`${repeatWords(looped, project.ticksPerBar)}.`);
  return pitched(project, placed);
}

function replacedAndKept(project: ProjectView, pattern: PatternId, { track, fromTick, toTick }: TrackBars): Pick<Planned, "replaced" | "kept"> {
  const pads = padsOf(pattern);
  const inTheBars = project.notes.filter((note) => note.trackId === track.id && note.startTick >= fromTick && note.startTick < toTick);
  const onAPatternPad = (note: NoteView) => {
    const word = padWordAt(project, note.pitch);
    return isOneOf(PAD_WORDS, word) && pads.has(word);
  };
  return { replaced: inTheBars.filter(onAPatternPad), kept: inTheBars.filter((note) => !onAPatternPad(note)) };
}

function planned(project: ProjectView, asked: PatternAsked): Checked<Planned> {
  const span = barSpanIn(project, asked);
  if ("refusal" in span) return span;
  if (!isKit(project, span.request)) {
    return invalidInput(`${span.request.track.name} isn't a drum kit, and a pattern is written on a drum kit's pads. Name a drum kit's track, or make one with change_track.`);
  }
  const hits = placedHits(project, asked.pattern, span.request);
  if ("refusal" in hits) return hits;
  return { request: { span: span.request, hits: hits.request, ...replacedAndKept(project, asked.pattern, span.request) } };
}

const padsText = (id: PatternId) => {
  const pads = PAD_WORDS.filter((pad) => padsOf(id).has(pad));
  return `${pads.slice(0, -1).join(", ")} and ${pads.at(-1)}`;
};

function toldOf(asked: PatternAsked, { span }: Planned): string {
  const pattern = DRUM_PATTERNS[asked.pattern];
  const head = `Proposed ${pattern.name} on ${span.track.name}, bars ${span.startBar} to ${span.endBar}, from ${pattern.source}.`;
  const replaced = `In those bars it replaced the ${padsText(asked.pattern)} hits; other pads stay.`;
  return [head, replaced, pattern.standIns].filter((part) => part !== "").join(" ");
}

export function patternWrite(project: ProjectView, asked: PatternAsked): Checked<PatternWritten> {
  const plan = planned(project, asked);
  if ("refusal" in plan) return plan;
  const meter = meterOf(project);
  const { span, hits, kept } = plan.request;
  const keptLines = kept.map((note) => lineOf(note.startTick, padWordAt(project, note.pitch) ?? pitchName(note.pitch), note.durationTicks, note.velocity, meter));
  const hitLines = hits.map((hit) => lineOf(hit.tick, hit.pad, hit.lengthTicks, hit.velocity, meter));
  return {
    request: {
      write: {
        track: span.track.name,
        startBar: span.startBar,
        endBar: span.endBar,
        notes: [...keptLines, ...hitLines].join("\n"),
        variation: null,
        summary: DRUM_PATTERNS[asked.pattern].summary,
      },
      told: toldOf(asked, plan.request),
    },
  };
}

export function patternHandStep(project: ProjectView, trackId: TrackId, asked: Omit<PatternAsked, "track">): Checked<HandStep> {
  const track = project.tracks.find((each) => each.id === trackId);
  if (!track) return { refusal: "There is no such track." };
  const plan = planned(project, { ...asked, track: track.name });
  if ("refusal" in plan) return { refusal: inPlainWords(plan.refusal) };
  const { hits, replaced } = plan.request;
  const adds: AddNote[] = hits.map((hit) => ({ type: "addNote", trackId, pitch: hit.pitch, startTick: hit.tick, durationTicks: hit.lengthTicks, velocity: hit.velocity }));
  const deletes: EditCommand[] = replaced.length === 0 ? [] : [{ type: "deleteNotes", notes: replaced.map(({ clipId, noteId }) => ({ clipId, noteId })) }];
  const { commands } = oneEditOfNotes(adds, clipsOf(project, trackId), project.lengthTicks);
  return { request: { type: "commands", commands: [...deletes, ...commands] } };
}
