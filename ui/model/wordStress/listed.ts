import type { SongStresses } from "../../bridge";
import { digitsAnswers } from "./entryInForce";
import type { Language, StressBatch } from "./port";

export const SHARED_LIST = "the word stress list";
export const SONGS_OWN = "the song's own stresses";

type DigitsByWord = Readonly<Record<string, string>>;

const NOTHING_LISTED: DigitsByWord = {};

export function digitsListed(name: string, read: (language: Language) => Promise<DigitsByWord>): StressBatch {
  return {
    name,
    async stressesOf(words, language) {
      const listed = await read(language).catch(() => NOTHING_LISTED);
      return digitsAnswers(name, "word lists", listed, words);
    },
  };
}

export const songsOwn = (songStresses: SongStresses): StressBatch => digitsListed(SONGS_OWN, async (language) => songStresses[language] ?? NOTHING_LISTED);
