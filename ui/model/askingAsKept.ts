import { messageOf } from "../errors";
import { profileOf, smallJobsProfileOf, type Brain } from "./brain";
import { createClaudeProvider, type ClaudeProviderOptions } from "./claudeProvider";
import { ModelError, type ModelProvider } from "./provider";
import type { ProviderProfile } from "./providerProfile";

export interface KeptAsking {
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

export type ReadProfile = (kept: KeptAsking) => Promise<ProviderProfile>;

const brainKept = (kept: KeptAsking) => readOrSay(() => kept.brain(), BRAIN_NOT_READ);

export const chatProfile: ReadProfile = async (kept) => profileOf(await brainKept(kept));

export const smallJobsProfile: ReadProfile = async (kept) =>
  smallJobsProfileOf(await brainKept(kept), await readOrSay(() => kept.smallJobsCheaper(), SWITCH_NOT_READ));

export type CreateProvider = (apiKey: string, readProfile: ReadProfile) => ModelProvider;

export const askingAsKept = (kept: KeptAsking, readProfile: ReadProfile, providerFor: (profile: ProviderProfile) => ModelProvider): ModelProvider => ({
  async *streamTurn(request, signal) {
    yield* providerFor(await readProfile(kept)).streamTurn(request, signal);
  },
});

export const claudeAskingAsKept =
  (kept: KeptAsking, fetch?: ClaudeProviderOptions["fetch"]): CreateProvider =>
  (apiKey, readProfile) =>
    askingAsKept(kept, readProfile, (profile) => createClaudeProvider({ apiKey, profile, fetch }));
