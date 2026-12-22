import { useId, type ReactNode } from "react";

import { useKeptSwitch, type KeptSwitch } from "./useKeptSwitch";

export type SwitchShown = ReturnType<typeof useKeptSwitch>;

interface SwitchRowProps {
  label: string;
  children: ReactNode;
}

export function SwitchRow({ kept, ...row }: SwitchRowProps & { kept: KeptSwitch }) {
  return <SwitchRowView shown={useKeptSwitch(kept)} {...row} />;
}

export function SwitchRowView({ shown: { on, failed, set }, label, children }: SwitchRowProps & { shown: SwitchShown }) {
  const hintId = useId();
  return (
    <div className="settings-group">
      <div className="settings-option">
        {on !== null && (
          <label className="dialog-check">
            <input type="checkbox" checked={on} aria-describedby={hintId} onChange={(event) => set(event.target.checked)} />
            {label}
          </label>
        )}
        <p id={hintId} className="settings-hint">
          {children}
        </p>
      </div>
      {failed !== null && <p role="alert">{failed}</p>}
    </div>
  );
}
