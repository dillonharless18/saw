import { useId, useLayoutEffect, useRef, useState } from "react";

import { useFocusOnOpening } from "../useFocusOnOpening";
import { isStarting, movedBy, STARTING_STRIP, withShown, type ArrangedEntry, type StripArranged } from "./stripChoice";
import { otherWayIn, type StripEntry, type StripEntryId } from "./stripEntries";

export const CUSTOMIZE_STRIP_TITLE = "Customize Strip";

const PLACE_NAMES: Record<StripEntry["at"], string> = { top: "Top", foot: "Foot" };

type Way = -1 | 1;

const WAY_WORDS: Record<Way, { glyph: string; word: string }> = { [-1]: { glyph: "↑", word: "up" }, [1]: { glyph: "↓", word: "down" } };

export interface CustomizeStripProps {
  arranged: StripArranged;
  onChange(arranged: StripArranged): void;
  onClose(): void;
}

interface Moved {
  id: StripEntryId;
  way: Way;
}

const canMove = (arranged: StripArranged, id: StripEntryId, way: Way) => movedBy(arranged, id, way) !== arranged;

function useFocusKeptOnTheMoved(sheet: React.RefObject<HTMLElement | null>, moved: Moved | null): void {
  useLayoutEffect(() => {
    if (moved === null) return;
    const button = (way: Way) => sheet.current?.querySelector<HTMLButtonElement>(`[data-move="${moved.id} ${way}"]`);
    const same = button(moved.way);
    const target = same && !same.disabled ? same : button(moved.way === 1 ? -1 : 1);
    target?.focus();
  }, [sheet, moved]);
}

function StripRow({ place, arranged, onChange, onMoved }: { place: ArrangedEntry; onMoved(moved: Moved): void } & Omit<CustomizeStripProps, "onClose">) {
  const { entry, shown } = place;
  const wayIn = otherWayIn(entry);
  const moveButton = (way: Way) => (
    <button
      type="button"
      className="customize-strip-move"
      data-move={`${entry.id} ${way}`}
      aria-label={`Move ${entry.name} ${WAY_WORDS[way].word}`}
      title={`Move ${entry.name} ${WAY_WORDS[way].word}`}
      disabled={!canMove(arranged, entry.id, way)}
      onClick={() => {
        onChange(movedBy(arranged, entry.id, way));
        onMoved({ id: entry.id, way });
      }}
    >
      {WAY_WORDS[way].glyph}
    </button>
  );
  return (
    <li className="customize-strip-row">
      <label>
        <input type="checkbox" checked={shown} onChange={() => onChange(withShown(arranged, entry.id, !shown))} /> {entry.name}
      </label>
      <span className="muted customize-strip-way">{shown ? wayIn : `Off the strip: ${wayIn}`}</span>
      {moveButton(-1)}
      {moveButton(1)}
    </li>
  );
}

export function CustomizeStrip({ arranged, onChange, onClose }: CustomizeStripProps) {
  const titleId = useId();
  const sheet = useRef<HTMLElement>(null);
  const [moved, setMoved] = useState<Moved | null>(null);
  useFocusOnOpening(sheet);
  useFocusKeptOnTheMoved(sheet, moved);
  const places = (Object.keys(PLACE_NAMES) as StripEntry["at"][]).map((at) => ({ at, rows: arranged.filter(({ entry }) => entry.at === at) }));

  return (
    <div className="dialog-backdrop">
      <section ref={sheet} role="dialog" aria-modal="true" aria-labelledby={titleId} className="dialog customize-toolbar customize-strip" tabIndex={-1}>
        <h2 id={titleId}>{CUSTOMIZE_STRIP_TITLE}</h2>
        <p className="muted">Choose the icons the strip on the right shows, and their order. An icon taken off still opens the way it says.</p>
        {places.map(({ at, rows }) => (
          <fieldset key={at} className="customize-toolbar-zone customize-strip-place">
            <legend>{PLACE_NAMES[at]}</legend>
            <ul>
              {rows.map((place) => (
                <StripRow key={place.entry.id} place={place} arranged={arranged} onChange={onChange} onMoved={setMoved} />
              ))}
            </ul>
          </fieldset>
        ))}
        <div className="dialog-actions">
          <button type="button" disabled={isStarting(arranged)} onClick={() => onChange(STARTING_STRIP)}>
            Restore Defaults
          </button>
          <button type="button" className="primary" onClick={onClose}>
            Done
          </button>
        </div>
      </section>
    </div>
  );
}
