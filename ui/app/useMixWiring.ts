import { useCallback, useMemo } from "react";

import { mixOf } from "../appView";
import { followed } from "../automation";
import type { Bridge, BusId, BusSetting, ProjectView, TrackSetting } from "../bridge";
import { BUS_NOT_CHANGED, busActions as busActionsOf } from "../busActions";
import { masterSlider } from "../masterSlider";
import { reverbSliders } from "../reverbSliders";
import { sendActions } from "../sendActions";
import { trackSliders } from "../trackSliders";
import { useLiveSlider } from "../useLiveSlider";
import { useSoundWindow } from "../useSoundWindow";
import { useBusVolumes, useTrackVolumes } from "../useVolumesInTurn";
import type { EditResults } from "./useEditResults";
import type { ShowSetting } from "./useSettingActions";

export interface MixShell {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly playheadTick: number;
  readonly showSetting: ShowSetting;
  readonly stepOrSay: EditResults["stepOrSay"];
  readonly editOrSay: EditResults["editOrSay"];
}

export function useMixWiring({ bridge, whole, playheadTick, showSetting, stepOrSay, editOrSay }: MixShell) {
  const slider = useLiveSlider({ bridge, showSetting, editOrSay });
  const soundWindow = useSoundWindow(whole, slider, editOrSay);
  const { masterVolume, reverbSize, reverbMix } = mixOf(whole);
  const masterNow = followed(masterVolume, whole?.masterVolumeCurve ?? [], playheadTick);
  const master = useMemo(() => masterSlider(masterNow.value, masterNow.byCurve, slider), [masterNow.value, masterNow.byCurve, slider]);
  const reverb = useMemo(() => reverbSliders(reverbSize, reverbMix, slider), [reverbSize, reverbMix, slider]);
  const sliders = useMemo(() => trackSliders(slider), [slider]);
  const sends = useMemo(() => sendActions(slider, editOrSay), [slider, editOrSay]);

  const setTrackVolume = useTrackVolumes(bridge, showSetting);

  const setTrackSetting = useCallback(
    (trackId: number, setting: TrackSetting): Promise<void> =>
      setting.type === "volume"
        ? setTrackVolume(trackId, setting.volume)
        : showSetting(bridge.setTrackSetting(trackId, setting)),
    [bridge, showSetting, setTrackVolume],
  );

  const showBusSetting = useCallback((result: Promise<ProjectView>) => showSetting(result, BUS_NOT_CHANGED), [showSetting]);
  const setBusVolume = useBusVolumes(bridge, showBusSetting);
  const setBusSetting = useCallback(
    (busId: BusId, setting: BusSetting): Promise<void> =>
      setting.type === "volume" ? setBusVolume(busId, setting.volume) : showBusSetting(bridge.setBusSetting(busId, setting)),
    [bridge, showBusSetting, setBusVolume],
  );
  const buses = useMemo(() => busActionsOf(slider, stepOrSay, setBusSetting), [slider, stepOrSay, setBusSetting]);

  return { soundWindow, master, reverb, sliders, sends, buses, setTrackSetting };
}
