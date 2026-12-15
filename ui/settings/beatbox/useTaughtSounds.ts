import { useCallback, useEffect, useRef, useState } from "react";

import type { Bridge, TaughtView } from "../../bridge";
import { messageOf } from "../../errors";
import { phraseEndedWords, teachingAnswerWords } from "./teaching";

export type BeatboxBridge = Pick<
  Bridge,
  "taughtSounds" | "startTeaching" | "stopTeaching" | "cancelTeaching" | "moveTaughtSound" | "deleteTaughtSound" | "playTaughtSound"
>;

type Listening = { for: number | null } | null;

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

  const start = useCallback(
    (moreOf: number | null) => {
      setTold(null);
      bridge.startTeaching(moreOf).then(
        (answer) => {
          if (answer === "listening" && !shownNow.current) {
            void bridge.cancelTeaching();
            return;
          }
          if (answer === "listening") heard({ for: moreOf });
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
    listening,
    start,
    stop,
    move: (id: number, pad: string) => shown(bridge.moveTaughtSound(id, pad)),
    remove: (id: number) => shown(bridge.deleteTaughtSound(id)),
    play: (id: number) => bridge.playTaughtSound(id).catch((why: unknown) => setTold(messageOf(why))),
  };
}
