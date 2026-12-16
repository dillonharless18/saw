import type { NoteView, TrackId } from "../bridge";
import { asChecked, type Finding, type NoteAsChecked } from "./findings";
import { isKnown, wordKey, type Stress, type StressAnswer } from "./wordStress/port";

export const LYRIC_STRESS = "lyric stress";

export const HELD_ON = "-";

export const MOST_SYLLABLES_IN_A_JOINED_WORD = 4;

export interface Meter {
  ticksPerBeat: number;
  ticksPerBar: number;
  beatsPerBar: number;
}

export interface SungSyllable {
  text: string;
  notes: readonly NoteAsChecked[];
  startTick: number;
  heldTicks: number;
  shared: boolean;
}

export interface SungWord {
  key: string;
  syllables: readonly SungSyllable[];
}

export interface StressCheck {
  findings: Finding[];
  unknown: string[];
  notLinedUp: string[];
  shared: number;
  words: number;
}

const isShared = (lyric: string) => lyric.trim().includes(" ");

const inTimeOrder = (notes: readonly NoteView[]) => [...notes].sort((a, b) => a.startTick - b.startTick || b.pitch - a.pitch);

function heldLonger(syllable: SungSyllable, note: NoteView): SungSyllable {
  const endTick = Math.max(syllable.startTick + syllable.heldTicks, note.startTick + note.durationTicks);
  return { ...syllable, notes: [...syllable.notes, asChecked(note)], heldTicks: endTick - syllable.startTick };
}

export function sungSyllables(notes: readonly NoteView[]): SungSyllable[] {
  return inTimeOrder(notes).reduce<SungSyllable[]>((sung, note) => {
    const lyric = note.lyric.trim();
    if (lyric === "") return sung;
    const last = sung.at(-1);
    if (lyric === HELD_ON) return last ? [...sung.slice(0, -1), heldLonger(last, note)] : sung;
    return [...sung, { text: lyric, notes: [asChecked(note)], startTick: note.startTick, heldTicks: note.durationTicks, shared: isShared(lyric) }];
  }, []);
}

export const startingIn = (syllables: readonly SungSyllable[], fromTick: number, toTick: number): SungSyllable[] =>
  syllables.filter((syllable) => syllable.startTick >= fromTick && syllable.startTick < toTick);

const keysOfText = (text: string): string[] => text.split(/[\s\-–—]+/).map(wordKey).filter((key) => key !== "");

const joinedKey = (syllables: readonly SungSyllable[]) => wordKey(syllables.map((syllable) => syllable.text).join(""));

export function candidateWords(syllables: readonly SungSyllable[]): string[] {
  const candidates = new Set<string>();
  syllables.forEach((syllable, at) => {
    if (syllable.shared) keysOfText(syllable.text).forEach((key) => candidates.add(key));
    for (let count = 1; count <= MOST_SYLLABLES_IN_A_JOINED_WORD; count++) {
      const run = syllables.slice(at, at + count);
      if (run.length === count && run.every((each) => !each.shared)) candidates.add(joinedKey(run));
    }
  });
  return [...candidates].filter((key) => key !== "");
}

export function wordsJoined(syllables: readonly SungSyllable[], isWord: (key: string) => boolean): SungWord[] {
  const words: SungWord[] = [];
  let at = 0;
  while (at < syllables.length) {
    const longest = [MOST_SYLLABLES_IN_A_JOINED_WORD, 3, 2]
      .map((count) => syllables.slice(at, at + count))
      .find((run) => run.length > 1 && run.every((each) => !each.shared) && isWord(joinedKey(run)));
    const run = longest ?? [syllables[at]];
    words.push({ key: joinedKey(run), syllables: run });
    at += run.length;
  }
  return words;
}

export type LinedUp = { words: SungWord[] } | { mismatch: string };

const barBeatOf = (tick: number, meter: Meter) => `bar ${barOf(tick, meter)} beat ${beatOf(tick, meter)}`;

function sharedLinedUp(syllable: SungSyllable, keys: readonly string[], from: number): number | null {
  const sung = keysOfText(syllable.text);
  return sung.every((key, place) => keys[from + place] === key) ? from + sung.length : null;
}

export function wordsLinedUp(syllables: readonly SungSyllable[], text: string, meter: Meter): LinedUp {
  const keys = keysOfText(text);
  const words: SungWord[] = [];
  let next = 0;
  let at = 0;
  while (next < syllables.length && at < keys.length) {
    const first = syllables[next];
    const mismatch = { mismatch: `the word "${keys[at]}" does not match the syllables sung from ${barBeatOf(first.startTick, meter)} ("${first.text}")` };
    if (first.shared) {
      const after = sharedLinedUp(first, keys, at);
      if (after === null) return mismatch;
      words.push({ key: wordKey(first.text), syllables: [first] });
      next++;
      at = after;
      continue;
    }
    const key = keys[at];
    let heard = "";
    const run: SungSyllable[] = [];
    while (heard !== key && next < syllables.length && !syllables[next].shared && key.startsWith(heard + wordKey(syllables[next].text))) {
      heard += wordKey(syllables[next].text);
      run.push(syllables[next]);
      next++;
    }
    if (heard !== key) return mismatch;
    words.push({ key, syllables: run });
    at++;
  }
  if (next < syllables.length) {
    const left = syllables[next];
    return { mismatch: `the words ran out before the syllable "${left.text}" at ${barBeatOf(left.startTick, meter)}` };
  }
  return { words };
}

export const barOf = (tick: number, meter: Meter) => Math.floor(tick / meter.ticksPerBar) + 1;

export const beatOf = (tick: number, meter: Meter) => Math.round((1 + (tick % meter.ticksPerBar) / meter.ticksPerBeat) * 100) / 100;

export function beatStrength(tick: number, meter: Meter): number {
  const inBar = tick % meter.ticksPerBar;
  if (inBar === 0) return 3;
  if (meter.beatsPerBar % 2 === 0 && meter.beatsPerBar > 2 && inBar * 2 === meter.ticksPerBar) return 2;
  return inBar % meter.ticksPerBeat === 0 ? 1 : 0;
}

export function weightOf(syllable: SungSyllable, meter: Meter): number {
  const held = syllable.heldTicks / meter.ticksPerBeat;
  return 2 * beatStrength(syllable.startTick, meter) + (held >= 1 ? 1 : 0) + (held >= 2 ? 1 : 0);
}

const STRONG_BEAT = 2;
const CLEARLY_HEAVIER = 2;

const beatsHeld = (syllable: SungSyllable, meter: Meter) => {
  const beats = Math.round((syllable.heldTicks / meter.ticksPerBeat) * 100) / 100;
  return beats === 1 ? "1 beat" : `${beats} beats`;
};

const strongBeatName = (tick: number, meter: Meter) => (tick % meter.ticksPerBar === 0 ? "the bar's first beat" : `beat ${beatOf(tick, meter)}, a strong beat`);

const shownAs = (syllables: readonly SungSyllable[], strong: number) =>
  syllables.map((syllable, place) => (place === strong ? syllable.text.toUpperCase() : syllable.text.toLowerCase())).join("-");

function findingAt(trackId: TrackId, syllables: readonly SungSyllable[], at: SungSyllable, meter: Meter, about: string, what: string, why: string): Finding {
  return {
    checker: LYRIC_STRESS,
    trackId,
    notes: syllables.flatMap((syllable) => syllable.notes),
    bar: barOf(at.startTick, meter),
    beat: beatOf(at.startTick, meter),
    about,
    what,
    why,
  };
}

function wrongSyllable(trackId: TrackId, word: SungWord, stresses: readonly Stress[], meter: Meter): Finding | null {
  const strong = stresses.indexOf("primary");
  if (strong < 0 || word.syllables.length < 2) return null;
  const weights = word.syllables.map((syllable) => weightOf(syllable, meter));
  const leaned = weights.reduce((most, weight, place) => (weight > weights[most] ? place : most), 0);
  if (stresses[leaned] !== "unstressed" || weights[leaned] - weights[strong] < CLEARLY_HEAVIER) return null;
  return findingAt(
    trackId,
    word.syllables,
    word.syllables[leaned],
    meter,
    word.key,
    `said ${shownAs(word.syllables, strong)}, sung ${shownAs(word.syllables, leaned)}`,
    "the music leans on a weak syllable and passes over the strong one",
  );
}

function weakOnStrongBeat(trackId: TrackId, word: SungWord, stresses: readonly Stress[], meter: Meter): Finding | null {
  const weakHeld = word.syllables.find(
    (syllable, place) => stresses[place] === "unstressed" && beatStrength(syllable.startTick, meter) >= STRONG_BEAT && syllable.heldTicks >= meter.ticksPerBeat,
  );
  if (!weakHeld) return null;
  const what = word.syllables.length > 1 ? `weak syllable "${weakHeld.text}"` : "weak word";
  return findingAt(trackId, [weakHeld], weakHeld, meter, word.key, `${what} on ${strongBeatName(weakHeld.startTick, meter)}, held ${beatsHeld(weakHeld, meter)}`, "a weak syllable held on a strong beat sounds stressed");
}

const stressesSung = (word: SungWord, stresses: readonly Stress[]): readonly Stress[] | null => {
  if (stresses.length === word.syllables.length) return stresses;
  return word.syllables.length === 1 ? [stresses.includes("primary") ? "primary" : "unstressed"] : null;
};

export interface StressCheckInput {
  trackId: TrackId;
  words: readonly SungWord[];
  answers: ReadonlyMap<string, StressAnswer>;
  meter: Meter;
}

export function lyricStressCheck({ trackId, words, answers, meter }: StressCheckInput): StressCheck {
  const check: StressCheck = { findings: [], unknown: [], notLinedUp: [], shared: 0, words: 0 };
  for (const word of words) {
    if (word.syllables.some((syllable) => syllable.shared)) {
      check.shared++;
      continue;
    }
    check.words++;
    const answer = answers.get(word.key);
    if (!isKnown(answer)) {
      if (!check.unknown.includes(word.key)) check.unknown.push(word.key);
      continue;
    }
    const stresses = stressesSung(word, answer.stresses);
    if (!stresses) {
      check.notLinedUp.push(`${word.key} (${answer.stresses.length} syllables on ${word.syllables.length} notes)`);
      continue;
    }
    const found = wrongSyllable(trackId, word, stresses, meter) ?? weakOnStrongBeat(trackId, word, stresses, meter);
    if (found) check.findings.push(found);
  }
  return check;
}

export const MOST_FINDINGS_TOLD = 24;

export const MOST_RESULT_CHARACTERS = 4800;

const MOST_WORDS_LISTED = 30;

const listed = (items: readonly string[]) =>
  items.length > MOST_WORDS_LISTED ? `${items.slice(0, MOST_WORDS_LISTED).join(", ")} and ${items.length - MOST_WORDS_LISTED} more` : items.join(", ");

export function stressCheckTold(check: StressCheck, where: string): string {
  const { findings, unknown, notLinedUp, shared, words } = check;
  const head = `Checked ${words} sung words ${where}: ${findings.length === 0 ? "no stress mismatches" : `${findings.length} stress mismatch${findings.length === 1 ? "" : "es"}`}.`;
  const lines = findings.slice(0, MOST_FINDINGS_TOLD).map(({ bar, beat, about, what }) => `bar ${bar} beat ${beat} "${about}": ${what}`);
  const more = findings.length > MOST_FINDINGS_TOLD ? [`and ${findings.length - MOST_FINDINGS_TOLD} more`] : [];
  const reasons = [...new Set(findings.map((finding) => finding.why))].map((why) => `Why: ${why}.`);
  const notJudged = [
    unknown.length > 0 ? `Unknown words, not judged: ${listed(unknown)}.` : "",
    notLinedUp.length > 0 ? `Not lined up with their notes, not judged: ${listed(notLinedUp)}.` : "",
    shared > 0 ? `${shared} note${shared === 1 ? "" : "s"} sing several words at once, not judged.` : "",
  ].filter((line) => line !== "");
  return [head, ...lines, ...more, ...reasons, ...notJudged].join("\n");
}
