import { useCallback, useEffect, useRef, useState } from "react";

import type { Bridge, EditCommand, ProjectView, RecordInput, Tick } from "../bridge";
import { messageOf } from "../errors";
import { NONE_HIDDEN, type ToolbarHidden } from "../toolbar/toolbarItems";
import { cleared, refusal, said, type Tell } from "../notice";

const TRACK_NOT_CHANGED = "Could not change the track";
const GRID_NOT_CHANGED = "Could not change the Grid";
const TOOLBAR_NOT_CHANGED = "Could not change the toolbar";
const METRONOME_NOT_SWITCHED = "Could not switch the metronome";
const COUNT_IN_NOT_SWITCHED = "Could not switch the count-in";
const SNAP_NOT_SWITCHED = "Could not switch Snap";
const SNAP_STEP = "snap step";
const SNAP_STEP_NOT_SENT = "Could not tell Snap the new Grid step: a recording may snap to the step before it, or keep its timing if none was sent";

export type ShowSetting = (result: Promise<ProjectView>, refused?: string) => Promise<void>;

export interface SettingsShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly grid: Tick;
  readonly edit: (command: EditCommand) => void;
  readonly setWhole: (sent: ProjectView) => void;
  readonly tell: Tell;
}

export function useSettingActions({ bridge, whole, grid, edit, setWhole, tell }: SettingsShell) {
  const toggleCycle = useCallback(() => {
    if (whole) edit({ type: "setCycling", on: !whole.cycleOn });
  }, [whole, edit]);

  const showSetting: ShowSetting = useCallback((result: Promise<ProjectView>, refused: string = TRACK_NOT_CHANGED): Promise<void> => {
    return result
      .then((project) => {
        setWhole(project);
        tell(cleared(refusal(refused)));
      })
      .catch((error) => tell(said(refusal(refused), `${refused}: ${messageOf(error)}`)));
  }, []);

  const pickRecordInput = useCallback((input: RecordInput) => showSetting(bridge.setRecordInput(input)), [bridge, showSetting]);

  const setKeySnap = useCallback((on: boolean) => showSetting(bridge.setKeySnap(on)), [bridge, showSetting]);

  const toggleMetronome = useCallback(() => {
    if (whole) void showSetting(bridge.setMetronome(!whole.metronomeOn), METRONOME_NOT_SWITCHED);
  }, [whole, bridge, showSetting]);

  const toggleCountIn = useCallback(() => {
    if (whole) void showSetting(bridge.setCountIn(!whole.countInOn), COUNT_IN_NOT_SWITCHED);
  }, [whole, bridge, showSetting]);

  const toggleRecordSnap = useCallback(() => {
    if (whole) void showSetting(bridge.setRecordSnap(!whole.recordSnap), SNAP_NOT_SWITCHED);
  }, [whole, bridge, showSetting]);

  const recordSnapOn = whole?.recordSnap ?? false;
  useEffect(() => {
    if (recordSnapOn) bridge.setGridStep(grid).catch(() => tell(said(SNAP_STEP, SNAP_STEP_NOT_SENT)));
  }, [bridge, recordSnapOn, grid]);

  const setOthersShown = useCallback(
    (othersShown: boolean) => showSetting(bridge.setOthersShown(othersShown)),
    [bridge, showSetting],
  );

  const setClipsShown = useCallback(
    (clipsShown: boolean) => showSetting(bridge.setClipsShown(clipsShown)),
    [bridge, showSetting],
  );

  const setSoundMenus = useCallback(
    (soundMenus: boolean) => showSetting(bridge.setSoundMenus(soundMenus)),
    [bridge, showSetting],
  );

  const setGrid = useCallback((ticks: number) => showSetting(bridge.setGrid(ticks), GRID_NOT_CHANGED), [bridge, showSetting]);
  const [toolbarAsked, setToolbarAsked] = useState<{ hidden: ToolbarHidden; asking: number } | null>(null);
  const toolbarAsking = useRef(0);
  const toolbarHidden = toolbarAsked?.hidden ?? whole?.toolbarHidden ?? NONE_HIDDEN;
  const setToolbarHidden = useCallback(
    (hidden: ToolbarHidden) => {
      const asking = ++toolbarAsking.current;
      setToolbarAsked({ hidden, asking });
      return showSetting(bridge.setToolbarHidden(hidden), TOOLBAR_NOT_CHANGED).finally(() =>
        setToolbarAsked((asked) => (asked?.asking === asking ? null : asked)),
      );
    },
    [bridge, showSetting],
  );

  return {
    showSetting,
    toggleCycle,
    pickRecordInput,
    setKeySnap,
    toggleMetronome,
    toggleCountIn,
    toggleRecordSnap,
    setOthersShown,
    setClipsShown,
    setSoundMenus,
    setGrid,
    toolbarHidden,
    setToolbarHidden,
  };
}
