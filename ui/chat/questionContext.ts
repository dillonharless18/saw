import type { LyricsCard } from "../bridge";
import { lyricsContext } from "../model/lyrics";
import { EARLIER_CONVERSATION_NOTE } from "./systemPrompt";

export interface WhatTheAppKnows {
  told: string;
  grid: string;
  inView: string | null;
  earlierOnScreen: boolean;
  lyrics: readonly LyricsCard[];
}

export function questionContext({ told, grid, inView, earlierOnScreen, lyrics }: WhatTheAppKnows): string {
  const looking = inView === null ? "" : ` Their editor has ${inView} in view.`;
  const facts = `${told.trimEnd()}\nThe user's Grid step is ${grid}.${looking}`;
  const said = [facts, lyricsContext(lyrics), earlierOnScreen ? EARLIER_CONVERSATION_NOTE : ""];
  return said.filter((part) => part !== "").join("\n");
}
