import type { SongStresses } from "../../bridge";
import { keyFoundIn, stressesOfDigits, UNKNOWN, type Language, type StressBatch } from "./port";

export const SHARED_LIST = "the word stress list";
export const SONGS_OWN = "the song's own stresses";

type DigitsByWord = Readonly<Record<string, string>>;

const NOTHING_LISTED: DigitsByWord = {};

export function digitsListed(name: string, read: (language: Language) => Promise<DigitsByWord>): StressBatch {
  return {
    name,
    async stressesOf(words, language) {
      const listed = await read(language).catch(() => NOTHING_LISTED);
      return new Map(
        [...new Set(words)].map((word) => {
          const found = keyFoundIn(listed, word);
          return [word, found === undefined ? UNKNOWN : stressesOfDigits(name, listed[found])];
        }),
      );
    },
  };
}

export const songsOwn = (songStresses: SongStresses): StressBatch => digitsListed(SONGS_OWN, async (language) => songStresses[language] ?? NOTHING_LISTED);
