import type { Lyrics, LyricsCard, LyricsSection } from "../bridge";
import { jsonForContext } from "../quotedName";

export const sameLyrics = (a: Lyrics, b: Lyrics): boolean => JSON.stringify(a) === JSON.stringify(b);

export const cardOf = (id: number, made: number, claudes: Lyrics): LyricsCard => ({ id, made, claudes, yours: claudes, versions: [] });

export const WRITERS = ["claude", "user"] as const;

export type WrittenBy = (typeof WRITERS)[number];

export const sectionsHaveWords = (sections: readonly LyricsSection[]): boolean => sections.some((section) => section.lines.some((line) => !isBlank(line)));

export const hasWords = (lyrics: Lyrics): boolean => sectionsHaveWords(lyrics.sections);

export const usersCardOf = (id: number, made: number, words: Lyrics): LyricsCard => ({
  id,
  made,
  yours: words,
  versions: hasWords(words) ? [{ saved: made, lyrics: words }] : [],
});

export const isUsers = (card: LyricsCard): boolean => card.claudes === undefined;

export const nextCardId = (cards: readonly LyricsCard[], numberedAlready = 0): number =>
  cards.reduce((most, card) => Math.max(most, card.id), numberedAlready) + 1;

export const isEdited = ({ claudes, yours }: LyricsCard): boolean => claudes !== undefined && !sameLyrics(claudes, yours);

export const linesOf = (text: string): string[] => text.split("\n");

const isBlank = (line: string): boolean => line.trim() === "";

export const textOf = (lines: readonly string[]): string => lines.join("\n");

export const withSectionText = (lyrics: Lyrics, section: number, text: string): Lyrics => ({
  ...lyrics,
  sections: lyrics.sections.map((each, place) => (place === section ? { ...each, lines: linesOf(text) } : each)),
});

export const lyricsAsText = (lyrics: Lyrics): string =>
  [lyrics.title, ...lyrics.sections.map((section) => [`[${section.name}]`, ...section.lines].join("\n"))].join("\n\n");

const lastKept = (card: LyricsCard): Lyrics | undefined => card.versions.at(-1)?.lyrics ?? card.claudes;

export const withYours = (card: LyricsCard, yours: Lyrics): LyricsCard => ({ ...card, yours });

const isKept = (card: LyricsCard): boolean => {
  const kept = lastKept(card);
  return kept === undefined ? !hasWords(card.yours) : sameLyrics(card.yours, kept);
};

export function withVersionKept(card: LyricsCard, now: number): LyricsCard {
  if (isKept(card)) return card;
  return { ...card, versions: [...card.versions, { saved: now, lyrics: card.yours }] };
}

export const withVersionKeptThenEdit = (card: LyricsCard, yours: Lyrics, now: number): LyricsCard => withYours(withVersionKept(card, now), yours);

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

const claudesOriginal = ({ claudes, made }: LyricsCard): KeptVersion[] =>
  claudes ? [{ version: 0, name: CLAUDES_ORIGINAL, when: made, lyrics: claudes }] : [];

export const historyOf = (card: LyricsCard): KeptVersion[] => [
  ...claudesOriginal(card),
  ...card.versions.map((kept, place) => ({ version: place + 1, name: `Version ${place + 1}`, when: kept.saved, lyrics: kept.lyrics })),
];

export const LYRICS_CONTEXT_HEADING =
  "The project's lyrics cards, each by its number and as the user has it now, their edits included. " +
  "Where a card differs from what you proposed, the user's version here is the one to work from:";

export const HELP_WITH_THEIR_WORDS =
  "A card started by the user holds their own words: help with those rather than writing your own. Point at lines whose stresses fall wrong " +
  "(check_lyric_stress, once they are on notes), and for a line they ask about, offer_lines. Change no line they did not ask about. Asked outright to write lyrics, still write them.";

export function lyricsContext(cards: readonly LyricsCard[]): string {
  if (cards.length === 0) return "";
  const told = cards.map((card) => `Lyrics card ${card.id}${isUsers(card) ? ", started by the user" : ""}: ${jsonForContext(card.yours)}`);
  const help = cards.some(isUsers) ? [HELP_WITH_THEIR_WORDS] : [];
  return [LYRICS_CONTEXT_HEADING, ...told, ...help].join("\n");
}

const timeOf = (ms: number) => new Date(ms).toISOString();

export function lyricsListed(cards: readonly LyricsCard[], now: number): string {
  const listed = newestFirst(cards).map((card) => ({
    card: card.id,
    title: card.yours.title,
    started_by: isUsers(card) ? "the user" : "you",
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

const versionsHeld = (history: readonly KeptVersion[]): string =>
  history.length === 0 ? "It has no saved version yet." : `Its versions are ${history[0].version} to ${history.at(-1)!.version}.`;

type Found<T> = { request: T } | { refusal: string };

function keptVersion(cards: readonly LyricsCard[], { card, version }: LyricsRead): Found<{ found: LyricsCard; kept: KeptVersion }> {
  const found = cardNumbered(cards, card);
  if (!found) return { refusal: `INVALID_INPUT: there is no lyrics card ${card}. List the lyrics to see their numbers.` };
  const history = historyOf(found);
  const kept = history.find((each) => each.version === version);
  if (!kept) return { refusal: `INVALID_INPUT: lyrics card ${card} has no version ${version}. ${versionsHeld(history)}` };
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

export const plainName = (place: number): string => `Section ${place + 1}`;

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

export const UNTITLED_LYRICS = "Untitled";

export const NEW_LYRICS: Lyrics = { title: UNTITLED_LYRICS, sections: [{ name: plainName(0), lines: [""] }] };

export interface PastedPart {
  heading: string | null;
  lines: string[];
}

const SECTION_WORDS = "verse|chorus|pre-chorus|post-chorus|bridge|intro|outro|hook|refrain|interlude|breakdown|tag|coda|instrumental|solo";
const BRACKETED = /^\[([^[\]]*\S[^[\]]*)\]$/;
const SECTION_WORD = new RegExp(`^((?:${SECTION_WORDS})(?:\\s+(?:\\d+|[a-z]))?)\\s*:?$`, "i");

function headingOf(line: string): string | null {
  const trimmed = line.trim();
  const named = BRACKETED.exec(trimmed) ?? SECTION_WORD.exec(trimmed);
  return named ? named[1].trim() : null;
}


const linesWithAnyEnding = (text: string): string[] => text.split(/\r\n|\r|\n/);

function partsAtHeadings(lines: readonly string[]): PastedPart[] {
  const parts: PastedPart[] = [{ heading: null, lines: [] }];
  for (const line of lines) {
    const heading = headingOf(line);
    if (heading !== null) parts.push({ heading, lines: [] });
    else if (!isBlank(line)) parts[parts.length - 1].lines.push(line);
  }
  return parts[0].lines.length === 0 ? parts.slice(1) : parts;
}

function partsAtBlankLines(lines: readonly string[]): PastedPart[] {
  const parts: PastedPart[] = [{ heading: null, lines: [] }];
  for (const line of lines) {
    if (!isBlank(line)) parts[parts.length - 1].lines.push(line);
    else if (parts[parts.length - 1].lines.length > 0) parts.push({ heading: null, lines: [] });
  }
  return parts.filter((part) => part.lines.length > 0);
}

export function pastedParts(text: string): PastedPart[] {
  const lines = linesWithAnyEnding(text);
  return lines.some((line) => headingOf(line) !== null) ? partsAtHeadings(lines) : partsAtBlankLines(lines);
}

const hasShape = (parts: readonly PastedPart[]): boolean => parts.length > 1 || parts.some((part) => part.heading !== null);

const orOneEmptyLine = (lines: string[]): string[] => (lines.length === 0 ? [""] : lines);

function glued(first: readonly string[], then: readonly string[]): string[] {
  if (first.length === 0) return [...then];
  if (then.length === 0) return [...first];
  return [...first.slice(0, -1), `${first.at(-1)}${then[0]}`, ...then.slice(1)];
}

interface Placed {
  name: string | null;
  lines: string[];
}

function placedParts(into: LyricsSection, before: readonly string[], parts: readonly PastedPart[]): Placed[] {
  const [first, ...rest] = parts.map((part) => ({ name: part.heading, lines: part.lines }));
  if (first.name === null) return [{ name: into.name, lines: glued(before, first.lines) }, ...rest];
  if (before.every(isBlank)) return [first, ...rest];
  return [{ name: into.name, lines: before.filter((line, at) => at < before.length - 1 || !isBlank(line)) }, first, ...rest];
}

export function withPaste(lyrics: Lyrics, section: number, start: number, end: number, text: string): Lyrics | null {
  const parts = pastedParts(text);
  if (!hasShape(parts)) return null;
  const into = lyrics.sections[section];
  const typed = textOf(into.lines);
  const placed = placedParts(into, linesOf(typed.slice(0, start)), parts);
  const last = placed.length - 1;
  const pasted = placed.map((part, at) => ({
    name: part.name ?? plainName(section + at),
    lines: orOneEmptyLine(at === last ? glued(part.lines, linesOf(typed.slice(end))) : part.lines),
  }));
  return withSections(lyrics, [...lyrics.sections.slice(0, section), ...pasted, ...lyrics.sections.slice(section + 1)]);
}

export const isUntouchedNew = (card: LyricsCard): boolean => isUsers(card) && card.versions.length === 0 && sameLyrics(card.yours, NEW_LYRICS);

export const withoutUntouchedNew = (cards: readonly LyricsCard[]): LyricsCard[] => cards.filter((card) => !isUntouchedNew(card));

export function sectionLabels(lyrics: Lyrics): string[] {
  const named = lyrics.sections.map((section, place) => section.name.trim() || plainName(place));
  return named.map((name, place) => (named.indexOf(name) === named.lastIndexOf(name) ? name : `${name}, ${plainName(place)}`));
}
