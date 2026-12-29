import { useCallback, type Dispatch, type RefObject, type SetStateAction } from "react";

import { anyStartsFrom, selectionOrEveryNote, shiftedLater } from "../appView";
import type { AddNote, Bridge, EditCommand, EditResult, NoteRef, NoteView, ProjectView, Selected, TrackId, VelocityNote } from "../bridge";
import { clipsOf, noteStep, oneEditOfNotes } from "../clipCommands";
import { notesCopied, notesOn, type Clipboard } from "../clipboard";
import { edgeCrossed, edgeCrossedWords, heldAtEdgeWords, PAST_THE_PROJECT_END } from "../pianoRoll/clipRoom";
import { repeatsUnderAStart, repeatWords } from "../pianoRoll/clipLoop";
import { copyOf, duplicateShift, pasteAt, type PlacedNote } from "../pianoRoll/editing";
import type { DragEffect } from "../pianoRoll/PianoRoll";
import { commandStep } from "../handStep";
import { ANY_REFUSED_EDIT, NOTE_NOT_ADDED, NOTES_NOT_MOVED, refusedWords } from "../refusedEdit";
import type { LatestRef } from "./latest";
import { cleared, refusal, said, type Tell } from "../notice";
import type { EditResults } from "./useEditResults";

const NOT_DUPLICATED = "Could not duplicate";
const NOT_PASTED = "Could not paste";
const ADD_REFUSALS = [NOT_DUPLICATED, NOT_PASTED];
const NOTES_HELD = "notes held at an edge";

export interface NoteActionsShell {
  readonly bridge: Bridge;
  readonly project: ProjectView | null;
  readonly chosenNotes: NoteView[];
  readonly selection: NoteRef[];
  readonly picked: Selected;
  readonly setPicked: Dispatch<SetStateAction<Selected>>;
  readonly grid: number;
  readonly latest: LatestRef;
  readonly playheadNow: RefObject<number>;
  readonly clipboard: RefObject<Clipboard>;
  readonly selectionBeforeStep: RefObject<Map<number, NoteRef[]>>;
  readonly stepsKeepingTheSelection: RefObject<Set<number>>;
  readonly handStep: EditResults["handStep"];
  readonly showOrSay: EditResults["showOrSay"];
  readonly stepOrSay: EditResults["stepOrSay"];
  readonly edit: EditResults["edit"];
  readonly setDragEffect: (effect: DragEffect | null) => void;
  readonly tell: Tell;
}

export function useNoteActions({
  bridge,
  project,
  chosenNotes,
  selection,
  picked,
  setPicked,
  grid,
  latest,
  playheadNow,
  clipboard,
  selectionBeforeStep,
  stepsKeepingTheSelection,
  handStep,
  showOrSay,
  stepOrSay,
  edit,
  setDragEffect,
  tell,
}: NoteActionsShell) {
  const intoRepeats = useCallback((starts: readonly number[], trackId: TrackId, refused: string) => {
    const { whole } = latest.current;
    const looped = whole ? repeatsUnderAStart(starts, clipsOf(whole, trackId)) : undefined;
    if (!whole || !looped) return false;
    tell(said(refusal(refused), `${refused}: ${repeatWords(looped, whole.ticksPerBar)}.`));
    return true;
  }, []);

  const rememberSelectionFor = useCallback(
    (made: EditResult) => {
      const step = made.project.doneSteps.at(-1);
      if (step !== undefined) selectionBeforeStep.current.set(step, selection);
    },
    [selection],
  );

  const addAsOneEdit = useCallback(
    (notes: PlacedNote[], refused: string) => {
      if (!project || project.trackId === null) return;
      const { trackId, lengthTicks } = project;
      if (anyStartsFrom(notes, lengthTicks)) {
        tell(said(refusal(refused), `${refused}: ${PAST_THE_PROJECT_END}`));
        return;
      }
      if (intoRepeats(notes.map((note) => note.startTick), trackId, refused)) return;
      const adds: AddNote[] = notes.map((note) => ({ type: "addNote", trackId, ...note }));
      const result = handStep(oneEditOfNotes(adds, clipsOf(latest.current.whole, trackId), lengthTicks));
      void showOrSay(result, refused, rememberSelectionFor, ADD_REFUSALS);
    },
    [handStep, intoRepeats, project, rememberSelectionFor, showOrSay],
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
      void stepOrSay(noteStep(command, clipsOf(latest.current.whole, command.trackId)), NOTE_NOT_ADDED);
    },
    [edit, intoRepeats, stepOrSay],
  );

  const showDragEffect = useCallback(
    (effect: DragEffect | null) => {
      setDragEffect(effect);
      const edge = effect?.heldAt;
      tell(project && edge ? said(NOTES_HELD, heldAtEdgeWords(edge, project.ticksPerBar)) : cleared(NOTES_HELD));
    },
    [project],
  );

  const moveSelection = useCallback(
    (deltaTicks: number, deltaPitch: number) => {
      const edge = project && edgeCrossed(chosenNotes, deltaTicks, project);
      if (project && edge) return tell(said(refusal(NOTES_NOT_MOVED), `${NOTES_NOT_MOVED}: ${edgeCrossedWords(edge, project.ticksPerBar)}`));
      tell(cleared(refusal(NOTES_NOT_MOVED)));
      edit({ type: "moveNotes", notes: selection, deltaTicks, deltaPitch });
    },
    [chosenNotes, edit, project, selection],
  );

  const auditionPad = useCallback((pitch: number) => void bridge.auditionPad(pitch).catch(console.error), [bridge]);

  const setVelocities = useCallback(
    (notes: readonly VelocityNote[]) =>
      edit({ type: "setVelocities", notes: notes.map(({ clipId, noteId, velocity }) => ({ clipId, noteId, velocity })) }),
    [edit],
  );

  const editKeepingTheSelection = useCallback(
    (command: EditCommand) => {
      const kept = picked;
      const keep = (made: EditResult) => {
        rememberSelectionFor(made);
        const step = made.project.doneSteps.at(-1);
        if (step !== undefined) stepsKeepingTheSelection.current.add(step);
        setPicked(kept);
      };
      void showOrSay(handStep(commandStep(command)), refusedWords(command), keep, [...ANY_REFUSED_EDIT]);
    },
    [handStep, picked, rememberSelectionFor, setPicked, showOrSay],
  );

  const setVelocitiesKeepingSelection = useCallback(
    (notes: VelocityNote[]) => editKeepingTheSelection({ type: "setVelocities", notes }),
    [editKeepingTheSelection],
  );

  const editSelectionOrTrack = useCallback(
    (commandOn: (notes: NoteRef[]) => EditCommand) => {
      const command = commandOn(selectionOrEveryNote(selection, project?.notes ?? []));
      if (selection.length > 0) edit(command);
      else editKeepingTheSelection(command);
    },
    [selection, project, edit, editKeepingTheSelection],
  );

  return { duplicate, copy, paste, editOnRoll, showDragEffect, moveSelection, auditionPad, setVelocities, setVelocitiesKeepingSelection, editSelectionOrTrack };
}
