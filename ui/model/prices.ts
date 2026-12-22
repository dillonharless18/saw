import { CLAUDE_HAIKU_5_5, CLAUDE_OPUS_4_8, CLAUDE_OPUS_5, CLAUDE_OPUS_5_5, CLAUDE_OPUS_5_6, CLAUDE_SONNET_5, CLAUDE_SONNET_5_5, CLAUDE_SONNET_5_6 } from "./claudeModels";
import type { TokenUse } from "./usage";

export type PricePerMillionTokens = Readonly<Record<keyof TokenUse, number>>;

export const PRICES_SOURCE = "https://platform.claude.com/docs/en/about-claude/pricing";

export const PRICES_READ_ON = "2026-12-21";

const OPUS_5_6_AND_5_5: PricePerMillionTokens = { input: 4, cacheWritten5m: 5, cacheWritten1h: 8, cacheRead: 0.2, output: 20 };

const OPUS_5_AND_4_8: PricePerMillionTokens = { input: 5, cacheWritten5m: 6.25, cacheWritten1h: 10, cacheRead: 0.5, output: 25 };

const SONNET_5_6_AND_5_5: PricePerMillionTokens = { input: 2, cacheWritten5m: 2.5, cacheWritten1h: 4, cacheRead: 0.1, output: 10 };

const SONNET_5: PricePerMillionTokens = { input: 2, cacheWritten5m: 2.5, cacheWritten1h: 4, cacheRead: 0.2, output: 10 };

const HAIKU_5_5_SHORT_PROMPT: PricePerMillionTokens = { input: 0.1, cacheWritten5m: 0.125, cacheWritten1h: 0.2, cacheRead: 0.01, output: 0.5 };

const HAIKU_5_5_LONG_PROMPT: PricePerMillionTokens = { input: 0.5, cacheWritten5m: 0.625, cacheWritten1h: 1, cacheRead: 0.05, output: 2.5 };

const HAIKU_SHORT_PROMPT_TOKENS = 100_000;

const promptLength = (tokens: TokenUse) => tokens.input + tokens.cacheWritten5m + tokens.cacheWritten1h + tokens.cacheRead;

type PriceFor = (tokens: TokenUse) => PricePerMillionTokens;

const always = (price: PricePerMillionTokens): PriceFor => () => price;

const haiku55: PriceFor = (tokens) => (promptLength(tokens) > HAIKU_SHORT_PROMPT_TOKENS ? HAIKU_5_5_LONG_PROMPT : HAIKU_5_5_SHORT_PROMPT);

const PRICES = new Map<string, PriceFor>([
  [CLAUDE_OPUS_5_6, always(OPUS_5_6_AND_5_5)],
  [CLAUDE_OPUS_5_5, always(OPUS_5_6_AND_5_5)],
  [CLAUDE_OPUS_5, always(OPUS_5_AND_4_8)],
  [CLAUDE_OPUS_4_8, always(OPUS_5_AND_4_8)],
  [CLAUDE_SONNET_5_6, always(SONNET_5_6_AND_5_5)],
  [CLAUDE_SONNET_5_5, always(SONNET_5_6_AND_5_5)],
  [CLAUDE_SONNET_5, always(SONNET_5)],
  [CLAUDE_HAIKU_5_5, haiku55],
]);

export const priceOf = (model: string, tokens: TokenUse): PricePerMillionTokens | null => PRICES.get(model)?.(tokens) ?? null;
