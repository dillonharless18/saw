import { useState, type CSSProperties, type KeyboardEvent } from "react";

import type { TaughtSoundView } from "../../bridge";
import { colourShown, hitsShown, soundShownName } from "./teachingViews";

interface SoundStripProps {
  sounds: readonly TaughtSoundView[];
  busy: boolean;
  onRename(id: number, name: string): void;
  onDelete(id: number): void;
}

function NameBox({ sound, onDone }: { sound: TaughtSoundView; onDone(name: string | null): void }) {
  const [name, setName] = useState(soundShownName(sound));
  const onKey = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") onDone(name);
    if (event.key === "Escape") {
      event.stopPropagation();
      onDone(null);
    }
  };
  return (
    <input
      className="taught-sound-rename"
      aria-label={`Name for ${soundShownName(sound)}`}
      value={name}
      autoFocus
      onFocus={(event) => event.target.select()}
      onChange={(event) => setName(event.target.value)}
      onKeyDown={onKey}
      onBlur={() => onDone(name)}
    />
  );
}

export function SoundStrip({ sounds, busy, onRename, onDelete }: SoundStripProps) {
  const [renaming, setRenaming] = useState<number | null>(null);
  const done = (sound: TaughtSoundView) => (name: string | null) => {
    setRenaming(null);
    if (name !== null && name !== soundShownName(sound)) onRename(sound.id, name);
  };
  return (
    <ul aria-label="Taught sounds" className="taught-sounds">
      {sounds.map((sound) => {
        const name = soundShownName(sound);
        return (
          <li key={sound.id} aria-label={name} className="taught-sound" style={{ "--sound": colourShown(sound.colour) } as CSSProperties}>
            <span className="taught-sound-swatch" aria-hidden="true" />
            {renaming === sound.id ? (
              <NameBox sound={sound} onDone={done(sound)} />
            ) : (
              <button
                type="button"
                className="taught-sound-name"
                aria-label={`Rename ${name}`}
                title="Double-click to rename"
                disabled={busy}
                onDoubleClick={() => {
                  if (!busy) setRenaming(sound.id);
                }}
                onKeyDown={(event) => {
                  if (event.key === "Enter" && !busy) setRenaming(sound.id);
                }}
              >
                {name}
              </button>
            )}
            <span className="taught-sound-hits">{hitsShown(sound.hits.length)}</span>
            <button type="button" className="taught-sound-delete" aria-label={`Delete ${name}`} disabled={busy} onClick={() => onDelete(sound.id)}>
              Delete
            </button>
          </li>
        );
      })}
    </ul>
  );
}
