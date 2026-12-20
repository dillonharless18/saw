import type { CreateProvider, KeptAsking } from "../model/askingAsKept";
import { CLAUDE_HAIKU_5_5, CLAUDE_OPUS_5_5 } from "../model/claudeModels";
import type { ModelProvider } from "../model/provider";
import type { ProviderProfile } from "../model/providerProfile";

export type ProfileNoted = Pick<ProviderProfile, "model" | "effort" | "promptCache">;

export const CHAT_AS_BUILT: ProfileNoted = { model: CLAUDE_OPUS_5_5, effort: "medium", promptCache: true };

export const HAIKU_AT_LOW_UNCACHED: ProfileNoted = { model: CLAUDE_HAIKU_5_5, effort: "low", promptCache: false };

export const BRAIN_UNCACHED: ProfileNoted = { ...CHAT_AS_BUILT, promptCache: false };

export function providingWithProfilesNoted(provider: ModelProvider, kept: KeptAsking) {
  const profiles: ProfileNoted[] = [];
  const createProvider: CreateProvider = (_apiKey, readProfile) => ({
    async *streamTurn(request, signal) {
      const { model, effort, promptCache } = await readProfile(kept);
      profiles.push({ model, effort, promptCache });
      yield* provider.streamTurn(request, signal);
    },
  });
  return { createProvider, profiles };
}
