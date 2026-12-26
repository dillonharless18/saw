import { known, UNKNOWN, withoutEndApostrophes, type Stress, type StressSource } from "./port";

export const SPANISH_RULES = "Spanish spelling rules";

export const SPANISH_WEAK_WORDS: ReadonlySet<string> = new Set(
  "el la lo los las un de del al a en con por sin y o u e ni que se me te le les nos os mi mis tu tus su sus si tan".split(" "),
);

const ACCENTED = "áéíóú";
const OPEN = "aeoáéó";
const VOWELS = "aeiouáéíóúü";
const SPANISH_LETTERS = /^[a-zñáéíóúü]+$/;

const isVowelAt = (word: string, at: number): boolean => {
  const letter = word[at];
  if (letter === "u" && "qg".includes(word[at - 1] ?? "") && "ei".includes(word[at + 1] ?? "")) return false;
  if (letter === "y") return !VOWELS.includes(word[at + 1] ?? "-") && (at > 0 || word.length === 1);
  return VOWELS.includes(letter);
};

const isOpenOrAccented = (letter: string) => OPEN.includes(letter) || ACCENTED.includes(letter);

const isHiatus = (nucleus: string, letter: string) => isOpenOrAccented(nucleus.at(-1) ?? "") && isOpenOrAccented(letter);

export function spanishNuclei(word: string): string[] {
  const nuclei: string[] = [];
  let afterAVowel = false;
  for (let at = 0; at < word.length; at++) {
    const isVowel = isVowelAt(word, at);
    if (isVowel && afterAVowel && !isHiatus(nuclei[nuclei.length - 1], word[at])) nuclei[nuclei.length - 1] += word[at];
    else if (isVowel) nuclei.push(word[at]);
    afterAVowel = isVowel;
  }
  return nuclei;
}

function stressedNucleus(word: string, nuclei: readonly string[]): number {
  const accented = nuclei.findIndex((nucleus) => [...nucleus].some((letter) => ACCENTED.includes(letter)));
  if (accented >= 0) return accented;
  const endsSoft = "aeiouns".includes(word.at(-1) ?? "");
  return endsSoft ? Math.max(nuclei.length - 2, 0) : nuclei.length - 1;
}

export function spanishStresses(word: string): Stress[] | null {
  if (!SPANISH_LETTERS.test(word)) return null;
  const nuclei = spanishNuclei(word);
  if (nuclei.length === 0) return null;
  if (nuclei.length === 1 && SPANISH_WEAK_WORDS.has(word)) return ["unstressed"];
  const stressed = stressedNucleus(word, nuclei);
  return nuclei.map((_, place) => (place === stressed ? "primary" : "unstressed"));
}

export const spanishRules: StressSource = {
  name: SPANISH_RULES,
  async stressOf(word, language) {
    const stresses = language === "es" ? spanishStresses(withoutEndApostrophes(word)) : null;
    return stresses ? known(SPANISH_RULES, stresses) : UNKNOWN;
  },
};
