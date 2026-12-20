import { messageOf } from "../errors";
import type { Brain, ProfileOf } from "./brain";
import { createClaudeProvider, type ClaudeProviderOptions } from "./claudeProvider";
import { ModelError, type ModelProvider } from "./provider";
import type { ProviderProfile } from "./providerProfile";

export interface KeptBrain {
  brain(): Promise<Brain>;
  smallJobsCheaper(): Promise<boolean>;
}

const BRAIN_NOT_READ = "SAW could not read which Claude model to ask, in Settings ▸ Claude:";

const SWITCH_NOT_READ = "SAW could not read whether small jobs use a cheaper model, in Settings ▸ Claude:";

async function readOrSay<T>(read: () => Promise<T>, notRead: string): Promise<T> {
  try {
    return await read();
  } catch (why) {
    throw new ModelError("other", `${notRead} ${messageOf(why)}`);
  }
}

export type CreateProvider = (apiKey: string, profileFor: ProfileOf) => ModelProvider;

export const askingAsKept = (kept: KeptBrain, profileFor: ProfileOf, providerFor: (profile: ProviderProfile) => ModelProvider): ModelProvider => ({
  async *streamTurn(request, signal) {
    const brain = await readOrSay(() => kept.brain(), BRAIN_NOT_READ);
    const smallJobsCheaper = await readOrSay(() => kept.smallJobsCheaper(), SWITCH_NOT_READ);
    yield* providerFor(profileFor(brain, smallJobsCheaper)).streamTurn(request, signal);
  },
});

export const claudeAskingAsKept =
  (kept: KeptBrain, fetch?: ClaudeProviderOptions["fetch"]): CreateProvider =>
  (apiKey, profileFor) =>
    askingAsKept(kept, profileFor, (profile) => createClaudeProvider({ apiKey, profile, fetch }));
