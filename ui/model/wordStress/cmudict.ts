import { known, UNKNOWN, type Stress, type StressSource } from "./port";

export const CMUDICT = "CMUdict";

export const ENGLISH_WEAK_WORDS: ReadonlySet<string> = new Set(
  (
    "a an the and but or nor so as if than that of to in on at by for from with up " +
    "is am are was were be been has have had do does did can will shall may must " +
    "my your his her its our their me him us them it"
  ).split(" "),
);

const STRESS_DIGITS: Readonly<Record<string, Stress>> = { "0": "unstressed", "1": "primary", "2": "secondary" };

function entryOf(line: string): [string, Stress[]] | null {
  const [said] = line.split("#");
  const [word, ...phones] = said.trim().split(/\s+/);
  if (!word || word.includes("(") || phones.length === 0) return null;
  const stresses = phones.flatMap((phone) => {
    const stress = STRESS_DIGITS[phone.at(-1) ?? ""];
    return stress ? [stress] : [];
  });
  return stresses.length > 0 ? [word, stresses] : null;
}

export function cmudictEntries(text: string): ReadonlyMap<string, readonly Stress[]> {
  const entries = new Map<string, readonly Stress[]>();
  for (const line of text.split("\n")) {
    const entry = entryOf(line);
    if (entry && !entries.has(entry[0])) entries.set(...entry);
  }
  return entries;
}

const asSung = (word: string, stresses: readonly Stress[]): readonly Stress[] =>
  stresses.length === 1 && ENGLISH_WEAK_WORDS.has(word) ? ["unstressed"] : stresses;

export function cmudictSource(entries: () => Promise<ReadonlyMap<string, readonly Stress[]>>): StressSource {
  return {
    name: CMUDICT,
    async stressOf(word, language) {
      if (language !== "en") return UNKNOWN;
      const stresses = (await entries()).get(word);
      return stresses ? known(CMUDICT, asSung(word, stresses)) : UNKNOWN;
    },
  };
}
