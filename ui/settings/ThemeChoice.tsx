import { useId, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { useKeptTheme } from "../useTheme";
import { THEME_LABELS, THEMES, type Theme } from "./theme";

export type ThemeChoiceBridge = Pick<Bridge, "theme" | "setTheme" | "onTheme">;

export function ThemeChoice({ bridge }: { bridge: ThemeChoiceBridge }) {
  const hintId = useId();
  const { theme, failed: readFailed } = useKeptTheme(bridge);
  const [failed, setFailed] = useState<string | null>(null);

  const pick = (picked: Theme) =>
    bridge.setTheme(picked).then(
      () => setFailed(null),
      (why: unknown) => setFailed(messageOf(why)),
    );

  return (
    <>
      {theme !== null && (
        <fieldset className="settings-choice" aria-describedby={hintId}>
          <legend>Brightness</legend>
          <div className="segmented">
            {THEMES.map((each) => (
              <button key={each} type="button" aria-pressed={each === theme} onClick={() => void pick(each)}>
                {THEME_LABELS[each]}
              </button>
            ))}
          </div>
        </fieldset>
      )}
      <p id={hintId} className="settings-hint">
        Follow My Mac goes light or dark when your Mac does. It is kept for SAW as a whole.
      </p>
      {readFailed !== null && <p role="alert">{readFailed}</p>}
      {failed !== null && <p role="alert">{failed}</p>}
    </>
  );
}
