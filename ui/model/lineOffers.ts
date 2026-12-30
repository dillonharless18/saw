import type { Lyrics, LyricsCard, ProjectView, TrackId } from "../bridge";
import { cardNumbered, plainName, withVersionKeptThenEdit } from "./lyrics";
import { barOf, keysOfText, lyricStressCheck, runsSpelling, sungSyllables, type Meter, type SungSyllable, type SungWord } from "./lyricStress";
import { meterOf } from "./lyricStressRun";
import { invalidInput, isOneOf, type Checked } from "./toolRequests";
import { plural } from "./toldWords";
import { placesOn } from "./wordStress/places";
import { isKnown, LANGUAGES, type Language, type StressAnswers, type StressBatch } from "./wordStress/port";
import { splitOf, splitsIn, type Splits } from "./wordStress/splits";

const FEWEST_LINES_OFFERED = 2;
const MOST_LINES_OFFERED = 3;

export interface LineAt {
  card: number;
  section: number;
  line: number;
}

interface LineNamed extends LineAt {
  sectionName: string;
  was: string;
}

export interface LineOffersAsked extends LineNamed {
  lines: string[];
  language: Language;
}

export type VerdictKind = "fits" | "fallsWrong" | "doesNotFit" | "notChecked";

export interface LineVerdict {
  readonly kind: VerdictKind;
  readonly told: string;
}

interface OfferedLine {
  words: string;
  verdict: LineVerdict;
}

export interface LineOffer extends LineNamed {
  offered: OfferedLine[];
}

export type UseLine = (offer: LineOffer, words: string) => void;

const isBlank = (text: string) => text.trim() === "";

const isWholeNumber = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value);

function linesRefusal(lines: readonly string[], was: string): string | null {
  if (lines.length < FEWEST_LINES_OFFERED || lines.length > MOST_LINES_OFFERED) return `lines must hold ${FEWEST_LINES_OFFERED} or ${MOST_LINES_OFFERED} other lines.`;
  if (lines.some(isBlank)) return "every one of lines must have words.";
  if (lines.some((line) => /[\r\n]/.test(line))) return "each of lines must be one sung line, with no line break.";
  if (lines.some((line) => line.trim() === was.trim())) return "lines must differ from the line as it is now.";
  if (new Set(lines.map((line) => line.trim())).size < lines.length) return "lines must differ from each other.";
  return null;
}

export function lineOffersAsked(input: unknown, cards: readonly LyricsCard[]): Checked<LineOffersAsked> {
  const { card, section, line, lines, language } = (input ?? {}) as Record<string, unknown>;
  if (!isWholeNumber(card) || !isWholeNumber(section) || !isWholeNumber(line)) return invalidInput("card, section and line must be whole numbers.");
  const found = cardNumbered(cards, card);
  if (!found) return invalidInput(`there is no lyrics card ${card}. List the lyrics to see their numbers.`);
  const sectionFound = found.yours.sections[section - 1];
  if (!sectionFound) return invalidInput(`lyrics card ${card} has sections 1 to ${found.yours.sections.length}, counted from 1.`);
  const was = sectionFound.lines[line - 1];
  if (was === undefined) return invalidInput(`section ${section} of lyrics card ${card} has lines 1 to ${sectionFound.lines.length}, counted from 1.`);
  if (isBlank(was)) return invalidInput(`line ${line} of section ${section} is blank: offer lines for a line with words.`);
  if (!Array.isArray(lines) || !lines.every((each): each is string => typeof each === "string")) return invalidInput("lines must be a list of sung lines.");
  const refusal = linesRefusal(lines, was);
  if (refusal) return invalidInput(refusal);
  if (!isOneOf(LANGUAGES, language)) return invalidInput(`language must be one of: ${LANGUAGES.join(", ")}.`);
  return { request: { card, section: section - 1, line: line - 1, sectionName: sectionFound.name, was, lines: lines.map((each) => each.trim()), language } };
}

const lineNow = (lyrics: Lyrics, { section, line }: Pick<LineAt, "section" | "line">): string | undefined => lyrics.sections[section]?.lines[line];

interface SungPlace {
  trackId: TrackId;
  trackName: string;
  words: SungWord[];
}

export function placesSung(project: ProjectView, line: string): SungPlace[] {
  return project.tracks.flatMap((track) => {
    const syllables = sungSyllables(project.notes.filter((note) => note.trackId === track.id));
    return runsSpelling(syllables, line).map((words) => ({ trackId: track.id, trackName: track.name, words }));
  });
}

const slotsOf = (place: SungPlace): SungSyllable[] => place.words.flatMap((word) => word.syllables);

const syllablesIn = (key: string, answers: StressAnswers, splits: Splits): number | null => {
  const split = splitOf(splits, key);
  if (split) return split.length;
  const answer = answers.get(key);
  return isKnown(answer) ? answer.stresses.length : null;
};

function laidOn(slots: readonly SungSyllable[], keys: readonly string[], counts: readonly number[]): SungWord[] {
  let at = 0;
  return keys.map((key, place) => {
    const syllables = slots.slice(at, at + counts[place]).map((slot) => ({ ...slot, text: key, shared: false }));
    at += counts[place];
    return { key, syllables };
  });
}

const whereTold = (place: SungPlace, meter: Meter): string => `${place.trackName}, bar ${barOf(slotsOf(place)[0].startTick, meter)}`;

interface Judging {
  answers: StressAnswers;
  splits: Splits;
  meter: Meter;
  language: Language;
  marks: ProjectView["placeStresses"];
}

function judgedAt(place: SungPlace, keys: readonly string[], counts: readonly number[], judging: Judging): LineVerdict {
  const slots = slotsOf(place);
  const total = counts.reduce((sum, count) => sum + count, 0);
  const where = whereTold(place, judging.meter);
  if (total !== slots.length)
    return { kind: "doesNotFit", told: `${plural(total, "syllable")}, but the line is sung on ${plural(slots.length, "syllable")} of notes (${where})` };
  const { answers, splits, meter } = judging;
  const places = placesOn(judging.marks, place.trackId, judging.language);
  const check = lyricStressCheck({ trackId: place.trackId, words: laidOn(slots, keys, counts), answers, splits, places, meter });
  const found = check.findings[0];
  if (found) return { kind: "fallsWrong", told: `"${found.about}" on ${place.trackName}, bar ${found.bar} beat ${found.beat}: ${found.why}` };
  const unjudged = [...check.unknown, ...check.notLinedUp, ...check.splitNotSung];
  if (unjudged.length > 0) return { kind: "notChecked", told: `SAW could not judge ${unjudged.join(", ")}` };
  return { kind: "fits", told: `its stresses fall right where the line is sung (${where})` };
}

const WORST_FIRST: readonly VerdictKind[] = ["fallsWrong", "doesNotFit", "notChecked", "fits"];

const NOT_ON_NOTES: LineVerdict = { kind: "notChecked", told: "the line is not sung on any notes yet, so there is nothing to check its stresses against" };

function lineJudged(words: string, places: readonly SungPlace[], judging: Judging): LineVerdict {
  if (places.length === 0) return NOT_ON_NOTES;
  const keys = keysOfText(words);
  const counts = keys.map((key) => syllablesIn(key, judging.answers, judging.splits));
  if (!counts.every((count): count is number => count !== null)) {
    const unknown = keys.filter((_, place) => counts[place] === null);
    return { kind: "notChecked", told: `SAW does not know how to say ${unknown.map((key) => `"${key}"`).join(", ")}` };
  }
  const verdicts = places.map((place) => judgedAt(place, keys, counts, judging));
  return [...verdicts].sort((a, b) => WORST_FIRST.indexOf(a.kind) - WORST_FIRST.indexOf(b.kind))[0];
}

export async function lineOffered(project: ProjectView, asked: LineOffersAsked, source: StressBatch): Promise<LineOffer> {
  const places = placesSung(project, asked.was);
  const keys = [...new Set(asked.lines.flatMap(keysOfText))];
  const answers = places.length === 0 ? new Map() : await source.stressesOf(keys, asked.language);
  const judging: Judging = { answers, splits: splitsIn(project.syllableSplits, asked.language), meter: meterOf(project), language: asked.language, marks: project.placeStresses };
  const { card, section, line, sectionName, was } = asked;
  return {
    card,
    section,
    line,
    sectionName,
    was,
    offered: asked.lines.map((words) => ({ words, verdict: lineJudged(words, places, judging) })),
  };
}

export const sectionNamed = ({ section, sectionName }: LineNamed): string => sectionName.trim() || plainName(section);

const lineNamed = (offer: LineOffer) => `line ${offer.line + 1} of ${sectionNamed(offer)} on lyrics card ${offer.card}`;

const VERDICT_WORDS: Record<VerdictKind, string> = {
  fits: "fits",
  fallsWrong: "stress falls wrong",
  doesNotFit: "does not fit the notes",
  notChecked: "not checked",
};

const offeredTold = ({ words, verdict }: OfferedLine) => `"${words}": ${VERDICT_WORDS[verdict.kind]}, ${verdict.told}`;

export const lineOfferTold = (offer: LineOffer): string =>
  [
    `Shown to the user as buttons under ${lineNamed(offer)} ("${offer.was}"); a click puts one in place of that line and keeps the old words in the card's versions. SAW's stress check:`,
    ...offer.offered.map(offeredTold),
    "Don't repeat the lines in your reply, and never call one that failed or was not checked a fit.",
  ].join("\n");

export const lineOfferSaved = (offer: LineOffer): string =>
  `Offered other lines for ${lineNamed(offer)} ("${offer.was}"): ${offer.offered.map(({ words, verdict }) => `"${words}" (${VERDICT_WORDS[verdict.kind]})`).join(", ")}`;

const withLine = (lyrics: Lyrics, { section, line }: Pick<LineAt, "section" | "line">, words: string): Lyrics => ({
  ...lyrics,
  sections: lyrics.sections.map((each, place) => (place === section ? { ...each, lines: each.lines.map((old, at) => (at === line ? words : old)) } : each)),
});

export type OfferStanding = { readonly kind: "open" } | { readonly kind: "inCard"; readonly words: string } | { readonly kind: "changed" };

export function offerStanding(card: LyricsCard | undefined, offer: LineOffer): OfferStanding {
  const now = card && lineNow(card.yours, offer);
  if (now === offer.was) return { kind: "open" };
  const taken = offer.offered.find(({ words }) => words === now);
  return taken ? { kind: "inCard", words: taken.words } : { kind: "changed" };
}

export function withLineUsed(card: LyricsCard, offer: LineOffer, words: string, now: number): LyricsCard {
  const standing = offerStanding(card, offer);
  if (standing.kind === "changed" || (standing.kind === "inCard" && standing.words === words)) return card;
  if (!offer.offered.some((each) => each.words === words)) return card;
  return withVersionKeptThenEdit(card, withLine(card.yours, offer, words), now);
}
