import { useEffect, useRef, useState } from "react";

import type { Bridge, ProjectView } from "../bridge";
import { messageOf } from "../errors";
import { FIRST_PANE, TEACHING_PANE, type SettingsPane } from "../settings/settingsPanes";
import type { MenuAt } from "../useKeptOnScreen";
import type { SetNotice } from "./setNotice";
import { aDialogIsUp, fileMenuAnswers, sheetOpensFromTheMenu, type WindowsUp } from "./appWindows";

type OthersUp = Omit<WindowsUp, "inSettings" | "customizing" | "savingLayout" | "inAbout">;

export interface WindowsShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly othersUp: OthersUp;
  readonly covered: boolean;
  readonly teachingNudge: string | null;
  readonly setTeachingNudge: (nudge: string | null) => void;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly setNotice: SetNotice;
}

export function useAppWindows({ bridge, whole, othersUp, covered, teachingNudge, setTeachingNudge, showChangeMadeElsewhere, setNotice }: WindowsShell) {
  const [settingsRaised, setSettingsRaised] = useState<number | null>(null);
  const [settingsStartOn, setSettingsStartOn] = useState<SettingsPane>(FIRST_PANE);
  const [settingsOnTake, setSettingsOnTake] = useState(false);
  const inSettings = settingsRaised !== null;
  const [customizing, setCustomizing] = useState(false);
  const [savingLayout, setSavingLayout] = useState(false);
  const [inAbout, setInAbout] = useState(false);
  const [toolbarMenuAt, setToolbarMenuAt] = useState<MenuAt | null>(null);
  const up: WindowsUp = { ...othersUp, inSettings, customizing, savingLayout, inAbout };

  const openSettings = useRef(() => {});
  useEffect(() => bridge.onOpenSettings(() => openSettings.current()), [bridge]);
  const openCustomizeToolbar = useRef(() => {});
  useEffect(() => bridge.onOpenCustomizeToolbar(() => openCustomizeToolbar.current()), [bridge]);
  const openAbout = useRef(() => {});
  useEffect(() => bridge.onOpenAbout(() => openAbout.current()), [bridge]);

  const settingsClosed = () => {
    setSettingsRaised(null);
    if (!settingsOnTake) return;
    setSettingsOnTake(false);
    setTeachingNudge(null);
    setNotice((now) => (now === teachingNudge ? null : now));
    bridge.takeFixed().then(
      (project) => {
        if (project !== null) showChangeMadeElsewhere(project);
      },
      (why: unknown) => setNotice(messageOf(why)),
    );
  };

  const closeSheets = () => {
    if (inSettings) settingsClosed();
    setCustomizing(false);
    setSavingLayout(false);
    setInAbout(false);
  };

  const dialogIsUp = aDialogIsUp(up);
  const raiseSettings = (startOn: SettingsPane) => {
    if (inSettings || !dialogIsUp) {
      if (!inSettings) setSettingsStartOn(startOn);
      setSettingsRaised((raised) => (raised ?? 0) + 1);
    }
  };
  openSettings.current = () => {
    if (!covered) raiseSettings(FIRST_PANE);
  };
  const teachOnTheTake = () => {
    if (dialogIsUp) return;
    setSettingsOnTake(true);
    raiseSettings(TEACHING_PANE);
  };
  useEffect(() => {
    if (dialogIsUp) setToolbarMenuAt(null);
  }, [dialogIsUp]);
  const menuOpensASheet = sheetOpensFromTheMenu(up, covered);
  openCustomizeToolbar.current = () => {
    if (menuOpensASheet && whole) setCustomizing(true);
  };
  openAbout.current = () => {
    if (menuOpensASheet) setInAbout(true);
  };

  return {
    up,
    dialogIsUp,
    menusAnswer: !(dialogIsUp || covered),
    fileMenuAnswers: !covered && fileMenuAnswers(up),
    settingsRaised,
    settingsStartOn,
    settingsOnTake,
    settingsClosed,
    closeSheets,
    customizing,
    setCustomizing,
    savingLayout,
    setSavingLayout,
    inAbout,
    setInAbout,
    toolbarMenuAt,
    setToolbarMenuAt,
    openCustomizeToolbar: () => openCustomizeToolbar.current(),
    teachOnTheTake,
  };
}
