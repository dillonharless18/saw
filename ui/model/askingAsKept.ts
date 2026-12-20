import { messageOf } from "../errors";
import type { Brain, ProfileOf } from "./brain";
import { createClaudeProvider, type ClaudeProviderOptions } from "./claudeProvider";
import { ModelError, type ModelProvider } from "./provider";
import type { ProviderProfile } from "./providerProfile";

export interface KeptBrain {
  brain(): Promise<Brain>;
}

const NOT_READ = "SAW could not read which Claude model to ask, in Settings ▸ Claude:";

async function brainOrSay(kept: KeptBrain): Promise<Brain> {
  try {
    return await kept.brain();
  } catch (why) {
    throw new ModelError("other", `${NOT_READ} ${messageOf(why)}`);
  }
}

export type CreateProvider = (apiKey: string, profileFor: ProfileOf) => ModelProvider;

export const askingAsKept = (kept: KeptBrain, profileFor: ProfileOf, providerFor: (profile: ProviderProfile) => ModelProvider): ModelProvider => ({
  async *streamTurn(request, signal) {
    const brain = await brainOrSay(kept);
    yield* providerFor(profileFor(brain)).streamTurn(request, signal);
  },
});

export const claudeAskingAsKept =
  (kept: KeptBrain, fetch?: ClaudeProviderOptions["fetch"]): CreateProvider =>
  (apiKey, profileFor) =>
    askingAsKept(kept, profileFor, (profile) => createClaudeProvider({ apiKey, profile, fetch }));
