import { describe, expect, it } from "vitest";

import { BRAIN_AS_BUILT, profileOf, SMALL_JOBS_BRAIN, smallJobsBrainOf, smallJobsProfileOf, type Brain } from "./brain";
import { CLAUDE_HAIKU_5_5, CLAUDE_SONNET_5_5 } from "./claudeModels";
import { CLAUDE_PROFILE } from "./providerProfile";

const brain = (some: Partial<Brain>): Brain => ({ ...BRAIN_AS_BUILT, ...some });

describe("the profile a chosen model and effort ask with", () => {
  it("is Claude's profile as it was before the choice, with nothing chosen", () => {
    expect(BRAIN_AS_BUILT).toEqual({ provider: "anthropic", model: "claude-opus-5-5", effort: "medium" });
    expect(profileOf(BRAIN_AS_BUILT)).toEqual(CLAUDE_PROFILE);
  });

  it.each(["low", "high"] as const)("changes only the effort for effort %s", (effort) => {
    expect(profileOf(brain({ effort }))).toEqual({ ...CLAUDE_PROFILE, effort });
  });

  it("changes only the model and effort for Sonnet 5.5", () => {
    expect(profileOf(brain({ model: CLAUDE_SONNET_5_5, effort: "low" }))).toEqual({ ...CLAUDE_PROFILE, model: CLAUDE_SONNET_5_5, effort: "low" });
  });

  it("asks Haiku 5.5 for no fallback, which it does not have, and so sends no fallback beta", () => {
    expect(profileOf(brain({ model: CLAUDE_HAIKU_5_5 }))).toEqual({ ...CLAUDE_PROFILE, model: CLAUDE_HAIKU_5_5, fallbacks: false, betas: [] });
  });
});

describe("the profile small jobs ask with", () => {
  const SONNET_AT_HIGH = brain({ model: CLAUDE_SONNET_5_5, effort: "high" });

  it("is Haiku 5.5 at effort low, with no cache mark and no fallbacks, for a Claude brain with the switch on", () => {
    expect(SMALL_JOBS_BRAIN).toEqual({ provider: "anthropic", model: CLAUDE_HAIKU_5_5, effort: "low" });
    expect(smallJobsProfileOf(SONNET_AT_HIGH, true)).toEqual({
      ...CLAUDE_PROFILE,
      model: CLAUDE_HAIKU_5_5,
      effort: "low",
      fallbacks: false,
      betas: [],
      promptCache: false,
    });
  });

  it("is the brain's own model and effort, with no cache mark, with the switch off", () => {
    expect(smallJobsProfileOf(SONNET_AT_HIGH, false)).toEqual({ ...profileOf(SONNET_AT_HIGH), promptCache: false });
  });

  it.each([true, false])("never moves a brain that is not Claude's to Claude, with the switch %s", (cheaper) => {
    const local = { provider: "ollama", model: "qwen3:8b", effort: "low" } as const;
    expect(smallJobsBrainOf(local, cheaper)).toBe(local);
  });
});
