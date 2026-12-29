import type { ProjectView } from "../../bridge";
import { markInForce, NO_OVERRIDES, overridesListed } from "./overrides";
import { isOneOf } from "../toolRequests";
import { inTextOrder } from "./inWordOrder";
import { LANGUAGES, type Language, type Stress } from "./port";
import { NO_SYLLABLE_SPLITS, splitInForce, splitsListed } from "./splits";
import { chosenSounds, NO_WORD_WAYS, waysListed } from "./ways";
import { wayOf, type Sounds } from "./cmudict";
import { NO_PLACE_STRESSES } from "./places";
import type { PlaceListed } from "./places";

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

const inOrder = (a: WordMarked, b: WordMarked) => inTextOrder(a.language, b.language) || inTextOrder(a.word, b.word);

const wayInForce = (ways: WordMarks["wordWays"], { language, word }: WordNamed): Sounds | null => {
  const sounds = chosenSounds(ways, language, word);
  return sounds !== null && wayOf(word, sounds) ? sounds : null;
};

export function wordsMarked({ stressOverrides, syllableSplits, wordWays }: WordMarks, offered: readonly WordNamed[] = [], places: readonly PlaceListed[] = []): WordMarked[] {
  const marked = new Map<string, WordMarked>();
  const entry = (named: WordNamed) =>
    marked.get(entryKey(named)) ?? {
      ...named,
      stresses: markInForce(stressOverrides, named.language, named.word),
      syllables: splitInForce(syllableSplits, named.language, named.word),
      way: wayInForce(wordWays, named),
      places: [],
    };
  const kept = (changed: WordMarked) => marked.set(entryKey(changed), changed);
  for (const { language, word } of overridesListed(stressOverrides)) kept(entry({ language, word }));
  for (const { language, word } of splitsListed(syllableSplits)) kept(entry({ language, word }));
  for (const { language, word } of waysListed(wordWays)) kept(entry({ language, word }));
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
