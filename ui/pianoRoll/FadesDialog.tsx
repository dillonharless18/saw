import { useState } from "react";

import type { ClipCrossfade, FadesEdit } from "../bridge";
import { DrawnOverTheWindow, useReportedUp, type ReportUp } from "../drawnOverTheWindow";
import { closingOnEscape } from "../keyPress";
import { secondsShown } from "./clipFades";
import { FADE_IN_WHERE_IT_CROSSFADES, fadesDialogEdits, type FadesDialogClip } from "./clipCrossfades";

export interface FadesDialogProps {
  clip: FadesDialogClip;
  onSetFades(edits: FadesEdit[]): void;
  onFadesUp: ReportUp;
  onClose(): void;
}

function SecondsField({ label, value, autoFocus, disabledBecause = null, onChange }: { label: string; value: string; autoFocus: boolean; disabledBecause?: string | null; onChange(value: string): void }) {
  return (
    <label title={disabledBecause ?? undefined}>
      {label}{" "}
      <input
        aria-label={`${label} (seconds)`}
        autoFocus={autoFocus}
        disabled={disabledBecause !== null}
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

function CrossfadeRow({ join, value, onChange }: { join: ClipCrossfade; value: string; onChange(value: string): void }) {
  return (
    <>
      <SecondsField label="Crossfade with next clip" value={value} autoFocus={false} disabledBecause={join.refused} onChange={onChange} />
      <p className="muted small">{join.refused ? `No crossfade here: ${join.refused}.` : `It replaces the fade out, and lasts at most ${secondsShown(join.longestFrames, join.rate)} seconds.`}</p>
    </>
  );
}

export function FadesDialog({ clip, onSetFades, onFadesUp, onClose }: FadesDialogProps) {
  const closeAndSaySo = useReportedUp(onFadesUp, onClose);
  const shown = (frames: number) => secondsShown(frames, clip.fades.rate);
  const join = clip.crossfade;
  const [fadeIn, setFadeIn] = useState(shown(clip.fades.inFrames));
  const [fadeOut, setFadeOut] = useState(shown(clip.fades.outFrames));
  const [crossfade, setCrossfade] = useState(join ? secondsShown(join.heardFrames, join.rate) : "0");
  const [why, setWhy] = useState<string | null>(null);
  const set = () => {
    const edits = fadesDialogEdits(clip, fadeIn, fadeOut, crossfade);
    if (edits.type === "refused") return setWhy(edits.why);
    if (edits.edits.length > 0) onSetFades(edits.edits);
    closeAndSaySo();
  };
  return (
    <DrawnOverTheWindow>
      <div className="dialog-backdrop">
        <form
          role="dialog"
          aria-modal="true"
          aria-label={`Fades of \u201c${clip.name}\u201d`}
          className="dialog"
          onKeyDown={closingOnEscape(closeAndSaySo)}
          onSubmit={(event) => {
            event.preventDefault();
            set();
          }}
        >
          <strong>{`Fades of \u201c${clip.name}\u201d`}</strong>
          <SecondsField label="Fade in" value={fadeIn} autoFocus={true} disabledBecause={clip.fades.crossfadeInFrames > 0 ? FADE_IN_WHERE_IT_CROSSFADES : null} onChange={setFadeIn} />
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
            <button type="button" className="quiet" onClick={() => closeAndSaySo()}>
              Cancel
            </button>
          </div>
        </form>
      </div>
    </DrawnOverTheWindow>
  );
}
