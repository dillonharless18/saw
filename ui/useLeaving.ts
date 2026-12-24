import { useCallback, useEffect, useRef, useState } from "react";
import type { Bridge, NamedProject, ProjectView } from "./bridge";
import type { ConversationSaved } from "./chat/savedConversation";
import { messageOf } from "./errors";
import { leavingStep, NOT_LEAVING, tellsTheShellWhenShown, type Asking, type Leaving, type LeavingEvent, type LeavingFor } from "./leaving";
import { onceDrawn } from "./onceDrawn";

type MusicSaved = NamedProject | null | { readonly failed: string };

export interface LeavingShell {
  readonly bridge: Bridge;
  readonly projectWorkUnderWay: { current: boolean };
  readonly showNewDialog: (unsavedLetGo: boolean) => void;
  readonly openAnother: (unsavedLetGo: boolean) => void;
  readonly makeChosenNew: (unsavedLetGo: boolean) => void;
  readonly openChosen: (unsavedLetGo: boolean) => void;
  readonly revertToChosen: () => void;
  readonly setWhole: (sent: ProjectView) => void;
  readonly showSaved: (saved: NamedProject) => Promise<ConversationSaved>;
}

export function useLeaving({ bridge, projectWorkUnderWay, showNewDialog, openAnother, makeChosenNew, openChosen, revertToChosen, setWhole, showSaved }: LeavingShell) {
  const [leaving, setLeaving] = useState<Leaving>(NOT_LEAVING);
  const leavingNow = useRef(leaving);

  const saveMusic = useCallback(async (): Promise<MusicSaved> => {
    projectWorkUnderWay.current = true;
    try {
      return await bridge.saveProject(false);
    } catch (error) {
      return { failed: messageOf(error) };
    } finally {
      projectWorkUnderWay.current = false;
    }
  }, [bridge, projectWorkUnderWay]);

  const musicUnsavedNow = useCallback(() => bridge.musicUnsavedNow().catch(() => true), [bridge]);

  const stepLeaving = useCallback(
    function step(event: LeavingEvent) {
      const { next, action } = leavingStep(leavingNow.current, event);
      leavingNow.current = next;
      setLeaving(next);
      const goAheadWith: Record<LeavingFor, (unsavedLetGo: boolean) => void> = {
        new: showNewDialog,
        open: openAnother,
        newChosen: makeChosenNew,
        openChosen,
        revert: revertToChosen,
        quit: () => void bridge.quit(),
      };
      const saveToLeave = async (startedFor: Asking | null) => {
        const saved = await saveMusic();
        if (saved !== null && "failed" in saved) return step({ kind: "musicSaveEnded", outcome: saved });
        step({ kind: "musicSaveEnded", outcome: { saved: saved !== null } });
        if (saved === null) return;
        const conversation = await showSaved(saved);
        const musicStillUnsaved = saved.project.unsaved || (await musicUnsavedNow());
        step({ kind: "conversationSaved", startedFor, musicStillUnsaved, conversation });
      };
      const quitIfSaved = async () => {
        const quitting = await bridge.quitIfSaved().catch((error: unknown) => ({ failed: messageOf(error) }));
        step({ kind: "quitIfSavedAnswered", quitting });
      };
      switch (action.kind) {
        case "goAhead":
          return goAheadWith[action.for](action.unsavedLetGo);
        case "callOffQuit":
          return void bridge.callOffQuit();
        case "quitIfSaved":
          return void quitIfSaved();
        case "saveMusic":
          return void saveToLeave(next.asking);
        case "reloadProject":
          return void bridge.getProject().then(setWhole);
      }
    },
    [bridge, makeChosenNew, musicUnsavedNow, openAnother, openChosen, revertToChosen, saveMusic, setWhole, showNewDialog, showSaved],
  );

  useEffect(() => bridge.onQuitRequested(() => stepLeaving({ kind: "quitRequested" })), [bridge, stepLeaving]);

  const askingToLeave = leaving.asking;
  useEffect(() => {
    if (!askingToLeave || !tellsTheShellWhenShown(askingToLeave.for)) return;
    return onceDrawn(() => void bridge.quitPromptShown());
  }, [bridge, askingToLeave]);

  const cancelLeaving = useCallback(() => stepLeaving({ kind: "cancelled" }), [stepLeaving]);
  const saveThenLeave = useCallback(
    () => stepLeaving({ kind: "saveAsked", anotherUnderWay: projectWorkUnderWay.current }),
    [stepLeaving, projectWorkUnderWay],
  );
  const leaveWithoutSaving = useCallback(() => stepLeaving({ kind: "dontSave" }), [stepLeaving]);

  return { leaving, stepLeaving, cancelLeaving, saveThenLeave, leaveWithoutSaving };
}
