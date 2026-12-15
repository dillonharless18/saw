import { useCallback, useEffect, useId, useRef, useState } from "react";

import type { Bridge, TaughtView } from "../bridge";
import { messageOf } from "../errors";
import { examplesShown, NOTHING_TAUGHT, padShown, phraseEndedWords, soundName, teachingAnswerWords } from "./teaching";

export type BeatboxBridge = Pick<
  Bridge,
  "taughtSounds" | "startTeaching" | "stopTeaching" | "cancelTeaching" | "moveTaughtSound" | "deleteTaughtSound" | "playTaughtSound"
>;

type Listening = { for: number | null } | null;

function useTaughtSounds(bridge: BeatboxBridge) {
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

export function BeatboxPane({ bridge }: { bridge: BeatboxBridge }) {
  const hintId = useId();
  const { taught, told, listening, start, stop, move, remove, play } = useTaughtSounds(bridge);
  const busy = listening !== null;
  const listeningForNew = listening !== null && listening.for === null;
  const unreadable = Boolean(taught?.refused);

  return (
    <>
      <p id={hintId} className="settings-hint">
        Beatbox a short phrase, a few of each sound, and SAW finds the sounds in it. Put each on the pad it should play: two sounds may share a pad. R with Voice on a drum
        track uses these in every project; drums already recorded don't change.
      </p>
      <div className="teaching-record">
        <button type="button" aria-describedby={hintId} disabled={(busy && !listeningForNew) || (unreadable && !listeningForNew)} onClick={() => (listeningForNew ? stop() : start(null))}>
          {listeningForNew ? "Stop" : "Record a Phrase"}
        </button>
        {busy && <span role="status">Listening… beatbox, then Stop</span>}
      </div>
      {taught?.refused && <p role="alert">{taught.refused}</p>}
      {told !== null && <p role="alert">{told}</p>}
      {taught !== null && taught.sounds.length === 0 && taught.refused === null && <p className="settings-hint">{NOTHING_TAUGHT}</p>}
      {taught !== null && taught.sounds.length > 0 && (
        <ul aria-label="Taught sounds" className="taught-sounds">
          {taught.sounds.map((sound, place) => {
            const name = soundName(place);
            const listeningForThis = listening?.for === sound.id;
            return (
              <li key={sound.id} aria-label={name} className="taught-sound">
                <span className="taught-sound-name">
                  {name} <span className="settings-hint">{examplesShown(sound.examples)}</span>
                </span>
                <button type="button" aria-label={`Play ${name}`} disabled={busy} onClick={() => void play(sound.id)}>
                  Play
                </button>
                <label>
                  Pad{" "}
                  <select aria-label={`Pad for ${name}`} value={sound.pad} disabled={busy} onChange={(event) => move(sound.id, event.target.value)}>
                    {taught.pads.map((pad) => (
                      <option key={pad} value={pad}>
                        {padShown(pad)}
                      </option>
                    ))}
                  </select>
                </label>
                <button
                  type="button"
                  aria-label={listeningForThis ? `Stop recording more of ${name}` : `Record more of ${name}`}
                  disabled={(busy || unreadable) && !listeningForThis}
                  onClick={() => (listeningForThis ? stop() : start(sound.id))}
                >
                  {listeningForThis ? "Stop" : "Record More"}
                </button>
                <button type="button" aria-label={`Delete ${name}`} disabled={busy} onClick={() => remove(sound.id)}>
                  Delete
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}
