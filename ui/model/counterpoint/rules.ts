import type { ProjectLens } from "../../bridge";
import { harmonyOf, LENSES, lensOf, type PickedLens } from "../lenses";
import { listed } from "../toldWords";

export const RULE_IDS = [
  "parallel_fifths",
  "parallel_octaves",
  "hidden_fifths",
  "hidden_octaves",
  "voice_crossing",
  "voice_overlap",
  "leap_over_octave",
  "leap_not_recovered",
  "leading_tone",
  "out_of_range",
] as const;

export type RuleId = (typeof RULE_IDS)[number];

export type Scope = "every" | "outer";

export interface Rules {
  scopes: Partial<Record<RuleId, Scope>>;
  recoverLeapsFrom: number;
}

export const RULE_SET_IDS = ["strict", "common_practice", "loose"] as const;

export type RuleSetId = (typeof RULE_SET_IDS)[number];

export interface RuleSet extends Rules {
  id: RuleSetId;
  name: string;
}

export const RULE_NAMES: Readonly<Record<RuleId, string>> = {
  parallel_fifths: "parallel fifths",
  parallel_octaves: "parallel octaves",
  hidden_fifths: "hidden fifths",
  hidden_octaves: "hidden octaves",
  voice_crossing: "voices crossing",
  voice_overlap: "voices overlapping",
  leap_over_octave: "leap over an octave",
  leap_not_recovered: "leap not followed by a step back",
  leading_tone: "leading tone not rising to the tonic",
  out_of_range: "out of the voice's range",
};

export const RULE_WHY: Readonly<Record<RuleId, string>> = {
  parallel_fifths: "two voices a fifth apart that move the same way blend into one and lose their independence",
  parallel_octaves: "two voices an octave or unison apart that move together sound as one voice",
  hidden_fifths: "moving the same way into a fifth, with the upper voice leaping, makes the fifth stand out almost as a parallel one does",
  hidden_octaves: "moving the same way into an octave, with the upper voice leaping, makes the octave stand out almost as a parallel one does",
  voice_crossing: "a voice going below the voice under it, or above the one over it, blurs which voice is which",
  voice_overlap: "a voice moving past the note its neighbour just held blurs which voice is which",
  leap_over_octave: "a leap wider than an octave is hard to sing and breaks the line",
  leap_not_recovered: "a large leap is balanced by stepping back the other way",
  leading_tone: "the seventh note of the key pulls up to the tonic, and leaving it another way leaves that pull unanswered",
  out_of_range: "notes outside a voice's usual range strain a singer and thin the sound",
};

const FOURTH = 5;
const MINOR_SIXTH = 8;

export const RULE_SETS: Readonly<Record<RuleSetId, RuleSet>> = {
  strict: {
    id: "strict",
    name: "strict counterpoint",
    scopes: Object.fromEntries(RULE_IDS.map((rule) => [rule, "every"])),
    recoverLeapsFrom: FOURTH,
  },
  common_practice: {
    id: "common_practice",
    name: "common-practice",
    scopes: {
      parallel_fifths: "every",
      parallel_octaves: "every",
      hidden_fifths: "outer",
      hidden_octaves: "outer",
      voice_crossing: "every",
      voice_overlap: "every",
      leap_over_octave: "every",
      leap_not_recovered: "every",
      leading_tone: "outer",
    },
    recoverLeapsFrom: MINOR_SIXTH,
  },
  loose: {
    id: "loose",
    name: "loose",
    scopes: { parallel_fifths: "outer", parallel_octaves: "outer" },
    recoverLeapsFrom: MINOR_SIXTH,
  },
};

export interface LensRules {
  ruleSet: RuleSetId;
  setsAside: readonly RuleId[];
  alsoChecks: Partial<Record<RuleId, Scope>>;
}

export const NO_LENS_RULES: LensRules = { ruleSet: "common_practice", setsAside: [], alsoChecks: {} };

export const LENS_RULES: Readonly<Record<string, LensRules>> = Object.fromEntries(
  LENSES.flatMap((lens) => {
    const harmony = harmonyOf(lens);
    return harmony ? [[lens.id, harmony.voiceLeading]] : [];
  }),
);

export interface RulesApplied {
  ruleSet: RuleSet;
  lensName: string | null;
  fromTheLens: boolean;
  setAside: RuleId[];
  rules: Rules;
}

export const LENS_DEFAULT = "";

const lensRulesOf = (lens: PickedLens): LensRules => (lens && harmonyOf(lens)?.voiceLeading) ?? NO_LENS_RULES;

export function rulesFor(asked: RuleSetId | typeof LENS_DEFAULT, lensId: ProjectLens, ruleSets: Readonly<Record<RuleSetId, RuleSet>> = RULE_SETS): RulesApplied {
  const lens = lensOf(lensId);
  const lensRules = lensRulesOf(lens);
  const ruleSet = ruleSets[asked === LENS_DEFAULT ? lensRules.ruleSet : asked];
  const setAside = lensRules.setsAside.filter((rule) => ruleSet.scopes[rule] !== undefined);
  const scopes = Object.fromEntries(Object.entries({ ...lensRules.alsoChecks, ...ruleSet.scopes }).filter(([rule]) => !setAside.some((aside) => aside === rule)));
  return { ruleSet, lensName: lens?.name ?? null, fromTheLens: asked === LENS_DEFAULT, setAside, rules: { scopes, recoverLeapsFrom: ruleSet.recoverLeapsFrom } };
}

export function lensRulesWorded({ ruleSet, setsAside, alsoChecks }: LensRules): string {
  const { name, scopes } = RULE_SETS[ruleSet];
  const aside = setsAside.filter((rule) => scopes[rule] !== undefined).map((rule) => RULE_NAMES[rule]);
  const also = (Object.keys(alsoChecks) as RuleId[]).map((rule) => RULE_NAMES[rule]);
  return [
    `Voice leading is checked by ${name} rules`,
    ...(aside.length > 0 ? [`, with ${listed(aside)} no longer flagged`] : []),
    ...(also.length > 0 ? [`, and ${listed(also)} flagged too`] : []),
    ".",
  ].join("");
}
