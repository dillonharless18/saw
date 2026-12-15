import { useId, type ReactNode } from "react";

import { useKeptSwitch, type KeptSwitch } from "./useKeptSwitch";

export function SwitchRow({ kept, label, children }: { kept: KeptSwitch; label: string; children: ReactNode }) {
  const hintId = useId();
  const { on, failed, set } = useKeptSwitch(kept);
  return (
    <>
      {on !== null && (
        <label className="dialog-check">
          <input type="checkbox" checked={on} aria-describedby={hintId} onChange={(event) => set(event.target.checked)} />
          {label}
        </label>
      )}
      <p id={hintId} className="settings-hint">
        {children}
      </p>
      {failed !== null && <p role="alert">{failed}</p>}
    </>
  );
}
