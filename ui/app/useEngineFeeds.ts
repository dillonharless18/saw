import { useEffect, useState } from "react";

import { NO_BUS_LEVELS, NO_LEVELS, NO_MASTER_SIDES, type Bridge, type BusLevelView, type LevelView, type MasterSideView, type ScaleInfo, type TransportView } from "../bridge";
import { messageOf } from "../errors";
import type { SetNotice } from "./appShell";

export const STOPPED: TransportView = { playing: false, recording: false, countInBeat: null };

export function useEngineFeeds(bridge: Bridge, setNotice: SetNotice) {
  const [transport, setTransport] = useState<TransportView>(STOPPED);
  const [levels, setLevels] = useState<readonly LevelView[]>(NO_LEVELS);
  const [busLevels, setBusLevels] = useState<readonly BusLevelView[]>(NO_BUS_LEVELS);
  const [masterLevel, setMasterLevel] = useState<readonly MasterSideView[]>(NO_MASTER_SIDES);
  const [playheadTick, setPlayheadTick] = useState(0);
  const [scales, setScales] = useState<ScaleInfo[]>([]);
  const [soundStopped, setSoundStopped] = useState(false);

  useEffect(() => {
    bridge
      .scales()
      .then(setScales)
      .catch((error) => setNotice(`Could not list the scales, so the key cannot be changed: ${messageOf(error)}`));
    return bridge.onPlayhead(setPlayheadTick);
  }, [bridge]);

  useEffect(() => bridge.onTransport(setTransport), [bridge]);

  useEffect(() => bridge.onLevels(setLevels), [bridge]);
  useEffect(() => bridge.onBusLevels(setBusLevels), [bridge]);
  useEffect(() => bridge.onMasterLevel(setMasterLevel), [bridge]);

  useEffect(() => bridge.onSoundStopped(setSoundStopped), [bridge]);

  return { transport, setTransport, levels, busLevels, masterLevel, playheadTick, setPlayheadTick, scales, soundStopped };
}
