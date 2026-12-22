import { priceOf, type PricePerMillionTokens } from "./prices";

export interface TokenUse {
  input: number;
  cacheWritten5m: number;
  cacheWritten1h: number;
  cacheRead: number;
  output: number;
}

export interface CallUsage {
  model: string;
  tokens: TokenUse;
  unbilled?: true;
}

export interface Spent {
  tokens: TokenUse;
  dollars: number;
  unpriced: boolean;
}

const TOKEN_KINDS = ["input", "cacheWritten5m", "cacheWritten1h", "cacheRead", "output"] as const satisfies readonly (keyof TokenUse)[];

export const NO_TOKENS: TokenUse = { input: 0, cacheWritten5m: 0, cacheWritten1h: 0, cacheRead: 0, output: 0 };

export const NO_CALLS: readonly CallUsage[] = [];

export const NOTHING_SPENT: Spent = { tokens: NO_TOKENS, dollars: 0, unpriced: false };

const TOKENS_PER_PRICE = 1_000_000;

export const tokenTotal = (tokens: TokenUse): number => TOKEN_KINDS.reduce((total, kind) => total + tokens[kind], 0);

const addTokens = (a: TokenUse, b: TokenUse): TokenUse => ({
  input: a.input + b.input,
  cacheWritten5m: a.cacheWritten5m + b.cacheWritten5m,
  cacheWritten1h: a.cacheWritten1h + b.cacheWritten1h,
  cacheRead: a.cacheRead + b.cacheRead,
  output: a.output + b.output,
});

const priced = (tokens: TokenUse, price: PricePerMillionTokens): number =>
  TOKEN_KINDS.reduce((dollars, kind) => dollars + (tokens[kind] * price[kind]) / TOKENS_PER_PRICE, 0);

export function costOf({ model, tokens, unbilled }: CallUsage): number | null {
  if (unbilled) return 0;
  const price = priceOf(model, tokens);
  return price ? priced(tokens, price) : null;
}

const withCall = (spent: Spent, call: CallUsage): Spent => {
  const dollars = costOf(call);
  return {
    tokens: addTokens(spent.tokens, call.tokens),
    dollars: spent.dollars + (dollars ?? 0),
    unpriced: spent.unpriced || dollars === null,
  };
};

export const spentAfter = (spent: Spent, calls: readonly CallUsage[]): Spent => calls.reduce(withCall, spent);

export interface SpentInChat {
  spent: Spent;
  restored: Spent;
}

export const NOTHING_SPENT_IN_CHAT: SpentInChat = { spent: NOTHING_SPENT, restored: NOTHING_SPENT };

export const spentInChatAfter = (now: SpentInChat, calls: readonly CallUsage[], bringingBackTheEarlierChat: boolean): SpentInChat => ({
  spent: spentAfter(now.spent, calls),
  restored: bringingBackTheEarlierChat ? spentAfter(now.restored, calls) : now.restored,
});
