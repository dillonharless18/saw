import { useId, useRef } from "react";

import { useFocusOnOpening } from "../useFocusOnOpening";
import { flipped, NONE_HIDDEN, shows, TOOLBAR_ZONES, type ToolbarHidden } from "./toolbarItems";

export const CUSTOMIZE_TOOLBAR_TITLE = "Customize Toolbar";

export interface CustomizeToolbarProps {
  hidden: ToolbarHidden;
  onChange(hidden: ToolbarHidden): void;
  onClose(): void;
}

export function CustomizeToolbar({ hidden, onChange, onClose }: CustomizeToolbarProps) {
  const titleId = useId();
  const dialog = useRef<HTMLElement>(null);
  useFocusOnOpening(dialog);

  return (
    <div className="dialog-backdrop">
      <section ref={dialog} role="dialog" aria-modal="true" aria-labelledby={titleId} className="dialog customize-toolbar" tabIndex={-1}>
        <h2 id={titleId}>{CUSTOMIZE_TOOLBAR_TITLE}</h2>
        <p className="muted">Choose the controls the toolbar shows. Play, Record and the status are always there, and a hidden control’s key still works.</p>
        {TOOLBAR_ZONES.map(({ zone, items }) => (
          <fieldset key={zone} className="customize-toolbar-zone">
            <legend>{zone}</legend>
            {items.map(({ item, label }) => (
              <label key={item}>
                <input type="checkbox" checked={shows(hidden, item)} onChange={() => onChange(flipped(hidden, item))} /> {label}
              </label>
            ))}
          </fieldset>
        ))}
        <div className="dialog-actions">
          <button type="button" disabled={hidden.length === 0} onClick={() => onChange(NONE_HIDDEN)}>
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
