import { useId } from "react";

import { examplesShown, NOTHING_TAUGHT, padShown, soundName } from "./teaching";
import { type BeatboxBridge, useTaughtSounds } from "./useTaughtSounds";

export type { BeatboxBridge };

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
