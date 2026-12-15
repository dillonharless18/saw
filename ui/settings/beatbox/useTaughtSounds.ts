import { useCallback, useEffect, useRef, useState } from "react";

import type { Bridge, TaughtView } from "../../bridge";
import { messageOf } from "../../errors";
import { phraseEndedWords, teachingAnswerWords } from "./teaching";

export type BeatboxBridge = Pick<
  Bridge,
  | "taughtSounds"
  | "startTeaching"
  | "stopTeaching"
  | "cancelTeaching"
  | "moveTaughtSound"
  | "renameTaughtSound"
  | "deleteTaughtSound"
  | "splitTaughtHit"
  | "playTaughtSound"
  | "playTaughtHit"
  | "playTaughtPad"
  | "takeToFix"
  | "teachTakeHit"
  | "playTakeHit"
>;

export type Listening = { onPad: string | null } | null;

export function useTaughtSounds(bridge: BeatboxBridge) {
  const [taught, setTaught] = useState<TaughtView | null>(null);
  const [told, setTold] = useState<string | null>(null);
  const [listening, setListening] = useState<Listening>(null);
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
    change.then(
      (now) => {
        setTaught(now);
        setTold(null);
      },
      (why: unknown) => setTold(messageOf(why)),
    );
  }, []);

  const toldIfRefused = useCallback((played: Promise<void>) => {
    played.catch((why: unknown) => setTold(messageOf(why)));
  }, []);

  const start = useCallback(
    (onPad: string | null) => {
      setTold(null);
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
        setTaught(now);
        setTold(phraseEndedWords(ended));
      },
      (why: unknown) => setTold(messageOf(why)),
    );
  }, [bridge, heard]);

  return {
    taught,
    told,
    showTaught: setTaught,
    tell: setTold,
    listening,
    start,
    stop,
    move: (id: number, pad: string) => shown(bridge.moveTaughtSound(id, pad)),
    rename: (id: number, name: string) => shown(bridge.renameTaughtSound(id, name)),
    remove: (id: number) => shown(bridge.deleteTaughtSound(id)),
    split: (id: number, hit: number) => shown(bridge.splitTaughtHit(id, hit)),
    playSound: (id: number) => toldIfRefused(bridge.playTaughtSound(id)),
    playHit: (id: number, hit: number) => toldIfRefused(bridge.playTaughtHit(id, hit)),
    playPad: (pad: string) => toldIfRefused(bridge.playTaughtPad(pad)),
  };
}
