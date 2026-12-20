import type { AddNote, EditCommand, HandStep, NotesWrite, NoteView, ProjectView, TrackId } from "../../bridge";
import { oneEditOfNotes, clipsOf } from "../../clipCommands";
import { pitchName } from "../../pianoRoll/noteText";
import { barRangeAsked, barSpanIn, type Bars, type TrackBars } from "../barRange";
import { lineOf } from "../noteLines";
import { invalidInput, isOneOf, type Checked } from "../toolRequests";
import { meterOf } from "../voicing/voiceChordsRun";
import { DRUM_PATTERNS, PAD_PITCHES, padAt, padsOf, patternHits, PATTERN_IDS, type PatternId, type Struck } from "./patterns";

const INVALID = "INVALID_INPUT: ";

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

interface Planned {
  span: TrackBars;
  hits: Struck[];
  replaced: NoteView[];
  kept: NoteView[];
}

function planned(project: ProjectView, asked: PatternAsked): Checked<Planned> {
  const span = barSpanIn(project, asked);
  if ("refusal" in span) return span;
  if (!isKit(project, span.request)) {
    return invalidInput(`${span.request.track.name} isn't a drum kit, and a pattern is written on a drum kit's pads. Name a drum kit's track, or make one with change_track.`);
  }
  const { fromTick, toTick, startBar, endBar } = span.request;
  const written = patternHits(asked.pattern, endBar - startBar + 1, project.timeSignature);
  if ("refused" in written) return invalidInput(written.refused);
  const pads = padsOf(asked.pattern);
  const inTheBars = project.notes.filter((note) => note.trackId === span.request.track.id && note.startTick >= fromTick && note.startTick < toTick);
  const playsOnAPatternPad = (note: NoteView) => {
    const pad = padAt(note.pitch);
    return pad !== undefined && pads.has(pad);
  };
  return {
    request: {
      span: span.request,
      hits: written.hits.map((hit) => ({ ...hit, tick: hit.tick + fromTick })),
      replaced: inTheBars.filter(playsOnAPatternPad),
      kept: inTheBars.filter((note) => !playsOnAPatternPad(note)),
    },
  };
}

const padsText = (id: PatternId) => {
  const pads = [...padsOf(id)].sort((one, other) => Object.keys(PAD_PITCHES).indexOf(one) - Object.keys(PAD_PITCHES).indexOf(other));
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
  const keptLines = kept.map((note) => lineOf(note.startTick, padAt(note.pitch) ?? pitchName(note.pitch), note.durationTicks, note.velocity, meter));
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

const inPlainWords = (refusal: string) => (refusal.startsWith(INVALID) ? refusal.slice(INVALID.length) : refusal);

export function patternHandStep(project: ProjectView, trackId: TrackId, asked: Omit<PatternAsked, "track">): Checked<HandStep> {
  const track = project.tracks.find((each) => each.id === trackId);
  if (!track) return { refusal: "There is no such track." };
  const plan = planned(project, { ...asked, track: track.name });
  if ("refusal" in plan) return { refusal: inPlainWords(plan.refusal) };
  const { hits, replaced } = plan.request;
  const adds: AddNote[] = hits.map((hit) => ({ type: "addNote", trackId, pitch: PAD_PITCHES[hit.pad], startTick: hit.tick, durationTicks: hit.lengthTicks, velocity: hit.velocity }));
  const deletes: EditCommand[] = replaced.length === 0 ? [] : [{ type: "deleteNotes", notes: replaced.map(({ clipId, noteId }) => ({ clipId, noteId })) }];
  const step = oneEditOfNotes(adds, clipsOf(project, trackId), project.lengthTicks);
  const commands = step.type === "commands" ? step.commands : [];
  return { request: { type: "commands", commands: [...deletes, ...commands] } };
}
