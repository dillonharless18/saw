export type Effort = "low" | "medium" | "high";

export interface ProviderProfile {
  readonly model: string;
  readonly maxTokens: number;
  readonly betas: readonly string[];
  readonly fallbacks: boolean;
  readonly promptCache: boolean;
  readonly effort: Effort | null;
  readonly thinking: boolean;
  readonly strictTools: boolean;
  readonly eagerToolInput: boolean;
}

export const CLAUDE_PROFILE: ProviderProfile = {
  model: "claude-opus-5-5",
  maxTokens: 64_000,
  betas: ["server-side-fallback-2026-07-01"],
  fallbacks: true,
  promptCache: true,
  effort: "medium",
  thinking: true,
  strictTools: true,
  eagerToolInput: true,
};
