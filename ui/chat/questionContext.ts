import type { LyricsCard } from "../bridge";
import { lyricsContext } from "../model/lyrics";

export interface WhatTheAppKnows {
  told: string;
  grid: string;
  inView: string | null;
  lyrics: readonly LyricsCard[];
}

export function questionContext({ told, grid, inView, lyrics }: WhatTheAppKnows): string {
  const looking = inView === null ? "" : ` Their editor has ${inView} in view.`;
  const facts = `${told.trimEnd()}\nThe user's Grid step is ${grid}.${looking}`;
  const said = [facts, lyricsContext(lyrics)];
  return said.filter((part) => part !== "").join("\n");
}
