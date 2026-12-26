import type { Bridge } from "../bridge";
import type { CreateProvider } from "../model/askingAsKept";
import type { ModelEvent, ModelProvider } from "../model/provider";
import { NO_CALLS } from "../model/usage";

export const CHECK_KEY = "saw-check-has-no-key";
export const NO_KEYCHAIN = "SAW Check keeps no API key: it never reads or writes the keychain.";
export const CHECK_REPLY = "This is SAW Check: Claude's replies here are scripted, and no request leaves this Mac.";
export const LAUNCH_PICTURE = "launch";
const DRAWN_WITHIN_MS = 30_000;
const LOOK_EVERY_MS = 100;

export function checkBridge(bridge: Bridge): Bridge {
  return {
    ...bridge,
    getApiKey: async () => CHECK_KEY,
    setApiKey: async () => {
      throw new Error(NO_KEYCHAIN);
    },
  };
}

async function* checkReply(): AsyncIterable<ModelEvent> {
  yield { type: "text", delta: CHECK_REPLY };
  yield { type: "turn", turn: { text: CHECK_REPLY, toolCalls: [], stop: "end", usage: NO_CALLS, raw: { scriptedBySawCheck: true } } };
}

const checkProvider: ModelProvider = { streamTurn: () => checkReply() };

export const createCheckProvider: CreateProvider = () => checkProvider;

export type CheckShell = {
  isDrawn: () => boolean;
  keepPicture: (name: string) => Promise<void>;
  done: () => Promise<void>;
  wait: (ms: number) => Promise<void>;
};

export type LaunchRun = { drawn: boolean; pictured: string | null; failure: string | null };

async function waitUntilDrawn(shell: CheckShell): Promise<boolean> {
  for (let waited = 0; waited < DRAWN_WITHIN_MS; waited += LOOK_EVERY_MS) {
    if (shell.isDrawn()) return true;
    await shell.wait(LOOK_EVERY_MS);
  }
  return shell.isDrawn();
}

async function pictured(shell: CheckShell): Promise<Pick<LaunchRun, "pictured" | "failure">> {
  try {
    await shell.keepPicture(LAUNCH_PICTURE);
    return { pictured: LAUNCH_PICTURE, failure: null };
  } catch (error) {
    return { pictured: null, failure: String(error) };
  }
}

export async function launchRun(shell: CheckShell): Promise<LaunchRun> {
  const drawn = await waitUntilDrawn(shell);
  const run: LaunchRun = drawn ? { drawn, ...(await pictured(shell)) } : { drawn, pictured: null, failure: "the page was not drawn in time" };
  await shell.done();
  return run;
}
