import type { ProjectView } from "../../bridge";
import { NO_OVERRIDES, overridesListed } from "./overrides";
import { isOneOf } from "../toolRequests";
import { LANGUAGES, type Language, type Stress } from "./port";
import { NO_SYLLABLE_SPLITS, splitsListed } from "./splits";
import { NO_WORD_WAYS, waysListed } from "./ways";
import type { Sounds } from "./cmudict";
import { NO_PLACE_STRESSES } from "./places";
import type { PlaceListed } from "../stressPlaces";

export type WordMarks = Pick<ProjectView, "stressOverrides" | "syllableSplits" | "wordWays" | "placeStresses">;

export const NO_WORD_MARKS: WordMarks = { stressOverrides: NO_OVERRIDES, syllableSplits: NO_SYLLABLE_SPLITS, wordWays: NO_WORD_WAYS, placeStresses: NO_PLACE_STRESSES };

export interface WordMarked {
  language: string;
  word: string;
  stresses: readonly Stress[] | null;
  syllables: readonly string[] | null;
  way: Sounds | null;
  places: readonly PlaceListed[];
}

export interface WordNamed {
  language: string;
  word: string;
}

const entryKey = ({ language, word }: WordNamed) => `${language} ${word}`;

const byText = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

const inOrder = (a: WordMarked, b: WordMarked) => byText(a.language, b.language) || byText(a.word, b.word);

export function wordsMarked({ stressOverrides, syllableSplits, wordWays }: WordMarks, offered: readonly WordNamed[] = [], places: readonly PlaceListed[] = []): WordMarked[] {
  const marked = new Map<string, WordMarked>();
  const entry = (named: WordNamed) => marked.get(entryKey(named)) ?? { ...named, stresses: null, syllables: null, way: null, places: [] };
  const kept = (changed: WordMarked) => marked.set(entryKey(changed), changed);
  for (const { language, word, stresses } of overridesListed(stressOverrides)) kept({ ...entry({ language, word }), stresses });
  for (const { language, word, syllables } of splitsListed(syllableSplits)) kept({ ...entry({ language, word }), syllables });
  for (const { language, word, way } of waysListed(wordWays)) kept({ ...entry({ language, word }), way: way.sounds });
  for (const place of places) {
    const named = { language: place.mark.language, word: place.mark.word };
    kept({ ...entry(named), places: [...entry(named).places, place] });
  }
  for (const named of offered) kept(entry(named));
  return [...marked.values()].sort(inOrder);
}

const OFFERED_FIRST: Language = "en";

export function languageOffered(marked: readonly WordMarked[]): Language {
  const [only, ...others] = new Set(marked.map(({ language }) => language));
  return others.length === 0 && isOneOf(LANGUAGES, only) ? only : OFFERED_FIRST;
}
