import { useEffect, useState } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";

export type ApiKey = { status: "loading" } | { status: "entering"; current: string | null } | { status: "ready"; value: string };

type KeyBridge = Pick<Bridge, "getApiKey" | "setApiKey">;

export function useApiKey(bridge: KeyBridge) {
  const [key, setKey] = useState<ApiKey>({ status: "loading" });
  const [keyDraft, setKeyDraft] = useState("");
  const [keyError, setKeyError] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    bridge
      .getApiKey()
      .then((value) => current && setKey(value ? { status: "ready", value } : { status: "entering", current: null }))
      .catch((error) => {
        if (!current) return;
        setKey({ status: "entering", current: null });
        setKeyError(messageOf(error));
      });
    return () => {
      current = false;
    };
  }, [bridge]);

  async function saveKey() {
    const value = keyDraft.trim();
    if (!value) return;
    try {
      await bridge.setApiKey(value);
      setKeyDraft("");
      setKeyError(null);
      setKey({ status: "ready", value });
    } catch (error) {
      setKeyError(messageOf(error));
    }
  }

  function keepKey(current: string) {
    setKeyDraft("");
    setKeyError(null);
    setKey({ status: "ready", value: current });
  }

  function changeKey() {
    if (key.status === "ready") setKey({ status: "entering", current: key.value });
  }

  function askForAnotherKey() {
    setKey({ status: "entering", current: null });
  }

  const apiKey = key.status === "ready" ? key.value : null;
  return { key, apiKey, keyDraft, keyError, setKeyDraft, saveKey, keepKey, changeKey, askForAnotherKey };
}
