export interface FixedTextPart {
  readonly kind: "system prompt" | "tool";
  readonly name: string;
  readonly characters: number;
}

export interface FixedTextBudget {
  readonly total: number;
  readonly perTool: number;
  readonly ownCaps: Readonly<Record<string, number>>;
}

interface SystemBlock {
  readonly text: string;
  readonly cache_control?: unknown;
}

interface SentTool {
  readonly name?: string;
  readonly type?: string | null;
  readonly defer_loading?: boolean;
}

export interface SentParams {
  readonly system?: string | readonly SystemBlock[];
  readonly tools?: readonly SentTool[];
}

function cachedSystemOf(system: SentParams["system"]): string {
  if (system === undefined) return "";
  if (typeof system === "string") return system;
  const breakpoint = system.findIndex((block) => block.cache_control !== undefined);
  const fixed = breakpoint < 0 ? system : system.slice(0, breakpoint + 1);
  return fixed.map((block) => block.text).join("");
}

export const fixedTextPartsOf = ({ system, tools = [] }: SentParams): FixedTextPart[] => [
  { kind: "system prompt", name: "system prompt", characters: cachedSystemOf(system).length },
  ...tools
    .filter((tool) => tool.defer_loading !== true)
    .map((tool): FixedTextPart => ({ kind: "tool", name: tool.name ?? tool.type ?? "", characters: JSON.stringify(tool).length })),
];

const totalOf = (parts: readonly FixedTextPart[]) => parts.reduce((sum, part) => sum + part.characters, 0);

const capOf = (part: FixedTextPart, budget: FixedTextBudget) => budget.ownCaps[part.name] ?? budget.perTool;

const grouped = (n: number) => n.toLocaleString("en-US");

export function overBudget(parts: readonly FixedTextPart[], budget: FixedTextBudget): string[] {
  const total = totalOf(parts);
  const overall = total > budget.total ? [`all of it: ${grouped(total)} characters, budget ${grouped(budget.total)}`] : [];
  const tools = parts
    .filter((part) => part.kind === "tool" && part.characters > capOf(part, budget))
    .map((part) => `tool ${part.name}: ${grouped(part.characters)} characters, cap ${grouped(capOf(part, budget))}`);
  return [...overall, ...tools];
}

export const sizesByPart = (parts: readonly FixedTextPart[]): string =>
  [...parts]
    .sort((a, b) => b.characters - a.characters)
    .map((part) => `${grouped(part.characters).padStart(7)}  ${part.kind === "tool" ? `tool ${part.name}` : part.name}`)
    .concat(`${grouped(totalOf(parts)).padStart(7)}  in all, ${parts.length} parts`)
    .join("\n");
