import { useEffect, useRef } from "react";

import type { LensBlend } from "../bridge";
import { gridSaid, lensesHaving, withPick, type BlendPicks, type GridSaid } from "../model/blendGrid";
import { BLEND_LIMIT, partIdOf, PART_KINDS, type PartKind } from "../model/lenses";

export interface BlendGridProps {
  picks: BlendPicks;
  onPicks(picks: BlendPicks): void;
  onUse(blend: LensBlend): void;
}

const NONE = "";

function KindRow({ kind, name, picks, onPicks }: { kind: PartKind; name: string; picks: BlendPicks; onPicks(picks: BlendPicks): void }) {
  const lensId = picks[kind] ?? NONE;
  const lens = lensesHaving(kind).find((each) => each.id === lensId);
  const part = lens?.parts.find((each) => each.kind === kind);
  return (
    <li className="blend-row">
      <label>
        <span className="blend-kind">{name}</span>
        <select value={lensId} onChange={(event) => onPicks(withPick(picks, kind, event.target.value === NONE ? null : event.target.value))}>
          <option value={NONE}>—</option>
          {lensesHaving(kind).map((each) => (
            <option key={each.id} value={each.id}>
              {each.name}
            </option>
          ))}
        </select>
      </label>
      {lens && part && (
        <p className="lens-card" aria-label={`${name}, from ${lens.name}`}>
          {part.text}
        </p>
      )}
    </li>
  );
}

function costWorded({ tokens, drop }: GridSaid): string {
  const cost = `About ${tokens.toLocaleString("en-US")} tokens of ${BLEND_LIMIT}.`;
  return drop === null ? cost : `${cost} Too many: drop ${partIdOf(drop)} to fit.`;
}

function ClashNotes({ said }: { said: GridSaid }) {
  if (said.parts.length < 2) return null;
  if (said.clashes.length === 0) return <p className="lens-cost">These parts don't disagree on feel or tempo.</p>;
  return (
    <ul aria-label="Where the parts disagree" className="blend-clashes">
      {said.clashes.map((clash) => (
        <li key={clash}>⚠ {clash}</li>
      ))}
    </ul>
  );
}

export function BlendGrid({ picks, onPicks, onUse }: BlendGridProps) {
  const said = gridSaid(picks);
  const shown = useRef<HTMLElement>(null);
  useEffect(() => shown.current?.scrollIntoView?.({ block: "nearest" }), []);
  return (
    <section aria-label="Blend" className="blend-grid" ref={shown}>
      <p className="lens-note">One part of each kind, from any lens. Claude reads the parts below, each under its kind.</p>
      <ul className="lens-list">
        {PART_KINDS.map(({ id, name }) => (
          <KindRow key={id} kind={id} name={name} picks={picks} onPicks={onPicks} />
        ))}
      </ul>
      <ClashNotes said={said} />
      <p className="lens-cost" aria-label="What the blend costs">
        {costWorded(said)}
      </p>
      <button type="button" disabled={said.blend === null} onClick={() => said.blend && onUse(said.blend)}>
        Use in this project
      </button>
    </section>
  );
}
