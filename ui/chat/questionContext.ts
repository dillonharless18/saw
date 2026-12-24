import type { LyricsCard } from "../bridge";
import { namesInWords } from "../busActions";
import { lyricsContext } from "../model/lyrics";

export interface WhatTheAppKnows {
  told: string;
  grid: string;
  inView: string | null;
  lyrics: readonly LyricsCard[];
  tracksSelected: readonly string[];
  strip: string;
}

const quoted = (name: string) => `"${name}"`;

const tracksSelectedWords = (names: readonly string[]) =>
  names.length < 2 ? "" : ` They have selected the tracks ${namesInWords(names.map(quoted))}.`;

export function questionContext({ told, grid, inView, lyrics, tracksSelected, strip }: WhatTheAppKnows): string {
  const looking = inView === null ? "" : ` Their editor has ${inView} in view.`;
  const facts = `${told.trimEnd()}\nThe user's Grid step is ${grid}.${looking}${tracksSelectedWords(tracksSelected)}`;
  const said = [facts, strip, lyricsContext(lyrics)];
  return said.filter((part) => part !== "").join("\n");
}
