import { tokenTotal, type Spent, type TokenUse } from "../model/usage";

const SMALLEST_SHOWN = 0.01;

const counted = (n: number) => n.toLocaleString("en-US");

const money = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD", minimumFractionDigits: 2, maximumFractionDigits: 2 });

export const dollarsWorded = (dollars: number): string =>
  dollars > 0 && dollars < SMALLEST_SHOWN ? `under ${money.format(SMALLEST_SHOWN)}` : money.format(dollars);

const tokensWorded = (n: number) => `${counted(n)} ${n === 1 ? "token" : "tokens"}`;

const pricedWorded = ({ dollars, unpriced }: Spent) => (unpriced ? `${dollarsWorded(dollars)} and some unpriced` : dollarsWorded(dollars));

export const spentSummary = (label: string, spent: Spent): string => `${label}: ${tokensWorded(tokenTotal(spent.tokens))} · ${pricedWorded(spent)}`;

const KIND_NAMES: readonly (readonly [keyof TokenUse, string])[] = [
  ["input", "Input"],
  ["cacheWritten5m", "Cache written, 5 minutes"],
  ["cacheWritten1h", "Cache written, 1 hour"],
  ["cacheRead", "Cache read"],
  ["output", "Output and thinking"],
];

export const spentBreakdown = ({ tokens }: Spent): (readonly [string, string])[] => KIND_NAMES.map(([kind, name]) => [name, counted(tokens[kind])]);
