import { useCallback, useEffect, useId, useRef, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { CLICK_RANGES, semitonesInWords, type ClickSound } from "./click";

export type SoundBridge = Pick<Bridge, "clickSound" | "setClickSound" | "tryTheClick" | "onClickSound">;

interface ClickSlider {
  part: keyof ClickSound;
  label: string;
  shown: (value: number) => string;
}

const CLICK_SLIDERS: readonly ClickSlider[] = [
  { part: "volume", label: "Volume", shown: (volume) => `${volume}%` },
  { part: "semitones", label: "Pitch", shown: (semitones) => `${semitonesInWords(semitones)} semitones` },
  { part: "lengthMs", label: "Length", shown: (ms) => `${ms} ms` },
];

function useKeptClick(bridge: SoundBridge) {
  const [click, setClick] = useState<ClickSound | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const kept = useRef<ClickSound | null>(null);

  useEffect(() => {
    let heard = false;
    const keep = (sound: ClickSound) => {
      kept.current = sound;
      setClick(sound);
    };
    const stop = bridge.onClickSound((sound) => {
      heard = true;
      keep(sound);
    });
    bridge.clickSound().then(
      (read) => {
        if (!heard) keep(read);
      },
      (why: unknown) => setFailed(messageOf(why)),
    );
    return stop;
  }, [bridge]);

  const set = useCallback(
    (now: ClickSound) => {
      setClick(now);
      bridge.setClickSound(now).then(
        () => {
          kept.current = now;
          setFailed(null);
        },
        (why: unknown) => {
          setClick(kept.current);
          setFailed(messageOf(why));
        },
      );
    },
    [bridge],
  );

  return { click, failed, set };
}

export function SoundPane({ bridge }: { bridge: SoundBridge }) {
  const ids = useId();
  const hintId = `${ids}-hint`;
  const { click, failed, set } = useKeptClick(bridge);
  const [tryFailed, setTryFailed] = useState<string | null>(null);

  const tryIt = () =>
    bridge.tryTheClick().then(
      () => setTryFailed(null),
      (why: unknown) => setTryFailed(messageOf(why)),
    );

  return (
    <div className="settings-group">
      <h3>Metronome click</h3>
      {click !== null && (
        <div className="click-sliders">
          {CLICK_SLIDERS.map(({ part, label, shown }) => (
            <div key={part} className="click-slider">
              <label htmlFor={`${ids}-${part}`}>{label}</label>
              <input
                id={`${ids}-${part}`}
                type="range"
                min={CLICK_RANGES[part].min}
                max={CLICK_RANGES[part].max}
                step={1}
                value={click[part]}
                aria-valuetext={shown(click[part])}
                aria-describedby={hintId}
                onChange={(event) => set({ ...click, [part]: Number(event.target.value) })}
              />
              <output htmlFor={`${ids}-${part}`}>{shown(click[part])}</output>
            </div>
          ))}
        </div>
      )}
      <p id={hintId} className="settings-hint">
        As built, the click is at 100%, 0 semitones and 30 ms; the first of each bar sounds a fourth above the rest. It is kept for SAW as a whole, and the count-in uses it too.
      </p>
      <button type="button" className="click-try" onClick={() => void tryIt()}>
        Try
      </button>
      {failed !== null && <p role="alert">{failed}</p>}
      {tryFailed !== null && <p role="alert">{tryFailed}</p>}
    </div>
  );
}
