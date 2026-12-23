import type { TimeSignature } from "../../bridge";
import { TICKS_PER_QUARTER } from "../../pianoRoll/noteText";
import type { Checked } from "../toolRequests";

export const PAD_WORDS = ["kick", "snare", "clap", "low-tom", "mid-tom", "high-tom", "closed-hat", "open-hat"] as const;

export type PadWord = (typeof PAD_WORDS)[number];

export const PATTERN_IDS = ["dembow", "one_drop", "trap_hats", "boom_bap", "four_on_the_floor"] as const;
export type PatternId = (typeof PATTERN_IDS)[number];

const SIXTEENTH = TICKS_PER_QUARTER / 4;
const EIGHTH = TICKS_PER_QUARTER / 2;
const BAR = 4 * TICKS_PER_QUARTER;
const FIRST_STEP = 1;
const UNNAMED_VELOCITY = 100;

interface Hit {
  pad: PadWord;
  bar: number;
  step: number;
  velocity: number;
}

interface Swing {
  stepTicks: number;
  percent: number;
  pads: readonly PadWord[];
}

export interface DrumPattern {
  id: PatternId;
  name: string;
  listedAs: string;
  bars: number;
  hits: readonly Hit[];
  swing: Swing | null;
  summary: string;
  source: string;
  standIns: string;
}

export interface Struck {
  pad: PadWord;
  tick: number;
  lengthTicks: number;
  velocity: number;
}

const on = (pad: PadWord, velocity: number, steps: readonly number[], bars: readonly number[] = [1]): Hit[] =>
  bars.flatMap((bar) => steps.map((step) => ({ pad, bar, step, velocity })));

const EVERY_BEAT = [1, 5, 9, 13];
const EVERY_EIGHTH = [1, 3, 5, 7, 9, 11, 13, 15];

const FOUR_ON_THE_FLOOR: DrumPattern = {
  id: "four_on_the_floor",
  name: "four on the floor",
  listedAs: "house",
  bars: 1,
  hits: [
    ...on("kick", UNNAMED_VELOCITY, EVERY_BEAT),
    ...on("closed-hat", UNNAMED_VELOCITY, EVERY_BEAT),
    ...on("open-hat", UNNAMED_VELOCITY, [3, 7, 11, 15]),
    ...on("clap", UNNAMED_VELOCITY, [5, 13]),
  ],
  swing: null,
  summary: "Four on the floor: a kick on every beat, a clap on 2 and 4 and an open hat between the kicks.",
  source: "Future Music's classic house lesson",
  standIns: "",
};

const DEMBOW: DrumPattern = {
  id: "dembow",
  name: "dembow",
  listedAs: "reggaeton",
  bars: 1,
  hits: [
    ...on("kick", UNNAMED_VELOCITY, EVERY_BEAT),
    ...on("snare", UNNAMED_VELOCITY, [4, 7, 10, 12, 15]),
    ...on("clap", UNNAMED_VELOCITY, [4]),
    ...on("closed-hat", UNNAMED_VELOCITY, EVERY_BEAT),
  ],
  swing: null,
  summary: "Dembow: a kick on every beat under the reggaeton snare, a clap doubling its first hit.",
  source: "Future Music's reggaeton lesson",
  standIns: "The lesson's 16ths shaker is left out: write it on the shaker pad.",
};

const ONE_DROP: DrumPattern = {
  id: "one_drop",
  name: "one drop",
  listedAs: "reggae",
  bars: 1,
  hits: [
    ...on("kick", 127, [9]),
    ...on("snare", 127, [9]),
    ...on("closed-hat", 90, [3, 7, 11]),
    ...on("closed-hat", 120, [5, 9, 13]),
    ...on("open-hat", 100, [15]),
  ],
  swing: { stepTicks: EIGHTH, percent: 66, pads: ["closed-hat", "open-hat"] },
  summary: "One drop: beat 1 left empty, kick and snare together on beat 3, swung hats.",
  source: "Computer Music's one drop lesson",
  standIns: "The snare plays the lesson's sidestick (move it to the rim with shift_pad), and its pedal hat on beat 1 is left out.",
};

const BOOM_BAP: DrumPattern = {
  id: "boom_bap",
  name: "boom bap",
  listedAs: "90s hip-hop, 4 bars",
  bars: 4,
  hits: [
    { pad: "kick", bar: 1, step: 1, velocity: 110 },
    { pad: "kick", bar: 1, step: 6, velocity: 57 },
    { pad: "kick", bar: 1, step: 10, velocity: 14 },
    { pad: "kick", bar: 1, step: 11, velocity: 116 },
    { pad: "kick", bar: 2, step: 3, velocity: 110 },
    { pad: "kick", bar: 2, step: 11, velocity: 110 },
    { pad: "kick", bar: 3, step: 3, velocity: 110 },
    { pad: "kick", bar: 3, step: 11, velocity: 116 },
    { pad: "kick", bar: 4, step: 3, velocity: 110 },
    { pad: "kick", bar: 4, step: 10, velocity: 47 },
    { pad: "kick", bar: 4, step: 11, velocity: 116 },
    { pad: "kick", bar: 4, step: 15, velocity: 47 },
    ...on("snare", 76, [5, 13], [1, 2, 3, 4]),
    ...on("snare", 22, [16], [2, 4]),
    ...on("clap", 76, [13], [1, 2, 3, 4]),
    ...on("closed-hat", 107, [1, 5, 9, 13], [1, 3]),
    ...on("closed-hat", 107, [1, 5, 9], [2, 4]),
    ...on("closed-hat", 41, [3, 11], [1, 2, 3, 4]),
    ...on("closed-hat", 51, [7], [1, 2, 3, 4]),
    ...on("closed-hat", 23, [15], [1, 2, 3, 4]),
    ...on("open-hat", 107, [13], [2, 4]),
  ],
  swing: { stepTicks: EIGHTH, percent: 57, pads: ["kick", "snare", "clap"] },
  summary: "Boom bap: four bars of kick and snare with soft hits between, the kick swung at 57 %, over 8th hats.",
  source: "Attack Magazine's 90s boom bap lesson",
  standIns: "The lesson's cowbell is left out: write it on the cowbell pad.",
};

const TRAP_HATS: DrumPattern = {
  id: "trap_hats",
  name: "trap hats",
  listedAs: "trap, 8th hats rolling into 16ths and 32nds",
  bars: 2,
  hits: [
    ...on("kick", UNNAMED_VELOCITY, [1, 7, 13]),
    ...on("kick", UNNAMED_VELOCITY, [5], [2]),
    ...on("snare", UNNAMED_VELOCITY, [9], [1, 2]),
    ...on("closed-hat", UNNAMED_VELOCITY, [...EVERY_EIGHTH, 16]),
    ...on("closed-hat", UNNAMED_VELOCITY, [...EVERY_EIGHTH, 13.5, 14, 14.5, 16], [2]),
  ],
  swing: null,
  summary: "Trap hats: 8th hats rolling into 16ths and 32nds, over a half-time kick and snare.",
  source: "Future Music's hip-hop, trap and grime lesson",
  standIns: "The lesson's 16th-note triplet in bar 2 is written as one 8th until SAW has a triplet grid.",
};

export const DRUM_PATTERNS: Readonly<Record<PatternId, DrumPattern>> = {
  dembow: DEMBOW,
  one_drop: ONE_DROP,
  trap_hats: TRAP_HATS,
  boom_bap: BOOM_BAP,
  four_on_the_floor: FOUR_ON_THE_FLOOR,
};

export const padsOf = (id: PatternId): ReadonlySet<PadWord> => new Set(DRUM_PATTERNS[id].hits.map((hit) => hit.pad));

function swungInTheBar(tickInBar: number, { stepTicks, percent }: Swing): number {
  const pair = 2 * stepTicks;
  const inThePair = tickInBar % pair;
  return inThePair === stepTicks ? tickInBar - stepTicks + Math.round((pair * percent) / 100) : tickInBar;
}

function timeOf(hit: Hit, swing: Swing | null): number {
  const straight = (hit.step - FIRST_STEP) * SIXTEENTH;
  return swing && swing.pads.includes(hit.pad) ? swungInTheBar(straight, swing) : straight;
}

function lengthsCutAtTheNextHit(hits: readonly Struck[]): Struck[] {
  return hits.map((hit) => {
    const next = hits.find((other) => other.pad === hit.pad && other.tick > hit.tick);
    return next && next.tick - hit.tick < hit.lengthTicks ? { ...hit, lengthTicks: next.tick - hit.tick } : hit;
  });
}

function onePass({ hits, swing }: DrumPattern): Struck[] {
  const struck = hits.map((hit) => ({ pad: hit.pad, tick: (hit.bar - 1) * BAR + timeOf(hit, swing), lengthTicks: SIXTEENTH, velocity: hit.velocity }));
  return lengthsCutAtTheNextHit([...struck].sort((one, other) => one.tick - other.tick));
}

const fitsTheMeter = ({ numerator, denominator }: TimeSignature) => numerator === 4 && denominator === 4;

const meterRefusal = (pattern: DrumPattern, { numerator, denominator }: TimeSignature) =>
  `${pattern.id} is a pattern of 4/4 bars, and this song is in ${numerator}/${denominator}, where it doesn't fit. ` +
  "Change the time signature to 4/4 first, or write the beat note by note.";

export function patternHits(id: PatternId, bars: number, meter: TimeSignature): Checked<Struck[]> {
  const pattern = DRUM_PATTERNS[id];
  if (!fitsTheMeter(meter)) return { refusal: meterRefusal(pattern, meter) };
  const pass = onePass(pattern);
  const passes = Math.ceil(bars / pattern.bars);
  const hits = Array.from({ length: passes }, (_, at) => pass.map((hit) => ({ ...hit, tick: hit.tick + at * pattern.bars * BAR })))
    .flat()
    .filter((hit) => hit.tick < bars * BAR);
  return { request: hits };
}
