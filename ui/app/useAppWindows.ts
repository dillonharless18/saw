import { useEffect, useRef, useState } from "react";

import type { Bridge, ProjectView } from "../bridge";
import type { TeachSounds } from "../teachSounds/useTeachSoundsWindow";
import type { MenuAt } from "../useKeptOnScreen";
import { aDialogIsUp, fileMenuAnswers, sheetOpensFromTheMenu, theTakeQuestionWaits, type WindowsUp } from "./appWindows";

type OthersUp = Omit<WindowsUp, "inSettings" | "customizing" | "customizingStrip" | "savingLayout" | "inAbout" | "askingToApplyToTheTake">;

export interface WindowsShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly othersUp: OthersUp;
  readonly covered: boolean;
  readonly teachSounds: Pick<TeachSounds, "asking" | "open" | "openOnTheTake" | "backToTheWindow">;
}

export function useAppWindows({ bridge, whole, othersUp, covered, teachSounds }: WindowsShell) {
  const [settingsRaised, setSettingsRaised] = useState<number | null>(null);
  const inSettings = settingsRaised !== null;
  const [customizing, setCustomizing] = useState(false);
  const [customizingStrip, setCustomizingStrip] = useState(false);
  const [savingLayout, setSavingLayout] = useState(false);
  const [inAbout, setInAbout] = useState(false);
  const [toolbarMenuAt, setToolbarMenuAt] = useState<MenuAt | null>(null);
  const [stripMenuAt, setStripMenuAt] = useState<MenuAt | null>(null);
  const up: WindowsUp = { ...othersUp, inSettings, customizing, customizingStrip, savingLayout, inAbout, askingToApplyToTheTake: teachSounds.asking && !theTakeQuestionWaits(othersUp) };

  const openSettings = useRef(() => {});
  useEffect(() => bridge.onOpenSettings(() => openSettings.current()), [bridge]);
  const openCustomizeToolbar = useRef(() => {});
  useEffect(() => bridge.onOpenCustomizeToolbar(() => openCustomizeToolbar.current()), [bridge]);
  const openCustomizeStrip = useRef(() => {});
  useEffect(() => bridge.onOpenCustomizeStrip(() => openCustomizeStrip.current()), [bridge]);
  const openAbout = useRef(() => {});
  useEffect(() => bridge.onOpenAbout(() => openAbout.current()), [bridge]);
  const openTeachSounds = useRef(() => {});
  useEffect(() => bridge.onOpenTeachSounds(() => openTeachSounds.current()), [bridge]);

  const settingsClosed = () => setSettingsRaised(null);

  const closeSheets = () => {
    settingsClosed();
    teachSounds.backToTheWindow();
    setCustomizing(false);
    setCustomizingStrip(false);
    setSavingLayout(false);
    setInAbout(false);
  };

  const dialogIsUp = aDialogIsUp(up);
  openSettings.current = () => {
    if (!covered && (inSettings || !dialogIsUp)) setSettingsRaised((raised) => (raised ?? 0) + 1);
  };
  const teachOnTheTake = () => {
    if (!dialogIsUp) teachSounds.openOnTheTake();
  };
  const teachFromSettings = () => {
    settingsClosed();
    teachSounds.open();
  };
  useEffect(() => {
    if (dialogIsUp) {
      setToolbarMenuAt(null);
      setStripMenuAt(null);
    }
  }, [dialogIsUp]);
  const menuOpensASheet = sheetOpensFromTheMenu(up, covered);
  openCustomizeToolbar.current = () => {
    if (menuOpensASheet && whole) setCustomizing(true);
  };
  openCustomizeStrip.current = () => {
    if (menuOpensASheet) setCustomizingStrip(true);
  };
  openAbout.current = () => {
    if (menuOpensASheet) setInAbout(true);
  };
  openTeachSounds.current = () => {
    if (menuOpensASheet) teachSounds.open();
  };

  return {
    up,
    dialogIsUp,
    menusAnswer: !(dialogIsUp || covered),
    fileMenuAnswers: !covered && fileMenuAnswers(up),
    settingsRaised,
    settingsClosed,
    closeSheets,
    customizing,
    setCustomizing,
    customizingStrip,
    setCustomizingStrip,
    savingLayout,
    setSavingLayout,
    inAbout,
    setInAbout,
    toolbarMenuAt,
    setToolbarMenuAt,
    stripMenuAt,
    setStripMenuAt,
    openCustomizeToolbar: () => openCustomizeToolbar.current(),
    openCustomizeStrip: () => openCustomizeStrip.current(),
    openSettings: () => openSettings.current(),
    openTeachSounds: () => openTeachSounds.current(),
    teachOnTheTake,
    teachFromSettings,
  };
}
