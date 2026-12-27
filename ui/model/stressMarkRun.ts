import { invalidInput, isOneOf, type Checked } from "./toolRequests";
import { overridesListed } from "./wordStress/overrides";
import { isStressDigits, keyInForce, LANGUAGES, oneWordKey, stressDigits, withoutEndApostrophes, type Language } from "./wordStress/port";
import { splitShown, splitsListed, splitTyped } from "./wordStress/splits";
import type { WordMarks } from "./wordStress/wordsMarked";
import type { Sounds, Way } from "./wordStress/cmudict";
import { chosenSounds, waysListed, waysNumbered } from "./wordStress/ways";
import { wayOf } from "./wordStress/cmudict";
import { plural } from "./toldWords";
import type { PlaceListed } from "./wordStress/places";

export const MARK_ACTIONS = ["list", "set", "clear", "split", "from_notes", "way"] as const;

export type MarkAsked =
  | { action: "list" }
  | MarkSetAsked
  | { action: "split" | "from_notes"; language: Language; word: string; syllables: string }
  | WayAsked;

export interface MarkSetAsked {
  action: "set" | "clear";
  language: Language;
  word: string;
  stresses: string;
  place: string;
}

export const WHOLE_SONG = "";

export interface WayAsked {
  action: "way";
  language: Language;
  word: string;
  way: number | null;
}

const LISTS_THE_WAYS = "";
const FORGETS_THE_WAY = 0;

export function markAsked(input: unknown): Checked<MarkAsked> {
  const { action, language, word, stresses, syllables, way, place } = (input ?? {}) as Record<string, unknown>;
  if (!isOneOf(MARK_ACTIONS, action)) return invalidInput(`action must be one of: ${MARK_ACTIONS.join(", ")}.`);
  if (action === "list") return { request: { action } };
  if (!isOneOf(LANGUAGES, language)) return invalidInput(`language must be one of: ${LANGUAGES.join(", ")}.`);
  const key = oneWordKey(word);
  if (key === null) return invalidInput("word must be one word, as it is written.");
  if (action === "set" || action === "clear") {
    if (typeof place !== "string") return invalidInput('place must be "" for the whole song, or where the word starts, as "bar 3 beat 1 on <track>".');
    return action === "clear" ? { request: { action, language, word: key, stresses: "", place } } : setAsked(language, key, stresses, place);
  }
  if (place !== undefined && place !== WHOLE_SONG) return invalidInput(`place must be "" with ${action}: only set and clear mark one place.`);
  switch (action) {
    case "from_notes":
      return { request: { action, language, word: withoutEndApostrophes(key), syllables: "" } };
    case "split":
      return splitAsked(language, withoutEndApostrophes(key), syllables);
    case "way":
      return wayAsked(language, key, way);
  }
}

function wayAsked(language: Language, word: string, way: unknown): Checked<MarkAsked> {
  if (way === LISTS_THE_WAYS) return { request: { action: "way", language, word, way: null } };
  if (typeof way !== "string" || !/^\d{1,2}$/.test(way))
    return invalidInput('way must be "" to list the word\'s ways, a way\'s number from that list to choose it, or "0" to forget the choice.');
  return { request: { action: "way", language, word, way: Number(way) } };
}

export function onTheEntryInForce(asked: MarkAsked, marks: Pick<WordMarks, "stressOverrides" | "wordWays">): MarkAsked {
  if ((asked.action === "clear" || asked.action === "set") && asked.place === WHOLE_SONG) return { ...asked, word: keyInForce(marks.stressOverrides[asked.language], asked.word) };
  if (asked.action === "way" && asked.way === FORGETS_THE_WAY) return { ...asked, word: keyInForce(marks.wordWays[asked.language], asked.word) };
  return asked;
}

export function wayChosen({ word, way }: WayAsked, ways: readonly Way[]): Checked<Sounds> {
  if (way === FORGETS_THE_WAY) return { request: "" };
  if (ways.length < 2) return { refusal: `SAW knows one way to say "${word}", so there is none to choose.` };
  const chosen = way === null ? undefined : ways[way - 1];
  return chosen ? { request: chosen.sounds } : invalidInput(`way must be "0" to forget the choice, or 1 to ${ways.length} for "${word}".`);
}

export function waysTold({ language, word }: WayAsked, ways: readonly Way[], chosen: Sounds | null): string {
  if (ways.length < 2) return `SAW knows ${ways.length === 0 ? "no way" : "one way"} to say "${word}" (${language}), so there is none to choose.`;
  const at = ways.findIndex((way) => way.sounds === chosen);
  const which = at < 0 ? "none chosen, so checks judge it by 1" : `the user chose ${at + 1}`;
  return `"${word}" (${language}) is said ${waysNumbered(ways)}; ${which}.`;
}

function splitAsked(language: Language, word: string, syllables: unknown): Checked<MarkAsked> {
  const split = splitTyped(word, typeof syllables === "string" ? syllables : "");
  if ("refused" in split) return invalidInput(`syllables must be ${split.refused}`);
  return { request: { action: "split", language, word, syllables: split.syllables } };
}

function setAsked(language: Language, word: string, stresses: unknown, place: string): Checked<MarkAsked> {
  if (!isStressDigits(stresses))
    return invalidInput("stresses must be one digit per syllable as sung: 1 for the stressed syllable, 2 for a bit hard (a secondary stress), 0 for a weak one.");
  return { request: { action: "set", language, word, stresses, place } };
}

const syllablesWorded = (digits: string) => {
  const strong = digits.indexOf("1");
  const count = plural(digits.length, "syllable");
  return strong < 0 ? `${count}, none stressed` : `${count}, stressed on the ${ordinal(strong + 1)}`;
};

const ORDINAL_SUFFIXES: Readonly<Record<number, string>> = { 1: "st", 2: "nd", 3: "rd" };

const endsInElevenToThirteen = (n: number) => n % 100 >= 11 && n % 100 <= 13;

const ordinal = (n: number) => `${n}${endsInElevenToThirteen(n) ? "th" : (ORDINAL_SUFFIXES[n % 10] ?? "th")}`;

const waysChosenLines = (wordWays: WordMarks["wordWays"]) => {
  const chosen = waysListed(wordWays).map(({ language, word, way }) => `${language} "${word}": ${way.spelled}`);
  return chosen.length === 0 ? [] : [`Ways the user chose a word is said, which checks judge it by:\n${chosen.join("\n")}`];
};

const placesLines = (places: readonly PlaceListed[]) => {
  const marked = places.map(({ mark, where, sungNow }) => `${mark.language} "${mark.word}" at ${where}: ${mark.stresses}${sungNow === null ? "" : ` (not in use: "${sungNow}" is sung there now)`}`);
  return marked.length === 0 ? [] : [`The user's marks at one place, which win there over the word's mark:\n${marked.join("\n")}`];
};

export function marksTold({ stressOverrides, syllableSplits, wordWays }: WordMarks, places: readonly PlaceListed[] = []): string {
  const marks = overridesListed(stressOverrides).map(({ language, word, stresses }) => `${language} "${word}": ${stressDigits(stresses)} (${syllablesWorded(stressDigits(stresses))})`);
  const typed = splitsListed(syllableSplits).map(({ language, word, syllables }) => `${language} "${word}": ${splitShown(syllables)}`);
  const marksLine = marks.length === 0 ? "The user has marked no word's stress in this project." : `The user's stress marks in this project:\n${marks.join("\n")}`;
  const splitsLine =
    typed.length === 0
      ? "Every word's syllables come from the notes it is sung on."
      : `Words whose syllables the user typed, used in place of the notes they are sung on:\n${typed.join("\n")}`;
  return [marksLine, ...placesLines(places), splitsLine, ...waysChosenLines(wordWays)].join("\n");
}

function wayDoneTold({ language, word }: WayAsked, marks: WordMarks): string {
  const sounds = chosenSounds(marks.wordWays, language, word);
  const way = sounds === null ? null : wayOf(word, sounds);
  return way ? `"${word}" (${language}) is said ${way.spelled} now, and checks judge it that way.` : `"${word}" (${language}) has no way chosen now; checks judge it by the dictionary's first.`;
}

function placeDoneTold({ action, language, word, stresses, place }: MarkSetAsked): string {
  if (action === "clear") return `"${word}" (${language}) has no mark of its own at ${place} now; the word's mark or the dictionaries judge it there.`;
  return `Marked "${word}" (${language}) as ${stresses} at ${place} only: ${syllablesWorded(stresses)}. Elsewhere the word keeps its mark.`;
}

function doneTold(asked: Exclude<MarkAsked, { action: "list" }>, marks: WordMarks): string {
  if ((asked.action === "set" || asked.action === "clear") && asked.place !== WHOLE_SONG) return placeDoneTold(asked);
  switch (asked.action) {
    case "way":
      return wayDoneTold(asked, marks);
    case "set":
      return `Marked "${asked.word}" (${asked.language}) as ${asked.stresses}: ${syllablesWorded(asked.stresses)}.`;
    case "clear":
      return `"${asked.word}" (${asked.language}) has no mark now; the dictionaries judge it.`;
    case "split":
      return `"${asked.word}" (${asked.language}) has the syllables ${asked.syllables} now, in place of the notes it is sung on; a check says so where they don't match.`;
    case "from_notes":
      return `"${asked.word}" (${asked.language}) takes its syllables from the notes it is sung on now.`;
  }
}

export function markDoneTold(asked: MarkAsked, marks: WordMarks, places: readonly PlaceListed[] = []): string {
  if (asked.action === "list") return marksTold(marks, places);
  return `${doneTold(asked, marks)} The marks and mismatches of checks already run follow it in the piano roll.\n${marksTold(marks, places)}`;
}
