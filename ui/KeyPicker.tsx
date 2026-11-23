// The project's key and scale, chosen in the header. The scales offered
// come from the core; this only shows them.

import type { KeyView, ScaleInfo } from "./bridge";
import { NOTE_NAMES } from "./pianoRoll/noteText";

/** The Key menu's value for no key. */
const NONE = "none";
export interface KeyPickerProps {
  /** The project's key, or null for none. */
  projectKey: KeyView | null;
  /** Every scale there is, in the order to offer them. A project first given a key goes into the first. Empty until they are known. */
  scales: readonly ScaleInfo[];
  /** Put the project in this key, or with null in none. */
  onChange(key: { root: number; scale: string } | null): void;
}

export function KeyPicker({ projectKey, scales, onChange }: KeyPickerProps) {
  /** Ask for the key, and give the keyboard back: left on a menu, the app's letter keys (F, A, Q) would be typed into it. */
  function choose(menu: HTMLSelectElement, key: { root: number; scale: string } | null) {
    menu.blur();
    onChange(key);
  }

  return (
    <>
      <label className="muted" title="The key the piece is in. Its notes are marked on the piano roll.">
        Key{" "}
        <select
          aria-label="Key"
          value={projectKey ? projectKey.root : NONE}
          // Without the scales there is nothing to put a first key in.
          disabled={scales.length === 0}
          onChange={(event) => {
            const { value } = event.target;
            const scale = projectKey?.scale ?? scales[0].id;
            choose(event.target, value === NONE ? null : { root: Number(value), scale });
          }}
        >
          <option value={NONE}>None</option>
          {NOTE_NAMES.map((name, root) => (
            <option key={name} value={root}>
              {name}
            </option>
          ))}
        </select>
      </label>
      {projectKey && (
        <select
          aria-label="Scale"
          value={projectKey.scale}
          onChange={(event) => choose(event.target, { root: projectKey.root, scale: event.target.value })}
        >
          {scales.map((scale) => (
            <option key={scale.id} value={scale.id}>
              {scale.name}
            </option>
          ))}
        </select>
      )}
    </>
  );
}
