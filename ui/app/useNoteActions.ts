import { useCallback, type RefObject } from "react";

import { anyStartsFrom, clearedIfStartsWith, shiftedLater } from "../appView";
import type { AddNote, Bridge, EditCommand, EditResult, NoteRef, NoteView, ProjectView, TrackId } from "../bridge";
import { clipsOf, noteStep, oneEditOfNotes } from "../clipCommands";
import { notesCopied, notesOn, type Clipboard } from "../clipboard";
import { edgeCrossed, edgeCrossedWords, HELD_AT_AN_EDGE, heldAtEdgeWords, PAST_THE_PROJECT_END } from "../pianoRoll/clipRoom";
import { repeatsUnderAStart, repeatWords } from "../pianoRoll/clipLoop";
import { copyOf, duplicateShift, pasteAt, type PlacedNote } from "../pianoRoll/editing";
import type { DragEffect } from "../pianoRoll/PianoRoll";
import type { LatestRef } from "./latest";
import type { SetNotice } from "./setNotice";
import type { EditResults } from "./useEditResults";

const NOT_DUPLICATED = "Could not duplicate";
const NOT_PASTED = "Could not paste";
const NOTE_NOT_ADDED = "Could not add the note";
const NOTES_NOT_MOVED = "Could not move the notes";
const ADD_REFUSALS = [NOT_DUPLICATED, NOT_PASTED];

export interface NoteActionsShell {
  readonly bridge: Bridge;
  readonly project: ProjectView | null;
  readonly chosenNotes: NoteView[];
  readonly selection: NoteRef[];
  readonly grid: number;
  readonly latest: LatestRef;
  readonly playheadNow: RefObject<number>;
  readonly clipboard: RefObject<Clipboard>;
  readonly selectionBeforeStep: RefObject<Map<number, NoteRef[]>>;
  readonly handStep: EditResults["handStep"];
  readonly showOrSay: EditResults["showOrSay"];
  readonly stepOrSay: EditResults["stepOrSay"];
  readonly edit: EditResults["edit"];
  readonly setDragEffect: (effect: DragEffect | null) => void;
  readonly setNotice: SetNotice;
}

export function useNoteActions({
  bridge,
  project,
  chosenNotes,
  selection,
  grid,
  latest,
  playheadNow,
  clipboard,
  selectionBeforeStep,
  handStep,
  showOrSay,
  stepOrSay,
  edit,
  setDragEffect,
  setNotice,
}: NoteActionsShell) {
  const intoRepeats = useCallback((starts: readonly number[], trackId: TrackId, refused: string) => {
    const { whole } = latest.current;
    const looped = whole ? repeatsUnderAStart(starts, clipsOf(whole, trackId)) : undefined;
    if (!whole || !looped) return false;
    setNotice(`${refused}: ${repeatWords(looped, whole.ticksPerBar)}.`);
    return true;
  }, []);

  const addAsOneEdit = useCallback(
    (notes: PlacedNote[], refused: string) => {
      if (!project || project.trackId === null) return;
      const { trackId, lengthTicks } = project;
      if (anyStartsFrom(notes, lengthTicks)) {
        setNotice(`${refused}: ${PAST_THE_PROJECT_END}`);
        return;
      }
      if (intoRepeats(notes.map((note) => note.startTick), trackId, refused)) return;
      const adds: AddNote[] = notes.map((note) => ({ type: "addNote", trackId, ...note }));
      const result = handStep(oneEditOfNotes(adds, clipsOf(latest.current.whole, trackId), lengthTicks));
      const remember = (made: EditResult) => {
        const step = made.project.doneSteps.at(-1);
        if (step !== undefined) selectionBeforeStep.current.set(step, selection);
      };
      showOrSay(result, refused, remember, ADD_REFUSALS);
    },
    [handStep, intoRepeats, project, selection, showOrSay],
  );

  const duplicate = useCallback(() => {
    const originals = chosenNotes;
    if (originals.length === 0) return;
    const shift = duplicateShift(originals, grid);
    addAsOneEdit(shiftedLater(originals, shift), NOT_DUPLICATED);
  }, [chosenNotes, grid, addAsOneEdit]);

  const copy = useCallback(() => {
    if (chosenNotes.length === 0) return false;
    clipboard.current = notesCopied(copyOf(chosenNotes, grid));
    return true;
  }, [chosenNotes, grid]);

  const paste = useCallback(
    () => addAsOneEdit(pasteAt(notesOn(clipboard.current), playheadNow.current, grid), NOT_PASTED),
    [addAsOneEdit, grid],
  );

  const editOnRoll = useCallback(
    (command: EditCommand) => {
      if (command.type !== "addNote") return edit(command);
      if (intoRepeats([command.startTick], command.trackId, NOTE_NOT_ADDED)) return;
      stepOrSay(noteStep(command, clipsOf(latest.current.whole, command.trackId)), NOTE_NOT_ADDED);
    },
    [edit, intoRepeats, stepOrSay],
  );

  const showDragEffect = useCallback(
    (effect: DragEffect | null) => {
      setDragEffect(effect);
      const edge = effect?.heldAt;
      setNotice(project && edge ? heldAtEdgeWords(edge, project.ticksPerBar) : clearedIfStartsWith(HELD_AT_AN_EDGE));
    },
    [project],
  );

  const moveSelection = useCallback(
    (deltaTicks: number, deltaPitch: number) => {
      const edge = project && edgeCrossed(chosenNotes, deltaTicks, project);
      if (project && edge) return setNotice(`${NOTES_NOT_MOVED}: ${edgeCrossedWords(edge, project.ticksPerBar)}`);
      setNotice(clearedIfStartsWith(NOTES_NOT_MOVED));
      edit({ type: "moveNotes", notes: selection, deltaTicks, deltaPitch });
    },
    [chosenNotes, edit, project, selection],
  );

  const auditionPad = useCallback((pitch: number) => void bridge.auditionPad(pitch).catch(console.error), [bridge]);

  const setVelocities = useCallback(
    (notes: readonly (NoteRef & { velocity: number })[]) =>
      edit({ type: "setVelocities", notes: notes.map(({ clipId, noteId, velocity }) => ({ clipId, noteId, velocity })) }),
    [edit],
  );

  return { duplicate, copy, paste, editOnRoll, showDragEffect, moveSelection, auditionPad, setVelocities };
}
