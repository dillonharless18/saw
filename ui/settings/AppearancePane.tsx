import { useId, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { useKeptTheme } from "../useTheme";
import { THEME_LABELS, THEMES, type Theme } from "./theme";

export type AppearanceBridge = Pick<Bridge, "theme" | "setTheme" | "onTheme">;

export function AppearancePane({ bridge }: { bridge: AppearanceBridge }) {
  const ids = useId();
  const hintId = `${ids}-hint`;
  const { theme, failed: readFailed } = useKeptTheme(bridge);
  const [failed, setFailed] = useState<string | null>(null);

  const pick = (picked: Theme) =>
    bridge.setTheme(picked).then(
      () => setFailed(null),
      (why: unknown) => setFailed(messageOf(why)),
    );

  return (
    <div className="settings-group">
      {theme !== null && (
        <fieldset className="settings-choice" aria-describedby={hintId}>
          <legend>Theme</legend>
          {THEMES.map((each) => (
            <label key={each} className="dialog-check">
              <input type="radio" name={`${ids}-theme`} value={each} checked={each === theme} onChange={() => void pick(each)} />
              {THEME_LABELS[each]}
            </label>
          ))}
        </fieldset>
      )}
      <p id={hintId} className="settings-hint">
        System follows your Mac's light or dark appearance as it changes; Light and Dark keep SAW that way whatever your Mac does. It is kept for SAW as a whole.
      </p>
      {readFailed !== null && <p role="alert">{readFailed}</p>}
      {failed !== null && <p role="alert">{failed}</p>}
    </div>
  );
}
