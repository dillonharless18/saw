import { useCallback, useEffect, useRef, useState } from "react";

import type { Bridge, TaughtView } from "../bridge";
import { messageOf } from "../errors";
import { recordingAdded } from "./recordings";
import { phraseEndedWords, teachingAnswerWords } from "./teaching";

export type TaughtSoundsBridge = Pick<
  Bridge,
  | "taughtSounds"
  | "startTeaching"
  | "stopTeaching"
  | "cancelTeaching"
  | "moveTaughtSound"
  | "renameTaughtSound"
  | "deleteTaughtSound"
  | "removeTaughtRecording"
  | "splitTaughtHit"
  | "playTaughtSound"
  | "playTaughtHit"
  | "playTaughtPad"
>;

export type Listening = { onPad: string | null } | null;

export function useTaughtSounds(bridge: TaughtSoundsBridge, onTaught: () => void) {
  const [taught, setTaught] = useState<TaughtView | null>(null);
  const [told, setTold] = useState<string | null>(null);
  const [listening, setListening] = useState<Listening>(null);
  const [added, setAdded] = useState<string | null>(null);
  const taughtNow = useRef<TaughtView | null>(null);
  taughtNow.current = taught;
  const listeningNow = useRef<Listening>(null);
  const shownNow = useRef(true);

  const heard = useCallback((now: Listening) => {
    listeningNow.current = now;
    setListening(now);
  }, []);

  useEffect(() => {
    shownNow.current = true;
    bridge.taughtSounds().then(setTaught, (why: unknown) => setTold(messageOf(why)));
    return () => {
      shownNow.current = false;
      if (listeningNow.current !== null) void bridge.cancelTeaching();
    };
  }, [bridge]);

  const shown = useCallback((change: Promise<TaughtView>) => {
    return change.then(
      (now) => {
        setTaught(now);
        setTold(null);
        setAdded(null);
        return true;
      },
      (why: unknown) => {
        setTold(messageOf(why));
        return false;
      },
    );
  }, []);

  const taughtAnew = useCallback(
    (change: Promise<TaughtView>) => {
      void shown(change).then((kept) => {
        if (kept) onTaught();
      });
    },
    [shown, onTaught],
  );

  const toldIfRefused = useCallback((played: Promise<void>) => {
    played.catch((why: unknown) => setTold(messageOf(why)));
  }, []);

  const start = useCallback(
    (onPad: string | null) => {
      setTold(null);
      setAdded(null);
      bridge.startTeaching(onPad).then(
        (answer) => {
          if (answer === "listening" && !shownNow.current) {
            void bridge.cancelTeaching();
            return;
          }
          if (answer === "listening") heard({ onPad });
          setTold(teachingAnswerWords(answer));
        },
        (why: unknown) => setTold(messageOf(why)),
      );
    },
    [bridge, heard],
  );

  const stop = useCallback(() => {
    heard(null);
    bridge.stopTeaching().then(
      ({ ended, taught: now }) => {
        setAdded(ended === "taught" ? recordingAdded(taughtNow.current, now) : null);
        setTaught(now);
        setTold(phraseEndedWords(ended));
        if (ended === "taught") onTaught();
      },
      (why: unknown) => setTold(messageOf(why)),
    );
  }, [bridge, heard, onTaught]);

  return {
    taught,
    told,
    added,
    showTaught: setTaught,
    tell: setTold,
    listening,
    start,
    stop,
    move: (id: number, pad: string) => taughtAnew(bridge.moveTaughtSound(id, pad)),
    rename: (id: number, name: string) => void shown(bridge.renameTaughtSound(id, name)),
    remove: (id: number) => taughtAnew(bridge.deleteTaughtSound(id)),
    removeRecording: (recording: number | null) =>
      void shown(bridge.removeTaughtRecording(recording)).then((kept) => {
        if (kept) onTaught();
        else bridge.taughtSounds().then(setTaught, () => {});
      }),
    split: (id: number, hit: number) => taughtAnew(bridge.splitTaughtHit(id, hit)),
    playSound: (id: number) => toldIfRefused(bridge.playTaughtSound(id)),
    playHit: (id: number, hit: number) => toldIfRefused(bridge.playTaughtHit(id, hit)),
    playPad: (pad: string) => toldIfRefused(bridge.playTaughtPad(pad)),
  };
}
