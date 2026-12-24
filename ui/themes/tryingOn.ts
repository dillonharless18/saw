import type { Turned } from "./coloursOf";
import type { Side } from "./tokens";

export interface TryingOn {
  pointedAt: string | null;
  focused: string | null;
  latest: "pointer" | "keyboard";
}

export const NOTHING_TRIED_ON: TryingOn = { pointedAt: null, focused: null, latest: "pointer" };

export const pointerReached = (trying: TryingOn, name: string): TryingOn => ({ ...trying, pointedAt: name, latest: "pointer" });

export const pointerLeft = (trying: TryingOn, name: string): TryingOn => (trying.pointedAt === name ? { ...trying, pointedAt: null } : trying);

export const focusReached = (trying: TryingOn, name: string): TryingOn => ({ ...trying, focused: name, latest: "keyboard" });

export const focusLeft = (trying: TryingOn, name: string): TryingOn => (trying.focused === name ? { ...trying, focused: null } : trying);

export const triedOn = ({ pointedAt, focused, latest }: TryingOn): string | null => (latest === "keyboard" ? (focused ?? pointedAt) : (pointedAt ?? focused));

export const coloursShown = (kept: string, trying: TryingOn): string => triedOn(trying) ?? kept;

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
