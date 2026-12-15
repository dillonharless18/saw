import { useEffect, useState } from "react";

import { TOOLBAR_KEYS } from "./appKeys";
import type { Bridge, RecordInput } from "./bridge";

const NO_MIC = "No microphone";

const choices = (onDrumTrack: boolean): { input: RecordInput; label: string; title: string }[] => [
  { input: "keys", label: "Keyboard", title: `${TOOLBAR_KEYS.record} records the MIDI keyboard onto the track showing` },
  {
    input: "voice",
    label: "Voice",
    title: onDrumTrack
      ? `${TOOLBAR_KEYS.record} records a beatbox from the microphone onto the drum track showing, as drum notes`
      : `${TOOLBAR_KEYS.record} records a hum from the microphone onto the track showing, as notes`,
  },
];

function MicName({ bridge }: { bridge: Pick<Bridge, "micName"> }) {
  const [name, setName] = useState<string | null | undefined>(undefined);

  useEffect(() => {
    let current = true;
    bridge
      .micName()
      .then((named) => current && setName(named))
      .catch((error) => console.error("could not name the microphone:", error));
    return () => {
      current = false;
    };
  }, [bridge]);

  if (name === undefined) return null;
  return (
    <p role="status" aria-label="Microphone" className="muted" style={{ margin: 0 }}>
      {name ?? NO_MIC}
    </p>
  );
}

export function RecordInputSwitch({
  bridge,
  input,
  onDrumTrack,
  onPick,
}: {
  bridge: Pick<Bridge, "micName">;
  input: RecordInput;
  onDrumTrack: boolean;
  onPick: (input: RecordInput) => void;
}) {
  return (
    <>
      <div role="group" aria-label="Record from" className="segmented">
        {choices(onDrumTrack).map((choice) => (
          <button
            key={choice.input}
            type="button"
            className="quiet toolbar-switch"
            aria-pressed={input === choice.input}
            title={choice.title}
            onClick={() => input !== choice.input && onPick(choice.input)}
          >
            {choice.label}
          </button>
        ))}
      </div>
      {input === "voice" && <MicName bridge={bridge} />}
    </>
  );
}
