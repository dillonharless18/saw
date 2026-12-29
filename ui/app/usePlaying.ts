import { useCallback, useEffect, useRef, type RefObject } from "react";

import { cleared, said, type Tell } from "../notice";
import type { Bridge } from "../bridge";
import type { ChatHandle } from "../chat/ChatPanel";
import { START_TICK } from "../pianoRoll/view";
import type { Shown } from "../pianoRoll/frameState";
import { recordingAsked, whyRecordingIsRefused } from "../recordRefusal";
import { countsIn, recordsVoice } from "../toolbar/recordInputs";
import { MIC_REFUSED, NO_MICROPHONE, USE_HEADPHONES, forgetHeadphonesTold, headphonesTold, rememberHeadphonesTold } from "../voiceNotices";
import type { LatestRef } from "./latest";

const RECORDING_REFUSED = "recording refused";
const VOICE_RECORDING = "voice recording";

export interface PlayingShell {
  readonly bridge: Bridge;
  readonly chat: RefObject<ChatHandle | null>;
  readonly latest: LatestRef;
  readonly takeUnderway: boolean;
  readonly setPlayheadTick: (tick: number) => void;
  readonly requestView: (show: Shown) => void;
  readonly tell: Tell;
}

export function usePlaying({ bridge, chat, latest, takeUnderway, setPlayheadTick, requestView, tell }: PlayingShell) {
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
    if (refusal) return tell(said(RECORDING_REFUSED, refusal));
    tell(cleared(RECORDING_REFUSED, VOICE_RECORDING));
    const hums = whole !== null && recordsVoice(whole, shownTrack);
    takeAskedFor.current = true;
    bridge
      .record(shownTrack, countsIn(whole))
      .then((answer) => {
        if (answer === "noMicrophone") {
          takeAskedFor.current = false;
          return tell(said(VOICE_RECORDING, NO_MICROPHONE));
        }
        if (!hums || headphonesTold()) return;
        rememberHeadphonesTold();
        tell(said(VOICE_RECORDING, USE_HEADPHONES));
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
        tell(said(VOICE_RECORDING, MIC_REFUSED));
      }),
    [bridge],
  );

  return { takeAskedFor, seek, goToStart, toggle, record };
}
