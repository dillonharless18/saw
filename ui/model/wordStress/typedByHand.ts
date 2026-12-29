import type { Refused } from "./splits";

export const LONGEST_LISTED_WORD = 48;
export const MOST_LISTED_SYLLABLES = 16;

export interface WordStressTyped {
  word: string;
  stresses: string;
}

const KEY = "a digit per syllable, 1 strong, 2 a bit hard, 0 weak";

export const STRESS_KEY = "A digit per syllable: 1 strong, 2 a bit hard, 0 weak.";

const wordAsKept = (typed: string): string => typed.trim().toLowerCase().replace(/[’‘]/g, "'");

function wordRefusal(word: string): string | null {
  if (word === "") return "type a word";
  if (/\s/u.test(word)) return `"${word}" is more than one word: type one word`;
  if ([...word].length > LONGEST_LISTED_WORD) return `"${word}" is longer than ${LONGEST_LISTED_WORD} letters, the longest word the list keeps`;
  if (!/^[\p{L}\p{N}']+$/u.test(word)) return `"${word}" has a character a word cannot have: use letters, digits and apostrophes`;
  return null;
}

export const isKeepableWord = (word: string): boolean => wordRefusal(word) === null;

function stressRefusal(stresses: string): string | null {
  if (stresses === "") return `type its stress: ${KEY}`;
  if (stresses.length > MOST_LISTED_SYLLABLES) return `"${stresses}" is more than ${MOST_LISTED_SYLLABLES} syllables, the most a word's stress has`;
  if (!/^[012]+$/.test(stresses)) return `"${stresses}" is not a stress: type ${KEY}`;
  return null;
}

export function stressTyped(typed: string): { stresses: string } | Refused {
  const stresses = typed.trim();
  const refused = stressRefusal(stresses);
  return refused === null ? { stresses } : { refused };
}

export function wordStressTyped(typedWord: string, typedStress: string): WordStressTyped | Refused {
  const word = wordAsKept(typedWord);
  const refused = wordRefusal(word);
  if (refused !== null) return { refused };
  const stress = stressTyped(typedStress);
  return "refused" in stress ? stress : { word, stresses: stress.stresses };
}

export const notChanged = (why: string): string => `Not changed: ${why}.`;
