import { useCallback, useRef } from "react";
import type { Bridge, ProjectView } from "./bridge";

interface OnItsWay {
  latest: number;
  caughtUp: Promise<void>;
}

export function useTrackVolumes(bridge: Bridge, showSetting: (result: Promise<ProjectView>) => Promise<void>) {
  const volumesOnTheirWay = useRef(new Map<number, OnItsWay>());

  return useCallback(
    (trackId: number, volume: number): Promise<void> => {
      const onItsWay = volumesOnTheirWay.current.get(trackId);
      if (onItsWay) {
        onItsWay.latest = volume;
        return onItsWay.caughtUp;
      }
      const sending: OnItsWay = { latest: volume, caughtUp: Promise.resolve() };
      volumesOnTheirWay.current.set(trackId, sending);
      sending.caughtUp = (async () => {
        let sent: number;
        do {
          sent = sending.latest;
          await showSetting(bridge.setTrackSetting(trackId, { type: "volume", volume: sent }));
        } while (sending.latest !== sent);
        volumesOnTheirWay.current.delete(trackId);
      })();
      return sending.caughtUp;
    },
    [bridge, showSetting],
  );
}
