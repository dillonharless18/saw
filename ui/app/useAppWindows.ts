import { useEffect, useRef, useState } from "react";

import type { Arrangement, Bridge, LayoutChosen, ProjectView, TrackId } from "../bridge";
import { messageOf } from "../errors";
import { FIRST_PANE, TEACHING_PANE, type SettingsPane } from "../settings/settingsPanes";
import type { MenuAt } from "../useKeptOnScreen";
import type { SetNotice } from "./appShell";
import { aDialogIsUp, type WindowsUp } from "./appWindows";
import type { ShowSetting } from "./useSettingActions";

const LAYOUT_NOT_APPLIED = "Could not apply the layout";
const ARRANGEMENT_NOT_SHOWN = "Could not switch between Write and Mix";

type OthersUp = Omit<WindowsUp, "inSettings" | "customizing" | "savingLayout">;

export interface WindowsShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly othersUp: OthersUp;
  readonly teachingNudge: string | null;
  readonly setTeachingNudge: (nudge: string | null) => void;
  readonly chooseTrack: (trackId: TrackId) => void;
  readonly showSetting: ShowSetting;
  readonly showChangeMadeElsewhere: (project: ProjectView) => void;
  readonly setNotice: SetNotice;
}

export function useAppWindows({ bridge, whole, othersUp, teachingNudge, setTeachingNudge, chooseTrack, showSetting, showChangeMadeElsewhere, setNotice }: WindowsShell) {
  const [settingsRaised, setSettingsRaised] = useState<number | null>(null);
  const [settingsStartOn, setSettingsStartOn] = useState<SettingsPane>(FIRST_PANE);
  const [settingsOnTake, setSettingsOnTake] = useState(false);
  const inSettings = settingsRaised !== null;
  const [customizing, setCustomizing] = useState(false);
  const [savingLayout, setSavingLayout] = useState(false);
  const [toolbarMenuAt, setToolbarMenuAt] = useState<MenuAt | null>(null);
  const up: WindowsUp = { ...othersUp, inSettings, customizing, savingLayout };

  const openSettings = useRef(() => {});
  useEffect(() => bridge.onOpenSettings(() => openSettings.current()), [bridge]);
  const openCustomizeToolbar = useRef(() => {});
  useEffect(() => bridge.onOpenCustomizeToolbar(() => openCustomizeToolbar.current()), [bridge]);
  const chooseLayout = useRef((_chosen: LayoutChosen) => {});
  useEffect(() => bridge.onLayoutChosen((chosen) => chooseLayout.current(chosen)), [bridge]);
  const chooseArrangement = useRef((_arrangement: Arrangement) => {});
  useEffect(() => bridge.onArrangementChosen((arrangement) => chooseArrangement.current(arrangement)), [bridge]);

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
  };

  const dialogIsUp = aDialogIsUp(up);
  const raiseSettings = (startOn: SettingsPane) => {
    if (inSettings || !dialogIsUp) {
      if (!inSettings) setSettingsStartOn(startOn);
      setSettingsRaised((raised) => (raised ?? 0) + 1);
    }
  };
  openSettings.current = () => raiseSettings(FIRST_PANE);
  const teachOnTheTake = () => {
    if (dialogIsUp) return;
    setSettingsOnTake(true);
    raiseSettings(TEACHING_PANE);
  };
  useEffect(() => {
    if (dialogIsUp) setToolbarMenuAt(null);
  }, [dialogIsUp]);
  openCustomizeToolbar.current = () => {
    if (!dialogIsUp && whole) setCustomizing(true);
  };
  chooseArrangement.current = (arrangement) => {
    if (dialogIsUp || !whole) return;
    void showSetting(bridge.setArrangement(arrangement), ARRANGEMENT_NOT_SHOWN);
  };
  const writeWith = (trackId: number) => {
    chooseTrack(trackId);
    void showSetting(bridge.setArrangement("write"), ARRANGEMENT_NOT_SHOWN);
  };
  chooseLayout.current = (chosen) => {
    if (dialogIsUp || !whole) return;
    if (chosen.type === "saveAs") setSavingLayout(true);
    else void showSetting(bridge.applyLayout(chosen.name), LAYOUT_NOT_APPLIED);
  };

  return {
    up,
    dialogIsUp,
    settingsRaised,
    settingsStartOn,
    settingsOnTake,
    settingsClosed,
    closeSheets,
    customizing,
    setCustomizing,
    savingLayout,
    setSavingLayout,
    toolbarMenuAt,
    setToolbarMenuAt,
    openCustomizeToolbar: () => openCustomizeToolbar.current(),
    teachOnTheTake,
    writeWith,
  };
}
