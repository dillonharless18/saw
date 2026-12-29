import { soundsSpelled, stressesOfSounds } from "./arpabet";
import { entryInForce } from "./entryInForce";
import { known, UNKNOWN, type Language, type Stress, type StressSource, type Way } from "./port";

export const CMUDICT = "CMUdict";

export const ENGLISH_WEAK_WORDS: ReadonlySet<string> = new Set(
  (
    "a an the and but or nor as if than of to in on at by for from with " +
    "is am are was were be been " +
    "my your his her its our their"
  ).split(" "),
);

export type Sounds = string;

export type { Way };

const ANOTHER_WAY = /\(\d+\)$/;

function entryOf(line: string): [string, Sounds] | null {
  const [said] = line.split("#");
  const [written, ...phones] = said.trim().split(/\s+/);
  const sounds = phones.join(" ");
  if (!written || stressesOfSounds(sounds) === null) return null;
  return [written.replace(ANOTHER_WAY, ""), sounds];
}

export function cmudictEntries(text: string): ReadonlyMap<string, readonly Sounds[]> {
  const entries = new Map<string, Sounds[]>();
  for (const line of text.split("\n")) {
    const entry = entryOf(line);
    if (!entry) continue;
    const [word, sounds] = entry;
    const ways = entries.get(word);
    if (ways) ways.push(sounds);
    else entries.set(word, [sounds]);
  }
  return entries;
}

export const asSung = (word: string, stresses: readonly Stress[]): readonly Stress[] =>
  stresses.length === 1 && ENGLISH_WEAK_WORDS.has(word) ? ["unstressed"] : stresses;

export function wayOf(word: string, sounds: Sounds): Way | null {
  const stresses = stressesOfSounds(sounds);
  if (stresses === null) return null;
  const sung = asSung(word, stresses);
  return { sounds, stresses: sung, spelled: soundsSpelled(sounds, sung) };
}

const sameWay = (a: Way, b: Way) => a.spelled === b.spelled && a.stresses.join() === b.stresses.join();

export function waysOf(word: string, written: readonly Sounds[]): Way[] {
  const ways: Way[] = [];
  for (const sounds of written) {
    const way = wayOf(word, sounds);
    if (way && !ways.some((kept) => sameWay(kept, way))) ways.push(way);
  }
  return ways;
}

function writtenWays(entries: ReadonlyMap<string, readonly Sounds[]>, word: string): readonly Sounds[] {
  const found = entryInForce("dictionary", (key) => entries.has(key), word);
  return found === undefined ? [] : (entries.get(found) ?? []);
}

export type WaysOf = (word: string, language: Language) => Promise<readonly Way[]>;

export type CmudictEntries = () => Promise<ReadonlyMap<string, readonly Sounds[]>>;

export const cmudictWays =
  (entries: CmudictEntries): WaysOf =>
  async (word, language) =>
    language === "en" ? waysOf(word, writtenWays(await entries(), word)) : [];

export function cmudictSource(entries: CmudictEntries): StressSource {
  const ways = cmudictWays(entries);
  return {
    name: CMUDICT,
    async stressOf(word, language) {
      const [first, ...others] = await ways(word, language);
      if (!first) return UNKNOWN;
      return others.length === 0 ? known(CMUDICT, first.stresses) : { ...known(CMUDICT, first.stresses), ways: [first, ...others] };
    },
  };
}
