import { noteKey, noteKeys, type KindOfChangeView, type NoteRef, type PadView, type ProjectOpening, type ProjectView, type ProposalView, type SoundView } from "./bridge";
import { MASTER_AT_REST } from "./MasterRow";
import { sungAs, type PlacedNote } from "./pianoRoll/editing";
import { barsText, noteText, spanText, type Meter } from "./pianoRoll/noteText";
import type { View } from "./pianoRoll/view";
import { REVERB_AT_REST } from "./reverbSettings";
import type { ShownProject } from "./tracks";

export const GRID_OPTIONS = [
  { label: "1/4", ticks: 960 },
  { label: "1/8", ticks: 480 },
  { label: "1/16", ticks: 240 },
  { label: "1/32", ticks: 120 },
];

export const gridLabel = (ticks: number) => GRID_OPTIONS.find((option) => option.ticks === ticks)?.label ?? `${ticks} ticks`;

export const UNTITLED = "Untitled";
const NO_NOTES: NoteRef[] = [];

const OPENING = "Opening…";
const CLAUDE_STILL_ANSWERING = "Claude is still answering. Wait for it to finish before starting a new project.";

export function newProjectBlockedBecause(opening: boolean, claudeBusy: boolean): string | null {
  if (opening) return OPENING;
  if (claudeBusy) return CLAUDE_STILL_ANSWERING;
  return null;
}

const STILL_STARTING_A_PLUGIN =
  "Still starting a plugin. If it showed a window of its own, such as an update prompt, it may be waiting for your answer there.";

const pluginsLeftToStart = ({ started, of }: ProjectOpening) => of - started > 0;

export function openingWords(opening: ProjectOpening, longWhile: boolean): string {
  const named = `Opening “${opening.name}”…`;
  if (opening.of === 0) return named;
  const counted = `${named} starting plugins, ${opening.started} of ${opening.of}.`;
  return longWhile && pluginsLeftToStart(opening) ? `${counted} ${STILL_STARTING_A_PLUGIN}` : counted;
}

export const windowTitle = (name: string, unsaved: boolean) => (unsaved ? `${name} — Edited` : name);

export function onlyNotesThere<T extends NoteRef>(picked: readonly T[], notesThere: readonly NoteRef[]): T[] {
  const there = noteKeys(notesThere);
  return picked.filter((note) => there.has(noteKey(note)));
}

export function selectedOnTrack(picked: NoteRef[], trackNotes: readonly NoteRef[] | null): NoteRef[] {
  return trackNotes ? onlyNotesThere(picked, trackNotes) : NO_NOTES;
}

export const tookBackStep = (step: number | undefined, doneSteps: readonly number[]): step is number =>
  step !== undefined && !doneSteps.includes(step);

export interface ChangeSelection {
  current: NoteRef[];
  made: NoteRef[];
  selectedBeforeUndone: NoteRef[] | undefined;
  notesNow: readonly NoteRef[];
}

export function selectionAfterChange({ current, made, selectedBeforeUndone, notesNow }: ChangeSelection): NoteRef[] {
  if (selectedBeforeUndone) return onlyNotesThere(selectedBeforeUndone, notesNow);
  return made.length > 0 ? made : onlyNotesThere(current, notesNow);
}

export const clearedIfStartsWith =
  (...openings: string[]) =>
  (notice: string | null): string | null =>
    notice && openings.some((opening) => notice.startsWith(opening)) ? null : notice;

export const clearedIf =
  (said: string) =>
  (notice: string | null): string | null =>
    notice === said ? null : notice;

export const trackNameOf = (whole: ProjectView | null, trackId: number) =>
  whole?.tracks.find((track) => track.id === trackId)?.name ?? "the track";

export const anyStartsFrom = (notes: readonly PlacedNote[], tick: number) => notes.some((note) => note.startTick >= tick);

export const shiftedLater = (notes: readonly PlacedNote[], shift: number): PlacedNote[] =>
  notes.map(({ pitch, startTick, durationTicks, velocity, lyric }) => ({ pitch, startTick: startTick + shift, durationTicks, velocity, ...sungAs(lyric) }));

export function barsInViewText(view: View | null, ticksPerBar: number | null): string | null {
  if (!view || ticksPerBar === null) return null;
  const first = Math.floor(view.startTick / ticksPerBar) + 1;
  const last = Math.max(first, Math.ceil(view.endTick / ticksPerBar));
  return barsText(first, last);
}

export function whereDraggedTo<T extends NoteRef>(notes: readonly T[], landed: readonly T[] | undefined): T[] {
  const landedAt = new Map(landed?.map((note) => [noteKey(note), note]));
  return notes.map((note) => landedAt.get(noteKey(note)) ?? note);
}

export function readoutText(notes: readonly PlacedNote[], meter: Meter, pads: readonly PadView[] | null): string {
  return notes.length === 1 ? noteText(notes[0], meter, pads) : spanText(notes, meter);
}

export const sharedVelocity = (notes: readonly { velocity: number }[]): number | null =>
  notes.every((note) => note.velocity === notes[0].velocity) ? notes[0].velocity : null;

export const selectionKey = (notes: readonly NoteRef[]) => notes.map((note) => `${note.clipId}:${note.noteId}`).join(" ");

export const notesSelectedWord = (count: number) => (count === 1 ? "note" : "notes");

export const noteRefsOf = (notes: readonly NoteRef[]): NoteRef[] => notes.map(({ clipId, noteId }) => ({ clipId, noteId }));

export interface OnScreen {
  project: ProjectView | null;
  trackId: number | null;
  pads: PadView[] | null;
  onDrumTrack: boolean;
  proposal: ProposalView | null;
}

const NOTHING_ON_SCREEN: OnScreen = { project: null, trackId: null, pads: null, onDrumTrack: false, proposal: null };

export function onScreenOf(shown: ShownProject | null): OnScreen {
  if (!shown) return NOTHING_ON_SCREEN;
  const { project, trackId, pads } = shown;
  return { project, trackId, pads: pads ?? null, onDrumTrack: pads != null, proposal: project.proposal ?? null };
}

const NO_PROPOSED_TRACKS: number[] = [];

export const proposedTracksOf = (whole: ProjectView | null): number[] =>
  whole?.proposal?.parts.map((part) => part.trackId) ?? NO_PROPOSED_TRACKS;

export const playsAPlugin = (project: ProjectView | null) => project?.tracks.some((track) => track.plugin !== null || track.effects.length > 0) ?? false;

export const hasUnsavedWork = (project: ProjectView | null, conversationWaitingForFirstSave: boolean) =>
  (project?.unsaved ?? false) || conversationWaitingForFirstSave;

export const latestStepOf = (project: ProjectView | null): number | undefined => project?.doneSteps.at(-1);

const NO_DONE_STEPS_BEFORE_LOAD: readonly number[] = [];
const NO_SOUNDS_BEFORE_LOAD: SoundView[] = [];

export const soundsOf = (whole: ProjectView | null): SoundView[] => whole?.sounds ?? NO_SOUNDS_BEFORE_LOAD;

const NO_KINDS_BEFORE_LOAD: KindOfChangeView[] = [];

export const kindsOf = (whole: ProjectView | null): KindOfChangeView[] => whole?.kindsOfChange ?? NO_KINDS_BEFORE_LOAD;

export const mixOf = (whole: ProjectView | null) => ({
  masterVolume: whole?.masterVolume ?? MASTER_AT_REST,
  reverbSize: whole?.reverbSize ?? REVERB_AT_REST,
  reverbMix: whole?.reverbMix ?? REVERB_AT_REST,
});

export const undoHistoryOf = (project: ProjectView | null) => ({
  doneSteps: project?.doneSteps ?? NO_DONE_STEPS_BEFORE_LOAD,
  redoStep: project?.redoStep ?? null,
});
