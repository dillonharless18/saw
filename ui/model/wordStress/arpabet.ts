import type { Stress } from "./port";

const CONSONANTS_SPELLED: Readonly<Record<string, string>> = {
  B: "b",
  CH: "ch",
  D: "d",
  DH: "th",
  F: "f",
  G: "g",
  HH: "h",
  JH: "j",
  K: "k",
  L: "l",
  M: "m",
  N: "n",
  NG: "ng",
  P: "p",
  R: "r",
  S: "s",
  SH: "sh",
  T: "t",
  TH: "th",
  V: "v",
  W: "w",
  Y: "y",
  Z: "z",
  ZH: "zh",
};

const VOWELS_SPELLED: Readonly<Record<string, string>> = {
  AA: "ah",
  AE: "a",
  AH: "uh",
  AO: "aw",
  AW: "ow",
  AY: "y",
  EH: "e",
  ER: "er",
  EY: "ay",
  IH: "i",
  IY: "ee",
  OW: "oh",
  OY: "oy",
  UH: "uu",
  UW: "oo",
};

const BEFORE_R: Readonly<Record<string, string>> = { AA: "a", AO: "o", EH: "ai", IH: "ee", IY: "ee", UH: "oo", UW: "oo" };

const LONG_I = "AY";
const LONG_I_STARTING_A_SYLLABLE = "eye";
const R_COLOURED = "ER";
const R_COLOURED_STRESSED = "ur";
const R = "R";

const SHORT_VOWELS: ReadonlySet<string> = new Set(["AE", "EH", "IH", "AH", "UH"]);

const SYLLABLE_STARTS: ReadonlySet<string> = new Set(
  (
    "B CH D DH F G HH JH K L M N P R S SH T TH V W Y Z ZH " +
    "B_L B_R D_R D_W F_L F_R G_L G_R G_W K_L K_R K_W P_L P_R S_K S_L S_M S_N S_P S_T S_W SH_R T_R T_W TH_R " +
    "S_K_R S_K_W S_P_L S_P_R S_T_R " +
    "B_Y F_Y HH_Y K_Y M_Y P_Y V_Y S_K_Y S_P_Y"
  ).split(" "),
);

const STRESS_OF_DIGIT: Readonly<Record<string, Stress>> = { "0": "unstressed", "1": "primary", "2": "secondary" };

interface Sound {
  symbol: string;
  stress: Stress | null;
}

function soundOf(written: string): Sound | null {
  if (Object.hasOwn(CONSONANTS_SPELLED, written)) return { symbol: written, stress: null };
  const symbol = written.slice(0, -1);
  const stress = STRESS_OF_DIGIT[written.slice(-1)];
  return stress !== undefined && Object.hasOwn(VOWELS_SPELLED, symbol) ? { symbol, stress } : null;
}

function soundsRead(sounds: string): Sound[] | null {
  const read = sounds.split(" ").map(soundOf);
  return read.every((sound) => sound !== null) && read.some((sound) => sound.stress !== null) ? read : null;
}

export function stressesOfSounds(sounds: string): readonly Stress[] | null {
  const read = soundsRead(sounds);
  return read === null ? null : read.flatMap(({ stress }) => (stress === null ? [] : [stress]));
}

const isVowel = (sound: Sound) => sound.stress !== null;

const canStartASyllable = (consonants: readonly Sound[]) => SYLLABLE_STARTS.has(consonants.map(({ symbol }) => symbol).join("_"));

function startOfSyllable(sounds: readonly Sound[], vowelBefore: number, vowel: number): number {
  const firstBetween = vowelBefore + 1;
  let start = vowel;
  while (start > firstBetween && canStartASyllable(sounds.slice(start - 1, vowel))) start--;
  const before = sounds[vowelBefore];
  const leavesAStressedShortVowelOpen = start === firstBetween && vowel > firstBetween && before.stress !== "unstressed" && SHORT_VOWELS.has(before.symbol);
  return leavesAStressedShortVowelOpen ? start + 1 : start;
}

function syllablesOf(sounds: readonly Sound[]): Sound[][] {
  const vowels = sounds.flatMap((sound, at) => (isVowel(sound) ? [at] : []));
  const starts = vowels.map((vowel, nth) => (nth === 0 ? 0 : startOfSyllable(sounds, vowels[nth - 1], vowel)));
  return starts.map((start, nth) => sounds.slice(start, starts[nth + 1] ?? sounds.length));
}

function vowelSpelled(syllable: readonly Sound[], at: number): string {
  const { symbol, stress } = syllable[at];
  if (symbol === LONG_I && at === 0) return LONG_I_STARTING_A_SYLLABLE;
  if (symbol === R_COLOURED && stress !== "unstressed") return R_COLOURED_STRESSED;
  return (syllable[at + 1]?.symbol === R ? BEFORE_R[symbol] : undefined) ?? VOWELS_SPELLED[symbol];
}

function syllableSpelled(syllable: readonly Sound[], stress: Stress | undefined): string {
  const spelled = syllable.map((sound, at) => (isVowel(sound) ? vowelSpelled(syllable, at) : CONSONANTS_SPELLED[sound.symbol])).join("");
  return stress === "primary" ? spelled.toUpperCase() : spelled;
}

export function soundsSpelled(sounds: string, stresses: readonly Stress[]): string {
  return syllablesOf(soundsRead(sounds) ?? [])
    .map((syllable, nth) => syllableSpelled(syllable, stresses[nth]))
    .join("-");
}
