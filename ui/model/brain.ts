import { CLAUDE_HAIKU_5_5, CLAUDE_OPUS_5_5, CLAUDE_SONNET_5_5 } from "./claudeModels";
import { CLAUDE_PROFILE, type Effort, type ProviderProfile } from "./providerProfile";

export const CLAUDE_MODELS = [CLAUDE_OPUS_5_5, CLAUDE_SONNET_5_5, CLAUDE_HAIKU_5_5] as const;

export type ClaudeModel = (typeof CLAUDE_MODELS)[number];

export const EFFORTS = ["low", "medium", "high"] as const satisfies readonly Effort[];

export interface Brain {
  readonly provider: "anthropic";
  readonly model: ClaudeModel;
  readonly effort: Effort;
}

export const BRAIN_AS_BUILT: Brain = { provider: "anthropic", model: CLAUDE_OPUS_5_5, effort: "medium" };

const FALLS_BACK: Record<ClaudeModel, boolean> = {
  [CLAUDE_OPUS_5_5]: true,
  [CLAUDE_SONNET_5_5]: true,
  [CLAUDE_HAIKU_5_5]: false,
};

const WITHOUT_FALLBACKS = { fallbacks: false, betas: [] } as const satisfies Partial<ProviderProfile>;

export type ProfileOf = (brain: Brain, smallJobsCheaper: boolean) => ProviderProfile;

export const profileOf = ({ model, effort }: Brain): ProviderProfile => ({
  ...CLAUDE_PROFILE,
  model,
  effort,
  ...(FALLS_BACK[model] ? {} : WITHOUT_FALLBACKS),
});

export const HELPER: Brain = { provider: "anthropic", model: CLAUDE_HAIKU_5_5, effort: "low" };

export const SMALL_JOBS_CHEAPER_AS_BUILT = true;

export const helperBrainOf = <B extends { readonly provider: string }>(brain: B, smallJobsCheaper: boolean): B | Brain =>
  smallJobsCheaper && brain.provider === HELPER.provider ? HELPER : brain;

export const helperProfileOf: ProfileOf = (brain, smallJobsCheaper) => ({ ...profileOf(helperBrainOf(brain, smallJobsCheaper)), promptCache: false });
