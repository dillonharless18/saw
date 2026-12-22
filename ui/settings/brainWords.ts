import type { ClaudeModel } from "../model/brain";
import { CLAUDE_HAIKU_5_5, CLAUDE_OPUS_5_5, CLAUDE_OPUS_5_6, CLAUDE_SONNET_5_5, CLAUDE_SONNET_5_6 } from "../model/claudeModels";
import type { Effort } from "../model/providerProfile";
import type { ChoiceWords } from "./ChoiceGroup";

export const MODEL_WORDS: Record<ClaudeModel, ChoiceWords> = {
  [CLAUDE_OPUS_5_6]: { label: "Opus 5.6", line: "Anthropic's newest, and the one it suggests starting with. Costs the most, the same as Opus 5.5." },
  [CLAUDE_OPUS_5_5]: { label: "Opus 5.5", line: "The Opus SAW asked before 5.6 came out. Costs the most, the same as Opus 5.6." },
  [CLAUDE_SONNET_5_6]: { label: "Sonnet 5.6", line: "About half an Opus's price on every token. The newer Sonnet, at Sonnet 5.5's price." },
  [CLAUDE_SONNET_5_5]: { label: "Sonnet 5.5", line: "About half an Opus's price on every token, and a little less careful with hard requests." },
  [CLAUDE_HAIKU_5_5]: {
    label: "Haiku 5.5",
    line: "From a fortieth to a twentieth of an Opus's price per token, five times that once Claude is sent over 100,000 tokens. Quick, but likelier to miss part of a long request.",
  },
};

export const EFFORT_WORDS: Record<Effort, ChoiceWords> = {
  low: { label: "Low", line: "Thinks least: the cheapest and quickest, and likelier to skip a step." },
  medium: { label: "Medium", line: "As SAW has always asked: some thought, at a middling cost." },
  high: { label: "High", line: "Thinks longest: costs more and takes longer, for hard requests." },
};

export const BRAIN_HINT =
  "Kept for SAW as a whole, and heard from Claude's next answer. The first answer after a change pays to write Claude's cache again, since a different model or effort cannot reuse it.";
