import { CLAUDE_OPUS_4_8, CLAUDE_OPUS_5, CLAUDE_OPUS_5_5 } from "./claudeModels";
import type { TokenUse } from "./usage";

export type PricePerMillionTokens = Readonly<Record<keyof TokenUse, number>>;

export const PRICES_SOURCE = "https://platform.claude.com/docs/en/about-claude/pricing";

export const PRICES_READ_ON = "2026-12-15";

const OPUS_5_5: PricePerMillionTokens = { input: 4, cacheWritten5m: 5, cacheWritten1h: 8, cacheRead: 0.2, output: 20 };

const OPUS_5_AND_4_8: PricePerMillionTokens = { input: 5, cacheWritten5m: 6.25, cacheWritten1h: 10, cacheRead: 0.5, output: 25 };

const PRICES = new Map<string, PricePerMillionTokens>([
  [CLAUDE_OPUS_5_5, OPUS_5_5],
  [CLAUDE_OPUS_5, OPUS_5_AND_4_8],
  [CLAUDE_OPUS_4_8, OPUS_5_AND_4_8],
]);

export const priceOf = (model: string): PricePerMillionTokens | null => PRICES.get(model) ?? null;
