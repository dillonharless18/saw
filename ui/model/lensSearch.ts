import { plainLineOf } from "./lensPreview";
import type { Lens, PartKind } from "./lenses";

export type LensSought = Pick<Lens, "name" | "parts">;

export interface WordsSought {
  lower: string;
}

export interface Shown {
  before: string;
  word: string;
  after: string;
}

export type LensFound = { by: "name" } | { by: "part"; kind: PartKind; shows: Shown };

const AROUND_BEFORE = 24;
const AROUND_AFTER = 40;
const CUT = "…";

export function wordsSought(typed: string): WordsSought | null {
  const lower = typed.trim().toLowerCase();
  return lower === "" ? null : { lower };
}

const startOfWordAfter = (text: string, from: number): number => (from <= 0 ? 0 : text.indexOf(" ", from) + 1);

const endOfWordBefore = (text: string, after: number, to: number): number => {
  if (to >= text.length) return text.length;
  const space = text.lastIndexOf(" ", to);
  return space > after ? space : to;
};

function shownWhole(line: string, at: number, length: number): Shown {
  return { before: line.slice(0, at), word: line.slice(at, at + length), after: line.slice(at + length) };
}

function shownAround(text: string, at: number, length: number): Shown {
  const end = at + length;
  const from = startOfWordAfter(text, at - AROUND_BEFORE);
  const to = endOfWordBefore(text, end, end + AROUND_AFTER);
  return {
    before: (from > 0 ? CUT : "") + text.slice(from, at),
    word: text.slice(at, end),
    after: text.slice(end, to) + (to < text.length ? CUT : ""),
  };
}

function foundIn(lens: LensSought, { lower }: WordsSought, lineOf: (part: Lens["parts"][number]) => string, show: typeof shownWhole): LensFound | null {
  for (const part of lens.parts) {
    const line = lineOf(part);
    const at = line.toLowerCase().indexOf(lower);
    if (at >= 0) return { by: "part", kind: part.kind, shows: show(line, at, lower.length) };
  }
  return null;
}

export function lensFound(lens: LensSought, sought: WordsSought | null): LensFound | null {
  if (sought === null || lens.name.toLowerCase().includes(sought.lower)) return { by: "name" };
  return foundIn(lens, sought, plainLineOf, shownWhole) ?? foundIn(lens, sought, (part) => part.text, shownAround);
}
