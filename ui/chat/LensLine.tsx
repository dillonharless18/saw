import type { ReactNode } from "react";

import { kindName, type Lens } from "../model/lenses";
import type { LensFound } from "../model/lensSearch";
import { LensCost } from "./LensWillChange";

export interface LensLineProps {
  name: string;
  checked: boolean;
  disabled?: boolean;
  opened: boolean;
  found: LensFound;
  note?: ReactNode;
  onPick(): void;
  onOpen(): void;
  children: ReactNode;
}

function FoundBy({ found }: { found: LensFound }) {
  if (found.by === "name") return null;
  const { before, word, after } = found.shows;
  return (
    <p className="lens-found">
      <strong>{kindName(found.kind)}:</strong> {before}
      <mark>{word}</mark>
      {after}
    </p>
  );
}

export function LensLine({ name, checked, disabled = false, opened, found, note, onPick, onOpen, children }: LensLineProps) {
  return (
    <li className="lens-line">
      <div className="lens-line-head">
        <label>
          <input type="radio" name="lens" checked={checked} disabled={disabled} onChange={onPick} /> {name}
        </label>
        <button type="button" className="lens-chevron" aria-label={`More about ${name}`} aria-expanded={opened} onClick={onOpen} />
      </div>
      <FoundBy found={found} />
      {note}
      {opened && <div className="lens-opened">{children}</div>}
    </li>
  );
}

export function ClaudeReads({ lens, label }: { lens: Lens; label: string }) {
  return (
    <details className="lens-parts">
      <summary>What Claude reads</summary>
      <LensCost lens={lens} />
      <p className="lens-card" aria-label={label}>
        {lens.card}
      </p>
    </details>
  );
}

export function StartBlend({ name, onStart }: { name: string; onStart(): void }) {
  return (
    <button type="button" className="quiet" aria-label={`Start a blend from ${name}`} onClick={onStart}>
      Start a blend from this
    </button>
  );
}
