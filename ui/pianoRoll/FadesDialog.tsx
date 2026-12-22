import { useState } from "react";

import type { ClipCrossfade, CrossfadeClips, FadeClip } from "../bridge";
import { fadeDrop, fadesTyped, secondsShown, type FadedClip, type FadeFrames } from "./clipFades";
import { crossfadeDrop, crossfadeTyped } from "./clipCrossfades";

export interface FadesDialogProps {
  clip: FadedClip & { crossfade: ClipCrossfade | null };
  onFade(fade: FadeClip): void;
  onCrossfade(crossfade: CrossfadeClips): void;
  onClose(): void;
}

function SecondsField({ label, value, autoFocus, disabled = false, onChange }: { label: string; value: string; autoFocus: boolean; disabled?: boolean; onChange(value: string): void }) {
  return (
    <label>
      {label}{" "}
      <input
        aria-label={`${label} (seconds)`}
        autoFocus={autoFocus}
        disabled={disabled}
        inputMode="decimal"
        size={5}
        value={value}
        onFocus={(event) => event.currentTarget.select()}
        onChange={(event) => onChange(event.target.value)}
      />{" "}
      seconds
    </label>
  );
}

type Typed = { type: "set"; fades: FadeFrames; crossfadeFrames: number | null } | { type: "refused"; why: string };

function typedIn(fadeIn: string, fadeOut: string, crossfade: string, clip: FadesDialogProps["clip"]): Typed {
  const fades = fadesTyped(fadeIn, fadeOut, clip);
  if (fades.type === "refused") return fades;
  const join = clip.crossfade;
  if (!join || join.refused) return { type: "set", fades: fades.fades, crossfadeFrames: null };
  const crossfaded = crossfadeTyped(crossfade, { crossfade: join }, fades.fades.outFrames);
  if (crossfaded.type === "refused") return crossfaded;
  return { type: "set", fades: fades.fades, crossfadeFrames: crossfaded.frames };
}

function CrossfadeRow({ join, value, onChange }: { join: ClipCrossfade; value: string; onChange(value: string): void }) {
  return (
    <>
      <SecondsField label="Crossfade with next clip" value={value} autoFocus={false} disabled={join.refused !== null} onChange={onChange} />
      <p className="muted small">{join.refused ? `No crossfade here: ${join.refused}.` : `It replaces the fade out, and lasts at most ${secondsShown(join.longestFrames, join.rate)} seconds.`}</p>
    </>
  );
}

export function FadesDialog({ clip, onFade, onCrossfade, onClose }: FadesDialogProps) {
  const shown = (frames: number) => secondsShown(frames, clip.fades.rate);
  const join = clip.crossfade;
  const [fadeIn, setFadeIn] = useState(shown(clip.fades.inFrames));
  const [fadeOut, setFadeOut] = useState(shown(clip.fades.outFrames));
  const [crossfade, setCrossfade] = useState(join ? secondsShown(join.frames, join.rate) : "0");
  const [why, setWhy] = useState<string | null>(null);
  const set = () => {
    const typed = typedIn(fadeIn, fadeOut, crossfade, clip);
    if (typed.type === "refused") return setWhy(typed.why);
    const crossfaded = join && typed.crossfadeFrames !== null ? crossfadeDrop({ ...clip, crossfade: join }, { frames: typed.crossfadeFrames }) : null;
    if (crossfaded) onCrossfade(crossfaded);
    const fadesLeft = crossfaded && crossfaded.frames > 0 ? { ...clip.fades, outFrames: 0 } : clip.fades;
    const fade = fadeDrop({ ...clip, fades: fadesLeft }, typed);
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
        {join && <CrossfadeRow join={join} value={crossfade} onChange={setCrossfade} />}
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
