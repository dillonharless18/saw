import { useMemo } from "react";

import type { Bridge } from "../bridge";
import { ChatOnReopenChoice, type ChatOnReopenBridge } from "./ChatOnReopenChoice";
import { PreferencesList, type PreferencesBridge } from "./PreferencesList";
import { SwitchRowView } from "./SwitchRow";
import { useKeptSwitch, type KeptSwitch } from "./useKeptSwitch";

export type ClaudesMemoryBridge = PreferencesBridge & ChatOnReopenBridge & Pick<Bridge, "rememberingPreferences" | "setRememberingPreferences">;

export function ClaudesMemoryPane({ bridge }: { bridge: ClaudesMemoryBridge }) {
  const remembering = useKeptSwitch(
    useMemo<KeptSwitch>(() => ({ read: () => bridge.rememberingPreferences(), write: (on) => bridge.setRememberingPreferences(on) }), [bridge]),
  );
  return (
    <>
      <ChatOnReopenChoice bridge={bridge} />
      <div className="settings-group">
        <SwitchRowView shown={remembering} label="Remember My Preferences">
          Claude is sent the preferences below with each message, and may offer to remember more: nothing is kept without your yes. Off,
          Claude is sent none and leans on its own knowledge of music.
        </SwitchRowView>
        {remembering.on !== null && <PreferencesList bridge={bridge} remembering={remembering.on} />}
      </div>
    </>
  );
}
