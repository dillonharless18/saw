import { useCallback, useMemo, type Dispatch, type RefObject, type SetStateAction } from "react";

import { clearedIfStartsWith, tookBackStep } from "../appView";
import type { Bridge, EditCommand, EditResult, HandStep, NoteRef, ProjectView, Selected } from "../bridge";
import { messageOf } from "../errors";
import { askingFirst, commandStep, inTurn, keptTheProposal } from "../handStep";
import { isOlderThanShown } from "../newerProject";
import { ANY_REFUSED_EDIT, refusedWords } from "../refusedEdit";
import { afterChange } from "../selection";
import { neighbourAfter, trackToShowAfter, type TrackToShow } from "../tracks";
import { useAskingSwitch } from "../useAskingSwitch";
import { useDiscardQuestion } from "../useDiscardQuestion";
import type { LatestRef } from "./latest";
import type { SetNotice } from "./setNotice";

export const TRACK_DELETED = "Deleted ";

export interface EditResults {
  readonly show: <Made extends EditResult>(result: Promise<Made>, after?: (made: Made) => void) => void;
  readonly showOrSay: <Made extends EditResult>(result: Promise<Made>, refused: string, then: (made: Made) => void, settles?: string[]) => Promise<boolean>;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly handStep: (step: HandStep) => Promise<EditResult>;
  readonly edit: (command: EditCommand) => void;
  readonly undoStep: (step: number) => void;
  readonly stepOrSay: (step: HandStep, refused: string) => Promise<boolean>;
  readonly editOrSay: (command: EditCommand, refused: string) => Promise<boolean>;
  readonly discardAnswer: ((yes: boolean) => void) | null;
  readonly stopAsking: () => void;
}

export interface EditResultsShell {
  readonly bridge: Bridge;
  readonly latest: LatestRef;
  readonly stepAnUndoWouldUndo: RefObject<number | undefined>;
  readonly selectionBeforeStep: RefObject<Map<number, NoteRef[]>>;
  readonly setWhole: (sent: ProjectView) => void;
  readonly setWantedTrack: (trackId: number | null) => void;
  readonly setPicked: Dispatch<SetStateAction<Selected>>;
  readonly setCoreAnswers: Dispatch<SetStateAction<number>>;
  readonly setNotice: SetNotice;
}

export function useEditResults({ bridge, latest, stepAnUndoWouldUndo, selectionBeforeStep, setWhole, setWantedTrack, setPicked, setCoreAnswers, setNotice }: EditResultsShell): EditResults {
  const isStale = useCallback((project: ProjectView) => isOlderThanShown(latest.current.whole, project), []);

  const followChange = useCallback((project: ProjectView, pickTrack: TrackToShow) => {
    const { whole: was, shownTrack } = latest.current;
    if (isOlderThanShown(was, project)) return;
    setWhole(project);
    const next = was ? pickTrack(was, project, shownTrack) : null;
    if (next !== null) setWantedTrack(next);
  }, []);

  const show = useCallback(<Made extends EditResult>(result: Promise<Made>, after?: (made: Made) => void) => {
    result
      .finally(() => setCoreAnswers((count) => count + 1))
      .then((made) => {
        const { project, notes } = made;
        const step = stepAnUndoWouldUndo.current;
        const undone = tookBackStep(step, project.doneSteps);
        followChange(project, (was, now, shownTrack) => trackToShowAfter(was, now, shownTrack, undone));
        setNotice(clearedIfStartsWith(TRACK_DELETED));
        const selectedBeforeUndone = undone ? selectionBeforeStep.current.get(step) : undefined;
        if (!isStale(project)) setPicked((current) => afterChange(current, { made: notes, selectedBeforeUndone, notesNow: project.notes }));
        after?.(made);
      })
      .catch((error) => {
        if (keptTheProposal(error)) return;
        console.error("edit rejected:", error);
        void bridge.getProject().then(setWhole);
      });
  }, [bridge, followChange, isStale]);

  const showChangeMadeElsewhere = useCallback(
    (project: ProjectView) => {
      if (isStale(project)) return;
      followChange(project, neighbourAfter);
      setPicked((current) => afterChange(current, { made: [], selectedBeforeUndone: undefined, notesNow: project.notes }));
    },
    [followChange, isStale],
  );

  const showOrSay = useCallback(
    <Made extends EditResult>(result: Promise<Made>, refused: string, then: (made: Made) => void, settles: string[] = [refused]) => {
      show(result, (made) => {
        setNotice(clearedIfStartsWith(...settles));
        then(made);
      });
      return result.then(
        () => true,
        (error) => {
          if (!keptTheProposal(error)) setNotice(`${refused}: ${messageOf(error)}`);
          return false;
        },
      );
    },
    [show],
  );

  const { discardAnswer, askToDiscard } = useDiscardQuestion();
  const { askingIsOn, stopAsking } = useAskingSwitch(bridge);
  const handStep = useMemo(
    () =>
      inTurn(
        askingFirst(bridge, {
          askingIsOn,
          openProposal: () => latest.current.whole?.proposal?.id ?? null,
          toDiscard: askToDiscard,
        }),
      ),
    [bridge, askToDiscard, askingIsOn],
  );
  const undoStep = useCallback((step: number) => show(handStep({ type: "undoStep", step })), [handStep, show]);

  const stepOrSay = useCallback(
    (step: HandStep, refused: string) => showOrSay(handStep(step), refused, () => {}),
    [handStep, showOrSay],
  );
  const editOrSay = useCallback(
    (command: EditCommand, refused: string) => stepOrSay(commandStep(command), refused),
    [stepOrSay],
  );
  const edit = useCallback(
    (command: EditCommand) => void showOrSay(handStep(commandStep(command)), refusedWords(command), () => {}, [...ANY_REFUSED_EDIT]),
    [handStep, showOrSay],
  );

  return { show, showOrSay, showChangeMadeElsewhere, handStep, edit, undoStep, stepOrSay, editOrSay, discardAnswer, stopAsking };
}
