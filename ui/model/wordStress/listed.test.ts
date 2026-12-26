import { describe, expect, it } from "vitest";

import { beneathYourMarks, yourMarksThen } from "../stressMarks";
import { digitsListed, SHARED_LIST, SONGS_OWN, songsOwn } from "./listed";
import { NO_WORD_MARKS } from "./wordsMarked";
import { YOUR_MARK } from "./overrides";
import { stressDigits, UNKNOWN, type StressAnswer, type StressBatch } from "./port";

const DICTIONARY = "the dictionary";

const dictionaryKnowing = (digitsByWord: Record<string, string>): StressBatch => digitsListed(DICTIONARY, async () => digitsByWord);

const shown = (answer: StressAnswer | undefined) => (answer === undefined || answer === UNKNOWN ? "unknown" : `${answer.source}: ${stressDigits(answer.stresses)}`);

async function judged(batch: StressBatch, words: readonly string[]) {
  const answers = await batch.stressesOf(words, "en");
  return Object.fromEntries(words.map((word) => [word, shown(answers.get(word))]));
}

describe("the order a lyric check trusts", () => {
  const sharedList = digitsListed(SHARED_LIST, async () => ({ hello: "01", gonna: "10", glimmer: "10" }));
  const dictionary = dictionaryKnowing({ hello: "10", sky: "1", tomorrow: "010" });
  const songStresses = songsOwn({ en: { gonna: "01", tomorrow: "100", vamo: "10" } });

  it("is your marks, then the word stress list, then the dictionaries, then the song's own stresses", async () => {
    const marks = { ...NO_WORD_MARKS, stressOverrides: { en: { glimmer: "01" } } };

    expect(await judged(yourMarksThen(marks, beneathYourMarks(sharedList, dictionary, songStresses)), ["glimmer", "hello", "gonna", "sky", "tomorrow", "vamo", "never"])).toEqual({
      glimmer: `${YOUR_MARK}: 01`,
      hello: `${SHARED_LIST}: 01`,
      gonna: `${SHARED_LIST}: 10`,
      sky: `${DICTIONARY}: 1`,
      tomorrow: `${DICTIONARY}: 010`,
      vamo: `${SONGS_OWN}: 10`,
      never: "unknown",
    });
  });

  it("answers a word clipped with an apostrophe from what was taught under it, else under the bare word", async () => {
    const taught = songsOwn({ en: { comin: "10", "'em": "0", em: "1" } });
    expect(await judged(taught, ["comin'", "'em"])).toEqual({ "comin'": `${SONGS_OWN}: 10`, "'em": `${SONGS_OWN}: 0` });
  });

  it("goes on without the word stress list when it cannot be read", async () => {
    const unread = digitsListed(SHARED_LIST, () => Promise.reject(new Error("the file is damaged")));

    expect(await judged(yourMarksThen(NO_WORD_MARKS, beneathYourMarks(unread, dictionary, songStresses)), ["hello", "gonna"])).toEqual({
      hello: `${DICTIONARY}: 10`,
      gonna: `${SONGS_OWN}: 01`,
    });
  });

  it("finds a song's own stresses only in their language", async () => {
    const answers = await songsOwn({ es: { vamo: "10" } }).stressesOf(["vamo"], "en");

    expect(answers.get("vamo")).toBe(UNKNOWN);
  });
});
