import type { KeyView, ScaleInfo } from "./bridge";
import { NOTE_NAMES } from "./pianoRoll/noteText";

const NONE = "none";
export interface KeyPickerProps {
  projectKey: KeyView | null;
  scales: readonly ScaleInfo[];
  onChange(key: { root: number; scale: string } | null): void;
}

export function KeyPicker({ projectKey, scales, onChange }: KeyPickerProps) {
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
