import type { Lyrics, LyricsCard } from "../bridge";

export const cardOf = (claudes: Lyrics): LyricsCard => ({ claudes, yours: claudes });

export const isEdited = ({ claudes, yours }: LyricsCard): boolean => JSON.stringify(claudes) !== JSON.stringify(yours);

export const linesOf = (text: string): string[] => text.split("\n");

export const textOf = (lines: readonly string[]): string => lines.join("\n");

export const withSectionText = (lyrics: Lyrics, section: number, text: string): Lyrics => ({
  ...lyrics,
  sections: lyrics.sections.map((each, place) => (place === section ? { ...each, lines: linesOf(text) } : each)),
});

export interface HoldsLyrics {
  lyrics?: LyricsCard[];
}

export function withYours<Entry extends HoldsLyrics>(entry: Entry, card: number, yours: Lyrics): Entry {
  if (!entry.lyrics) return entry;
  return { ...entry, lyrics: entry.lyrics.map((each, place) => (place === card ? { ...each, yours } : each)) };
}

export const usersLyricsIn = (entries: readonly HoldsLyrics[]): Lyrics[] =>
  entries.flatMap((entry) => entry.lyrics ?? []).map((card) => card.yours);

const escapedJson = (lyrics: Lyrics) => JSON.stringify(lyrics).replace(/</g, "\\u003c").replace(/>/g, "\\u003e");

export const LYRICS_CONTEXT_HEADING =
  "The lyrics cards in this conversation, from the first, each as the user has it now, their edits included. " +
  "Where a card differs from what you proposed, the user's version here is the one to work from:";

export function lyricsContext(lyrics: readonly Lyrics[]): string {
  if (lyrics.length === 0) return "";
  const cards = lyrics.map((each, place) => `Lyrics card ${place + 1}: ${escapedJson(each)}`);
  return [LYRICS_CONTEXT_HEADING, ...cards].join("\n");
}
