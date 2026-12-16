import { useCallback, useEffect, useRef, type RefObject } from "react";

import { clearedIfStartsWith } from "../appView";
import type { Bridge } from "../bridge";
import type { ChatHandle } from "../chat/ChatPanel";
import { START_TICK } from "../pianoRoll/view";
import type { Shown } from "../pianoRoll/frameState";
import { RECORDING_REFUSALS, recordingAsked, whyRecordingIsRefused } from "../recordRefusal";
import { countsIn, recordsVoice } from "../toolbar/recordInputs";
import { MIC_REFUSED, NO_MICROPHONE, USE_HEADPHONES, VOICE_NOTICES, forgetHeadphonesTold, headphonesTold, rememberHeadphonesTold } from "../voiceNotices";
import type { LatestRef } from "./latest";
import type { SetNotice } from "./setNotice";

export interface PlayingShell {
  readonly bridge: Bridge;
  readonly chat: RefObject<ChatHandle | null>;
  readonly latest: LatestRef;
  readonly takeUnderway: boolean;
  readonly setPlayheadTick: (tick: number) => void;
  readonly requestView: (show: Shown) => void;
  readonly setNotice: SetNotice;
}

export function usePlaying({ bridge, chat, latest, takeUnderway, setPlayheadTick, requestView, setNotice }: PlayingShell) {
  const takeAskedFor = useRef(false);
  useEffect(() => {
    if (takeUnderway) takeAskedFor.current = false;
  }, [takeUnderway]);

  const seek = useCallback(
    (tick: number) => {
      setPlayheadTick(tick);
      bridge.seek(tick).catch((error) => console.error("could not move the playhead:", error));
    },
    [bridge],
  );

  const goToStart = useCallback(() => {
    seek(START_TICK);
    requestView("start");
  }, [seek, requestView]);

  const toggle = useCallback(() => {
    chat.current?.stopDictation();
    bridge.toggle().catch((error) => console.error("could not start or stop playback:", error));
  }, [bridge]);

  const record = useCallback(() => {
    chat.current?.stopDictation();
    const { whole, shownTrack, onDrumTrack, keyboards } = latest.current;
    if (shownTrack === null) return;
    const refusal = whyRecordingIsRefused(recordingAsked(whole, shownTrack, onDrumTrack, keyboards));
    if (refusal) return setNotice(refusal);
    setNotice(clearedIfStartsWith(...RECORDING_REFUSALS, ...VOICE_NOTICES));
    const hums = whole !== null && recordsVoice(whole, shownTrack);
    takeAskedFor.current = true;
    bridge
      .record(shownTrack, countsIn(whole))
      .then((answer) => {
        if (answer === "noMicrophone") {
          takeAskedFor.current = false;
          return setNotice(NO_MICROPHONE);
        }
        if (!hums || headphonesTold()) return;
        rememberHeadphonesTold();
        setNotice(USE_HEADPHONES);
      })
      .catch((error) => {
        takeAskedFor.current = false;
        console.error("could not start recording:", error);
      });
  }, [bridge]);

  useEffect(
    () =>
      bridge.onMicRefused(() => {
        forgetHeadphonesTold();
        setNotice(MIC_REFUSED);
      }),
    [bridge],
  );

  return { takeAskedFor, seek, goToStart, toggle, record };
}
