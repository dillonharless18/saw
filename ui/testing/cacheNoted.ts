import type { CreateProvider } from "../model/askingAsKept";
import { BRAIN_AS_BUILT } from "../model/brain";
import type { ModelProvider } from "../model/provider";

export function providingWithCacheNoted(provider: ModelProvider) {
  const cached: boolean[] = [];
  const createProvider: CreateProvider = (_apiKey, profileFor) => ({
    streamTurn(request, signal) {
      cached.push(profileFor(BRAIN_AS_BUILT).promptCache);
      return provider.streamTurn(request, signal);
    },
  });
  return { createProvider, cached };
}
