import { useCallback, useEffect, useRef, useState, type RefObject } from "react";

import { hasUnsavedWork, newProjectBlockedBecause, playsAPlugin, UNTITLED } from "../appView";
import { asksFirst, type AskFirst, type AudioPicked, type Bridge, type NamedProject, type OpenedProject, type ProjectView } from "../bridge";
import type { ChatHandle } from "../chat/ChatPanel";
import { messageOf } from "../errors";
import { cleared, emptied, joined, said, saidIfQuiet, type Tell } from "../notice";
import type { AlreadyChosen, LeavingTheProjectFor } from "../leaving";
import { titleShown } from "../openingState";
import { useLeaving } from "../useLeaving";
import { useOpeningScreen } from "../useOpeningScreen";
import type { SaveFirstWhy } from "../SaveFirstDialog";
import { useQuestion } from "../useQuestion";
import type { FileWork } from "./useFileWork";

const OPENED = "project opened";
const NOT_REOPENED = "project not reopened";
const SETTINGS_SET_ASIDE = "settings set aside";
const CLAUDE_ANSWERING = "claude answering";
const openedNotice = (words: string | null) => (words === null ? emptied : said(OPENED, words));

const CLAUDE_IS_ANSWERING =
  "Claude is answering. Stop it (⌘.) or wait for it to finish before starting or opening a project.";

type BroughtBack = { readonly backup: string } | { readonly version: string };

export interface ProjectFilesShell {
  readonly bridge: Bridge;
  readonly chat: RefObject<ChatHandle | null>;
  readonly fileWork: FileWork;
  readonly startOn: (opened: ProjectView) => void;
  readonly setWhole: (sent: ProjectView) => void;
  readonly tell: Tell;
  readonly whole: ProjectView | null;
  readonly unsaved: boolean;
  readonly conversationWaitingForFirstSave: boolean;
  readonly claudeBusy: boolean;
  readonly takeUnderway: boolean;
  readonly takeAskedFor: RefObject<boolean>;
}

export function useProjectFiles({
  bridge,
  chat,
  fileWork,
  startOn,
  setWhole,
  tell,
  whole,
  unsaved,
  conversationWaitingForFirstSave,
  claudeBusy,
  takeUnderway,
  takeAskedFor,
}: ProjectFilesShell) {
  const { projectWorkUnderWay, withFile, claimingFileWork } = fileWork;
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const [opening, setOpening] = useState(false);
  const blocked = newProjectBlockedBecause(opening, claudeBusy);

  const [savedAs, setSavedAs] = useState<string | null>(null);
  const savedAsNow = useRef(savedAs);
  savedAsNow.current = savedAs;

  const askFirst = useRef<(leavingFor: AlreadyChosen, about: ProjectView) => void>(() => {});

  const replaceWithNew = useCallback((open: () => Promise<OpenedProject | AskFirst>) => {
    if (projectWorkUnderWay.current) return;
    projectWorkUnderWay.current = true;
    setCreateError(null);
    setOpening(true);
    open()
      .then((opened) => {
        if (asksFirst(opened)) return askFirst.current("newChosen", opened.askFirst);
        startOn(opened.project);
        setSavedAs(opened.name);
        tell(openedNotice(opened.notice));
        setCreating(false);
      })
      .catch((error) => setCreateError(messageOf(error)))
      .finally(() => {
        projectWorkUnderWay.current = false;
        setOpening(false);
      });
  }, [startOn]);

  const sayClaudeIsAnswering = useCallback(() => tell(saidIfQuiet(CLAUDE_ANSWERING, CLAUDE_IS_ANSWERING)), []);

  const showSaved = useCallback(async (saved: NamedProject) => {
    setSavedAs(saved.name);
    setWhole(saved.project);
    tell(emptied);
    return (await chat.current?.save()) ?? "notNow";
  }, []);

  const save = useCallback(
    (saveAs: boolean) =>
      withFile(async () => {
        const saved = await bridge.saveProject(saveAs);
        if (saved === null) return;
        await showSaved(saved);
      }),
    [bridge, showSaved, withFile],
  );

  const { screen: openingScreen, began, ended } = useOpeningScreen(bridge);
  const projectName = savedAs ?? UNTITLED;
  const title = titleShown(openingScreen, projectName, unsaved);
  useEffect(() => {
    document.title = title;
    bridge.setWindowTitle(title).catch(() => {});
  }, [bridge, title]);
  const openedShown = useCallback(
    async (open: () => Promise<OpenedProject | AskFirst | null>) => {
      began();
      const opened = await open().finally(ended);
      if (opened === null) return;
      if (asksFirst(opened)) return askFirst.current("openChosen", opened.askFirst);
      startOn(opened.project);
      setSavedAs(opened.name);
      tell(openedNotice(opened.notice));
    },
    [startOn, began, ended],
  );
  const showOpened = useCallback((open: () => Promise<OpenedProject | AskFirst | null>) => withFile(() => openedShown(open)), [withFile, openedShown]);
  const openAnother = useCallback((unsavedLetGo: boolean) => showOpened(() => bridge.openProject(unsavedLetGo)), [bridge, showOpened]);
  const openChosen = useCallback((unsavedLetGo: boolean) => showOpened(() => bridge.openChosenProject(unsavedLetGo)), [bridge, showOpened]);
  const tellOfTheSettingsSetAside = useCallback(async () => {
    const told = await bridge.settingsSetAsideNotice().catch((error: unknown) => {
      console.error("could not ask whether the settings were set aside:", error);
      return null;
    });
    if (told !== null) tell(joined(SETTINGS_SET_ASIDE, told));
  }, [bridge]);
  const reopenLastThenTellOfTheSettings = useCallback(
    () =>
      withFile(async () => {
        const notReopened = await openedShown(() => bridge.reopenLastProject()).then(
          () => null,
          (error: unknown) => messageOf(error),
        );
        if (notReopened !== null) tell(said(NOT_REOPENED, notReopened));
        await tellOfTheSettingsSetAside();
      }),
    [withFile, openedShown, tellOfTheSettingsSetAside],
  );

  const { answer: saveFirstAnswer, ask: askToSaveFirst } = useQuestion();
  const [saveFirstWhy, setSaveFirstWhy] = useState<SaveFirstWhy>("audio");
  const savedFirst = useCallback(async (why: SaveFirstWhy = "audio"): Promise<boolean> => {
    if (savedAsNow.current !== null) return true;
    setSaveFirstWhy(why);
    if (!(await askToSaveFirst())) return false;
    const saved = await bridge.saveProject(false);
    if (saved === null) return false;
    await showSaved(saved);
    return true;
  }, [askToSaveFirst, bridge, showSaved]);
  const pickAudio = useCallback(async (): Promise<AudioPicked | null> => ((await savedFirst()) ? bridge.pickAudio() : null), [bridge, savedFirst]);
  const pickAudioForClaude = useCallback(() => claimingFileWork(async () => null, pickAudio), [claimingFileWork, pickAudio]);

  const showNewDialog = useCallback(
    (unsavedLetGo: boolean) => {
      bridge.leavingForNew(unsavedLetGo).catch(() => {});
      setCreateError(null);
      setCreating(true);
    },
    [bridge],
  );

  const chosenNew = useRef<(() => Promise<OpenedProject | AskFirst>) | null>(null);
  const makeNew = useCallback(
    (make: () => Promise<OpenedProject | AskFirst>) => {
      chosenNew.current = make;
      replaceWithNew(make);
    },
    [replaceWithNew],
  );
  const makeChosenNew = useCallback(
    (unsavedLetGo: boolean) => {
      const make = chosenNew.current;
      if (make !== null) replaceWithNew(() => bridge.leavingForNew(unsavedLetGo).then(make));
    },
    [bridge, replaceWithNew],
  );

  const chosenToBringBack = useRef<BroughtBack | null>(null);
  const revertToChosen = useCallback(() => {
    const chosen = chosenToBringBack.current;
    if (chosen === null) return;
    showOpened(() => ("backup" in chosen ? bridge.revertToBackup(chosen.backup) : bridge.openKeptVersion(chosen.version)));
  }, [bridge, showOpened]);

  const leaving = useLeaving({
    bridge,
    projectWorkUnderWay,
    showNewDialog,
    openAnother,
    makeChosenNew,
    openChosen,
    revertToChosen,
    setWhole,
    showSaved,
  });
  const { stepLeaving } = leaving;
  askFirst.current = (leavingFor, about) => {
    setWhole(about);
    stepLeaving({ kind: "asked", for: leavingFor, unsaved: true });
  };
  const leave = useCallback(
    (leavingFor: LeavingTheProjectFor) => {
      const ask = (unsaved: boolean) => stepLeaving({ kind: "asked", for: leavingFor, unsaved });
      if (!playsAPlugin(whole) && !takeUnderway && !takeAskedFor.current) return ask(unsaved);
      takeAskedFor.current = false;
      bridge
        .settleBeforeLeaving()
        .then((settled) => {
          setWhole(settled);
          ask(hasUnsavedWork(settled, conversationWaitingForFirstSave));
        })
        .catch(() => ask(unsaved));
    },
    [bridge, stepLeaving, whole, takeUnderway, unsaved, conversationWaitingForFirstSave, setWhole],
  );

  const open = useCallback(() => {
    if (projectWorkUnderWay.current) return;
    if (claudeBusy) return sayClaudeIsAnswering();
    leave("open");
  }, [claudeBusy, leave]);

  const bringBack = useCallback(
    (chosen: BroughtBack) => {
      if (projectWorkUnderWay.current) return;
      if (claudeBusy) return sayClaudeIsAnswering();
      chosenToBringBack.current = chosen;
      leave("revert");
    },
    [claudeBusy, leave],
  );
  const revertTo = useCallback((backup: string) => bringBack({ backup }), [bringBack]);
  const openVersion = useCallback((version: string) => bringBack({ version }), [bringBack]);

  const openNewDialog = useCallback(() => {
    if (projectWorkUnderWay.current) return;
    if (claudeBusy) return sayClaudeIsAnswering();
    leave("new");
  }, [claudeBusy, leave]);

  useEffect(() => {
    if (!claudeBusy) tell(cleared(CLAUDE_ANSWERING));
  }, [claudeBusy]);

  const reopenAtLaunch = useRef(reopenLastThenTellOfTheSettings);
  const tellAtLaunch = useRef(tellOfTheSettingsSetAside);
  useEffect(() => {
    let mounted = true;
    Promise.all([bridge.getProject(), bridge.projectName()])
      .then(([launched, name]) => {
        if (!mounted) return;
        setWhole(launched);
        setSavedAs(name);
        reopenAtLaunch.current();
      })
      .catch((error) => {
        console.error("could not show the project at launch:", error);
        ended();
        void tellAtLaunch.current();
      });
    return () => {
      mounted = false;
    };
  }, [bridge, ended]);

  return {
    openingScreen,
    creating,
    setCreating,
    createError,
    opening,
    blocked,
    projectName,
    makeNew,
    save,
    open,
    revertTo,
    openVersion,
    saved: savedAs !== null,
    openNewDialog,
    pickAudio,
    pickAudioForClaude,
    savedFirst,
    saveFirstAnswer,
    saveFirstWhy,
    leaving,
  };
}
