import type { Said } from "./replyOutcome";

const SHOWN_FOLDED = 2;

const lowerFirst = (words: string) => words.charAt(0).toLowerCase() + words.slice(1);

const howMany = (count: number) => `${count} ${count === 1 ? "step" : "steps"}`;

export function stepsSummary(steps: readonly string[]): string {
  const shown = steps.slice(0, SHOWN_FOLDED).map(lowerFirst).join("; ");
  const more = steps.length > SHOWN_FOLDED ? "…" : "";
  return `${howMany(steps.length)}: ${shown}${more}`;
}

export function withSteps(said: readonly Said[], steps: readonly string[]): Said[] {
  if (steps.length === 0) return [...said];
  return said.map((one, place) => (place === 0 ? { ...one, steps: [...steps] } : one));
}
