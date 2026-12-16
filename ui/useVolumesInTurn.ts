import { useCallback, useRef } from "react";
import type { Bridge, BusId, ProjectView, TrackId } from "./bridge";

interface OnItsWay {
  latest: number;
  caughtUp: Promise<void>;
}

type SendVolume = (id: number, volume: number) => Promise<void>;
type ShowSetting = (result: Promise<ProjectView>) => Promise<void>;

function useVolumesInTurn(send: SendVolume): SendVolume {
  const volumesOnTheirWay = useRef(new Map<number, OnItsWay>());

  return useCallback(
    (id: number, volume: number): Promise<void> => {
      const onItsWay = volumesOnTheirWay.current.get(id);
      if (onItsWay) {
        onItsWay.latest = volume;
        return onItsWay.caughtUp;
      }
      const sending: OnItsWay = { latest: volume, caughtUp: Promise.resolve() };
      volumesOnTheirWay.current.set(id, sending);
      sending.caughtUp = (async () => {
        let sent: number;
        do {
          sent = sending.latest;
          await send(id, sent);
        } while (sending.latest !== sent);
        volumesOnTheirWay.current.delete(id);
      })();
      return sending.caughtUp;
    },
    [send],
  );
}

export function useTrackVolumes(bridge: Bridge, showSetting: ShowSetting) {
  const send = useCallback((trackId: TrackId, volume: number) => showSetting(bridge.setTrackSetting(trackId, { type: "volume", volume })), [bridge, showSetting]);
  return useVolumesInTurn(send);
}

export function useBusVolumes(bridge: Bridge, showSetting: ShowSetting) {
  const send = useCallback((busId: BusId, volume: number) => showSetting(bridge.setBusSetting(busId, { type: "volume", volume })), [bridge, showSetting]);
  return useVolumesInTurn(send);
}
