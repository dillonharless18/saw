import type { Turned } from "./coloursOf";
import type { Side } from "./tokens";

export interface TryingOn {
  kept: string;
  pointedAt: string | null;
  focused: string | null;
}

export const triedOn = ({ pointedAt, focused }: Pick<TryingOn, "pointedAt" | "focused">): string | null => pointedAt ?? focused;

export const coloursShown = (trying: TryingOn): string => triedOn(trying) ?? trying.kept;

type Step = (at: number, count: number, across: number) => number;

const STEPS: Record<string, Step> = {
  ArrowRight: (at, count) => Math.min(at + 1, count - 1),
  ArrowLeft: (at) => Math.max(at - 1, 0),
  ArrowDown: (at, count, across) => (at + across < count ? at + across : at),
  ArrowUp: (at, _, across) => (at - across >= 0 ? at - across : at),
  Home: () => 0,
  End: (_, count) => count - 1,
};

export function tileAfterKey(at: number, key: string, count: number, across: number): number | null {
  const step = STEPS[key];
  return step ? step(at, count, across) : null;
}

const SIDE_WORDS: Record<Side, string> = { dark: "Dark", light: "Light" };
const TURNED_WORDS: Record<Turned["what"], string> = { accent: "accent", note: "note colour" };

export function turnedInWords(name: string, side: Side, turned: readonly Turned[]): string | null {
  if (turned.length === 0) return null;
  const each = turned.map(({ what, by }) => `${TURNED_WORDS[what]} ${by}°`).join(" and its ");
  return `In ${SIDE_WORDS[side]}, SAW turned ${name}'s ${each} round the colour wheel, so that every colour that carries a meaning can still be seen and told apart.`;
}
