import type { KeyboardName } from "./bridge";

export function keyboardLabel(opened: readonly KeyboardName[]): string {
  const [first, ...others] = opened;
  if (first === undefined) return "No MIDI keyboard";
  return others.length === 0 ? first : `${first} + ${others.length} more`;
}

export function keyboardsTitle(opened: readonly KeyboardName[]): string | undefined {
  if (opened.length === 0) return undefined;
  return `MIDI keyboard${opened.length === 1 ? "" : "s"}: ${opened.join(", ")}`;
}
