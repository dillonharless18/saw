import { useState, type CSSProperties, type KeyboardEvent } from "react";

import { AskingFirst } from "../AskingFirst";
import type { TaughtSoundView } from "../bridge";
import { useKeysBackToOpener } from "../givingKeysBack";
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

export const deleteSoundQuestion = (sound: TaughtSoundView) =>
  `Delete ${soundShownName(sound)}? SAW forgets its ${hitsShown(sound.hits.length)} in every recording.`;

interface ChipProps {
  sound: TaughtSoundView;
  busy: boolean;
  renaming: boolean;
  onStartRenaming(): void;
  onRenamed(name: string | null): void;
  onDelete(): void;
}

function TaughtSoundChip({ sound, busy, renaming, onStartRenaming, onRenamed, onDelete }: ChipProps) {
  const [asking, setAsking] = useState(false);
  const question = useKeysBackToOpener(() => setAsking(false));
  const name = soundShownName(sound);
  return (
    <li aria-label={name} className="taught-sound" style={{ "--sound": colourShown(sound.colour) } as CSSProperties}>
      <span className="taught-sound-swatch" aria-hidden="true" />
      {asking ? (
        <AskingFirst
          label={`Delete ${name}?`}
          question={deleteSoundQuestion(sound)}
          shape={{ above: false, className: "teach-hint" }}
          className="taught-sound-asking"
          act="Delete"
          onAct={() => {
            setAsking(false);
            onDelete();
          }}
          keep="Keep it"
          onKeep={question.dismiss}
        />
      ) : (
        <>
          {renaming ? (
            <NameBox sound={sound} onDone={onRenamed} />
          ) : (
            <button
              type="button"
              className="taught-sound-name"
              aria-label={`Rename ${name}`}
              title="Double-click to rename"
              disabled={busy}
              onDoubleClick={() => {
                if (!busy) onStartRenaming();
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter" && !busy) onStartRenaming();
              }}
            >
              {name}
            </button>
          )}
          <span className="taught-sound-hits">{hitsShown(sound.hits.length)}</span>
          <button ref={question.opener} type="button" className="taught-sound-delete" aria-label={`Delete ${name}…`} disabled={busy} onClick={() => setAsking(true)}>
            Delete…
          </button>
        </>
      )}
    </li>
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
      {sounds.map((sound) => (
        <TaughtSoundChip
          key={sound.id}
          sound={sound}
          busy={busy}
          renaming={renaming === sound.id}
          onStartRenaming={() => setRenaming(sound.id)}
          onRenamed={done(sound)}
          onDelete={() => onDelete(sound.id)}
        />
      ))}
    </ul>
  );
}
