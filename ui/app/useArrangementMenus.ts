import { useEffect, useRef } from "react";

import type { Arrangement, Bridge, LayoutChosen, ProjectView, TrackId } from "../bridge";
import type { ShowSetting } from "./useSettingActions";

const LAYOUT_NOT_APPLIED = "Could not apply the layout";
const ARRANGEMENT_NOT_SHOWN = "Could not switch between Write and Mix";

export interface ArrangementMenusShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly dialogIsUp: boolean;
  readonly chooseTrack: (trackId: TrackId) => void;
  readonly showSetting: ShowSetting;
  readonly saveLayoutAs: () => void;
}

export function useArrangementMenus({ bridge, whole, dialogIsUp, chooseTrack, showSetting, saveLayoutAs }: ArrangementMenusShell) {
  const chooseLayout = useRef((_chosen: LayoutChosen) => {});
  useEffect(() => bridge.onLayoutChosen((chosen) => chooseLayout.current(chosen)), [bridge]);
  const chooseArrangement = useRef((_arrangement: Arrangement) => {});
  useEffect(() => bridge.onArrangementChosen((arrangement) => chooseArrangement.current(arrangement)), [bridge]);

  chooseArrangement.current = (arrangement) => {
    if (dialogIsUp || !whole) return;
    void showSetting(bridge.setArrangement(arrangement), ARRANGEMENT_NOT_SHOWN);
  };
  chooseLayout.current = (chosen) => {
    if (dialogIsUp || !whole) return;
    if (chosen.type === "saveAs") saveLayoutAs();
    else void showSetting(bridge.applyLayout(chosen.name), LAYOUT_NOT_APPLIED);
  };
  return (trackId: number) => {
    chooseTrack(trackId);
    void showSetting(bridge.setArrangement("write"), ARRANGEMENT_NOT_SHOWN);
  };
}
