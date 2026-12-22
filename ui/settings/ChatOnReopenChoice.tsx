import { useId, useMemo } from "react";

import type { Bridge } from "../bridge";
import { CHATS_ON_REOPEN, type ChatOnReopen } from "../model/chatOnReopen";
import { CHAT_ON_REOPEN_HINT, CHAT_ON_REOPEN_LEGEND, CHAT_ON_REOPEN_WORDS } from "./chatOnReopenWords";
import { ChoiceGroup } from "./ChoiceGroup";
import { useKeptChoice, type KeptChoice } from "./useKeptChoice";

export type ChatOnReopenBridge = Pick<Bridge, "chatOnReopen" | "setChatOnReopen">;

export function ChatOnReopenChoice({ bridge }: { bridge: ChatOnReopenBridge }) {
  const hintId = useId();
  const kept = useMemo<KeptChoice<ChatOnReopen>>(() => ({ read: () => bridge.chatOnReopen(), write: (choice) => bridge.setChatOnReopen(choice) }), [bridge]);
  const { choice, failed, pick } = useKeptChoice(kept);

  return (
    <div className="settings-group">
      {choice !== null && (
        <ChoiceGroup legend={CHAT_ON_REOPEN_LEGEND} choices={CHATS_ON_REOPEN} words={CHAT_ON_REOPEN_WORDS} picked={choice} hintId={hintId} onPick={(picked) => pick(choice, picked)} />
      )}
      <p id={hintId} className="settings-hint">
        {CHAT_ON_REOPEN_HINT}
      </p>
      {failed !== null && <p role="alert">{failed}</p>}
    </div>
  );
}
