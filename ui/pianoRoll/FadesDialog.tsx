import { useState } from "react";

import type { FadeClip } from "../bridge";
import { fadeDrop, fadesTyped, secondsShown, type FadedClip } from "./clipFades";

export interface FadesDialogProps {
  clip: FadedClip;
  onFade(fade: FadeClip): void;
  onClose(): void;
}

function SecondsField({ label, value, autoFocus, onChange }: { label: string; value: string; autoFocus: boolean; onChange(value: string): void }) {
  return (
    <label>
      {label}{" "}
      <input aria-label={`${label} (seconds)`} autoFocus={autoFocus} inputMode="decimal" size={5} value={value} onFocus={(event) => event.currentTarget.select()} onChange={(event) => onChange(event.target.value)} />{" "}
      seconds
    </label>
  );
}

export function FadesDialog({ clip, onFade, onClose }: FadesDialogProps) {
  const shown = (frames: number) => secondsShown(frames, clip.fades.rate);
  const [fadeIn, setFadeIn] = useState(shown(clip.fades.inFrames));
  const [fadeOut, setFadeOut] = useState(shown(clip.fades.outFrames));
  const [why, setWhy] = useState<string | null>(null);
  const set = () => {
    const typed = fadesTyped(fadeIn, fadeOut, clip);
    if (typed.type === "refused") return setWhy(typed.why);
    const fade = fadeDrop(clip, typed);
    if (fade) onFade(fade);
    onClose();
  };
  return (
    <div className="dialog-backdrop">
      <form
        role="dialog"
        aria-modal="true"
        aria-label={`Fades of \u201c${clip.name}\u201d`}
        className="dialog"
        onKeyDown={(event) => {
          if (event.key === "Escape") onClose();
        }}
        onSubmit={(event) => {
          event.preventDefault();
          set();
        }}
      >
        <strong>{`Fades of \u201c${clip.name}\u201d`}</strong>
        <SecondsField label="Fade in" value={fadeIn} autoFocus={true} onChange={setFadeIn} />
        <SecondsField label="Fade out" value={fadeOut} autoFocus={false} onChange={setFadeOut} />
        <p className="muted small">0 takes a fade off. Together they last no longer than the clip sounds, {shown(clip.fades.roomFrames)} seconds.</p>
        {why && (
          <p role="alert" className="small">
            {why}
          </p>
        )}
        <div className="dialog-actions">
          <button type="submit" className="primary">
            Set
          </button>
          <button type="button" className="quiet" onClick={onClose}>
            Cancel
          </button>
        </div>
      </form>
    </div>
  );
}
