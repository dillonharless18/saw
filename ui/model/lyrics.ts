import type { Lyrics, LyricsCard, LyricsSection } from "../bridge";
import { jsonForContext } from "../quotedName";

export const sameLyrics = (a: Lyrics, b: Lyrics): boolean => JSON.stringify(a) === JSON.stringify(b);

export const cardOf = (id: number, made: number, claudes: Lyrics): LyricsCard => ({ id, made, claudes, yours: claudes, versions: [] });

export const nextCardId = (cards: readonly LyricsCard[], numberedAlready = 0): number =>
  cards.reduce((most, card) => Math.max(most, card.id), numberedAlready) + 1;

export const isEdited = ({ claudes, yours }: LyricsCard): boolean => !sameLyrics(claudes, yours);

export const linesOf = (text: string): string[] => text.split("\n");

export const textOf = (lines: readonly string[]): string => lines.join("\n");

export const withSectionText = (lyrics: Lyrics, section: number, text: string): Lyrics => ({
  ...lyrics,
  sections: lyrics.sections.map((each, place) => (place === section ? { ...each, lines: linesOf(text) } : each)),
});

export const lyricsAsText = (lyrics: Lyrics): string =>
  [lyrics.title, ...lyrics.sections.map((section) => [`[${section.name}]`, ...section.lines].join("\n"))].join("\n\n");

const lastKept = (card: LyricsCard): Lyrics => card.versions.at(-1)?.lyrics ?? card.claudes;

export const withYours = (card: LyricsCard, yours: Lyrics): LyricsCard => ({ ...card, yours });

export function withVersionKept(card: LyricsCard, now: number): LyricsCard {
  if (sameLyrics(card.yours, lastKept(card))) return card;
  return { ...card, versions: [...card.versions, { saved: now, lyrics: card.yours }] };
}

export function withVersionMadeCurrent(card: LyricsCard, lyrics: Lyrics, now: number): LyricsCard {
  const draftKept = withVersionKept(card, now);
  return { ...draftKept, yours: lyrics, versions: [...draftKept.versions, { saved: now, lyrics }] };
}

export const withCard = (cards: readonly LyricsCard[], id: number, change: (card: LyricsCard) => LyricsCard): LyricsCard[] =>
  cards.map((card) => (card.id === id ? change(card) : card));

export const cardNumbered = (cards: readonly LyricsCard[], id: number): LyricsCard | undefined => cards.find((card) => card.id === id);

export const newestFirst = (cards: readonly LyricsCard[]): LyricsCard[] => [...cards].sort((a, b) => b.made - a.made || b.id - a.id);

export const currentVersion = (card: LyricsCard): number | null =>
  historyOf(card).reduce<number | null>((current, kept) => (sameLyrics(kept.lyrics, card.yours) ? kept.version : current), null);

export const CLAUDES_ORIGINAL = "Claude's original";

export interface KeptVersion {
  version: number;
  name: string;
  when: number;
  lyrics: Lyrics;
}

export const historyOf = (card: LyricsCard): KeptVersion[] => [
  { version: 0, name: CLAUDES_ORIGINAL, when: card.made, lyrics: card.claudes },
  ...card.versions.map((kept, place) => ({ version: place + 1, name: `Version ${place + 1}`, when: kept.saved, lyrics: kept.lyrics })),
];

export const LYRICS_CONTEXT_HEADING =
  "The project's lyrics cards, each by its number and as the user has it now, their edits included. " +
  "Where a card differs from what you proposed, the user's version here is the one to work from:";

export function lyricsContext(cards: readonly LyricsCard[]): string {
  if (cards.length === 0) return "";
  const told = cards.map((card) => `Lyrics card ${card.id}: ${jsonForContext(card.yours)}`);
  return [LYRICS_CONTEXT_HEADING, ...told].join("\n");
}

const timeOf = (ms: number) => new Date(ms).toISOString();

export function lyricsListed(cards: readonly LyricsCard[], now: number): string {
  const listed = newestFirst(cards).map((card) => ({
    card: card.id,
    title: card.yours.title,
    made: timeOf(card.made),
    versions: historyOf(card).map(({ version, name, when }) => ({ version, name, saved: timeOf(when) })),
  }));
  return JSON.stringify({ now: timeOf(now), lyrics: listed });
}

export const CURRENT_WORDS = -1;

export interface LyricsRead {
  card: number;
  version: number;
}

type Found<T> = { request: T } | { refusal: string };

function keptVersion(cards: readonly LyricsCard[], { card, version }: LyricsRead): Found<{ found: LyricsCard; kept: KeptVersion }> {
  const found = cardNumbered(cards, card);
  if (!found) return { refusal: `INVALID_INPUT: there is no lyrics card ${card}. List the lyrics to see their numbers.` };
  const kept = historyOf(found).find((each) => each.version === version);
  if (!kept) return { refusal: `INVALID_INPUT: lyrics card ${card} has no version ${version}. Its versions are 0 to ${found.versions.length}.` };
  return { request: { found, kept } };
}

export function lyricsVersionRead(cards: readonly LyricsCard[], read: LyricsRead): Found<string> {
  const { card, version } = read;
  const current = version === CURRENT_WORDS ? cardNumbered(cards, card) : undefined;
  if (current) return { request: jsonForContext({ card, version: "the user's current words", lyrics: current.yours }) };
  const looked = keptVersion(cards, read);
  if ("refusal" in looked) return looked;
  const { kept } = looked.request;
  return { request: jsonForContext({ card, version, name: kept.name, saved: timeOf(kept.when), lyrics: kept.lyrics }) };
}

export interface LyricsMadeCurrent {
  card: number;
  lyrics: Lyrics;
  told: string;
}

export function lyricsMadeCurrent(cards: readonly LyricsCard[], asked: LyricsRead): Found<LyricsMadeCurrent> {
  const looked = keptVersion(cards, asked);
  if ("refusal" in looked) return looked;
  const { found, kept } = looked.request;
  if (sameLyrics(kept.lyrics, found.yours))
    return { refusal: `INVALID_INPUT: ${kept.name} of lyrics card ${asked.card} is already the user's current words. Nothing was changed.` };
  const added = withVersionMadeCurrent(found, kept.lyrics, 0).versions.length;
  const draft = added > found.versions.length + 1 ? `the user's unsaved words are kept as version ${added - 1}, ` : "";
  return {
    request: {
      card: asked.card,
      lyrics: kept.lyrics,
      told:
        `Made ${kept.name} of lyrics card ${asked.card} current: it is kept as version ${added}, ${draft}every earlier version is kept, ` +
        "and the card in the chat shows its words. Like the user's Make current, it is not an undo step.",
    },
  };
}

export const wordsOf = (lyrics: Lyrics): string => lyrics.sections.flatMap((section) => section.lines).join("\n");

export const wordsSummary = (lyrics: Lyrics): string => `The words of "${lyrics.title}" on the melody.`;

export const withTitle = (lyrics: Lyrics, title: string): Lyrics => ({ ...lyrics, title });

const withSections = (lyrics: Lyrics, sections: LyricsSection[]): Lyrics => ({ ...lyrics, sections });

export const withSectionName = (lyrics: Lyrics, section: number, name: string): Lyrics =>
  withSections(lyrics, lyrics.sections.map((each, place) => (place === section ? { ...each, name } : each)));

const plainName = (place: number): string => `Section ${place + 1}`;

export const withSectionAdded = (lyrics: Lyrics): Lyrics =>
  withSections(lyrics, [...lyrics.sections, { name: plainName(lyrics.sections.length), lines: [""] }]);

export const withSectionRemoved = (lyrics: Lyrics, section: number): Lyrics =>
  withSections(lyrics, lyrics.sections.filter((_, place) => place !== section));

export type Move = -1 | 1;

export function withSectionMoved(lyrics: Lyrics, section: number, by: Move): Lyrics {
  const to = section + by;
  if (to < 0 || to >= lyrics.sections.length) return lyrics;
  const sections = [...lyrics.sections];
  [sections[section], sections[to]] = [sections[to], sections[section]];
  return withSections(lyrics, sections);
}
