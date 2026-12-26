import type { Bridge, ProjectView } from "../bridge";
import type { CreateProvider } from "../model/askingAsKept";
import type { ModelEvent, ModelProvider } from "../model/provider";
import { NO_CALLS } from "../model/usage";

export const CHECK_KEY = "saw-check-has-no-key";
export const NO_KEYCHAIN = "SAW Check keeps no API key: it never reads or writes the keychain.";
export const CHECK_REPLY = "This is SAW Check: Claude's replies here are scripted, and no request leaves this Mac.";
export const CHECK_TABLE = "| Scripted | Sent |\n| --- | --- |\n| yes | no |";

type Shown = (project: ProjectView) => void;

export interface CheckBridge {
  bridge: Bridge;
  show: Shown;
}

export function checkBridge(bridge: Bridge): CheckBridge {
  const showing = new Set<Shown>();
  return {
    bridge: {
      ...bridge,
      getApiKey: async () => CHECK_KEY,
      setApiKey: async () => {
        throw new Error(NO_KEYCHAIN);
      },
      onPluginEdited: (callback) => {
        showing.add(callback);
        const unsubscribe = bridge.onPluginEdited(callback);
        return () => {
          showing.delete(callback);
          unsubscribe();
        };
      },
    },
    show: (project) => {
      for (const shown of showing) shown(project);
    },
  };
}

const CHECK_REPLY_WITH_TABLE = `${CHECK_REPLY}\n\n${CHECK_TABLE}`;

async function* checkReply(): AsyncIterable<ModelEvent> {
  yield { type: "text", delta: CHECK_REPLY_WITH_TABLE };
  yield { type: "turn", turn: { text: CHECK_REPLY_WITH_TABLE, toolCalls: [], stop: "end", usage: NO_CALLS, raw: { scriptedBySawCheck: true } } };
}

const checkProvider: ModelProvider = { streamTurn: () => checkReply() };

export const createCheckProvider: CreateProvider = () => checkProvider;
