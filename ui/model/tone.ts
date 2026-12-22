import type { DrumsReading, KeptTone, KeyGroup, PitchClass, ProjectView, Spread, SwingGroup, TempoChoice, ToneAccepted, ToneExample, ToneReading, ToneStep, ToneSwing } from "../bridge";
import { NOTE_NAMES } from "../pianoRoll/noteText";
import { textsOf } from "./lenses";
import type { ModelMessage } from "./provider";
import { plural } from "./toldWords";
import { grooveSuggested, type GroovePick, type GrooveSuggestion, type LensAccepted, type LensChoice } from "./toneGroove";

export const OCTAVE_BANDS_HZ = [31.5, 63, 125, 250, 500, 1_000, 2_000, 4_000, 8_000, 16_000] as const;

export const STEP_WORDS: Record<ToneStep, string> = { "1/4": "quarters", "1/8": "8ths", "1/16": "16ths", "1/32": "32nds" };

export const keyWords = (root: PitchClass, minor: boolean): string => `${NOTE_NAMES[root % 12]} ${minor ? "minor" : "major"}`;

export const examplesWords = (examples: readonly number[]): string =>
  `${examples.length === 1 ? "example" : "examples"} ${examples.map((at) => at + 1).join(", ")}`;

const tenths = (value: number): number => Math.round(value * 10) / 10;

const wholeOrTenths = (value: number): string => String(tenths(value));

const minus = (value: number): string => wholeOrTenths(value).replace("-", "−");

const rangeWords = ({ low, high }: Spread, unit: string): string =>
  low === high ? "" : ` (${minus(low)} to ${minus(high)}${unit})`;

export interface Choice<Value> {
  readonly words: string;
  readonly value: Value;
}

export interface ToneRow<Value> {
  readonly choices: readonly Choice<Value>[];
  readonly selected: number | null;
}

export interface KeyChosen {
  readonly root: PitchClass;
  readonly scale: "major" | "minor";
}

export interface ToneCard {
  readonly names: readonly string[];
  readonly examples: readonly ToneExample[];
  readonly reading: ToneReading;
  readonly tempo: ToneRow<number>;
  readonly key: ToneRow<KeyChosen>;
  readonly swing: ToneRow<ToneSwing>;
}

export interface Ticked {
  readonly ticked: boolean;
  readonly chosen: number | null;
}

export interface ToneChoices {
  readonly tempo: Ticked;
  readonly key: Ticked;
  readonly swing: Ticked;
  readonly lens: LensChoice;
  readonly groove: boolean;
}

const tempoAsReadWords = (choice: TempoChoice): string => `${wholeOrTenths(choice.bpm)} bpm (${examplesWords(choice.examples)})`;

const keyGroupWords = (group: KeyGroup): string => `${keyWords(group.root, group.minor)} (${examplesWords(group.examples)})`;

const tempoChoiceWords = (choice: TempoChoice, asRead: number): string => {
  if (choice.fold === "half") return `${wholeOrTenths(choice.bpm)} bpm, half of ${wholeOrTenths(asRead)}`;
  if (choice.fold === "double") return `${wholeOrTenths(choice.bpm)} bpm, double ${wholeOrTenths(asRead)}`;
  return tempoAsReadWords(choice);
};

const asReadOf = (reading: ToneReading, group: number): number =>
  reading.tempo.find((choice) => choice.group === group && choice.fold === "asRead")?.bpm ??
  (reading.tempo.find((choice) => choice.group === group)?.bpm ?? 0);

function tempoRow(reading: ToneReading): ToneRow<number> {
  return {
    choices: reading.tempo.map((choice) => ({ words: tempoChoiceWords(choice, asReadOf(reading, choice.group)), value: tenths(choice.bpm) })),
    selected: reading.tempoSelected,
  };
}

const keyChosen = (root: PitchClass, minor: boolean): KeyChosen => ({ root: root % 12, scale: minor ? "minor" : "major" });

function keyRow(reading: ToneReading): ToneRow<KeyChosen> {
  const own = reading.key.map((group) => ({ words: keyGroupWords(group), value: keyChosen(group.root, group.minor) }));
  const sameKey = (a: KeyChosen, b: KeyChosen) => a.root === b.root && a.scale === b.scale;
  const relatives = reading.key
    .map((group) => ({ words: `${keyWords(group.relativeRoot, !group.minor)}, the relative ${group.minor ? "major" : "minor"} of ${keyWords(group.root, group.minor)}`, value: keyChosen(group.relativeRoot, !group.minor) }))
    .filter((relative, at, all) => !own.some((each) => sameKey(each.value, relative.value)) && all.findIndex((each) => sameKey(each.value, relative.value)) === at);
  return { choices: [...own, ...relatives], selected: reading.keySelected };
}

const swingWords = (group: SwingGroup): string =>
  `${STEP_WORDS[group.step]} at ${wholeOrTenths(group.percent)} %${group.low === group.high ? "" : ` (${wholeOrTenths(group.low)}–${wholeOrTenths(group.high)} %)`}, ${examplesWords(group.examples)}`;

function swingRow(reading: ToneReading): ToneRow<ToneSwing> {
  return {
    choices: reading.swing.map((group) => ({ words: swingWords(group), value: { step: group.step, percent: tenths(group.percent) } })),
    selected: reading.swingSelected,
  };
}

export function toneCard(reading: ToneReading, examples: readonly ToneExample[], names: readonly string[]): ToneCard {
  return { names, examples, reading, tempo: tempoRow(reading), key: keyRow(reading), swing: swingRow(reading) };
}

export const exampleNames = (card: ToneCard): string[] =>
  card.examples.map((_, at) => (card.names[at] ? `${at + 1}. ${card.names[at]}` : `Example ${at + 1}`));

const ticked = (row: ToneRow<unknown>): Ticked => ({ ticked: row.selected !== null, chosen: row.selected });

export const firstChoices = (card: ToneCard): ToneChoices => ({
  tempo: ticked(card.tempo),
  key: ticked(card.key),
  swing: ticked(card.swing),
  lens: { ticked: false, id: null },
  groove: false,
});

const valueOf = <Value>(row: ToneRow<Value>, { ticked, chosen }: Ticked): Value | null =>
  ticked && chosen !== null ? (row.choices[chosen]?.value ?? null) : null;

export function toneAccepted(card: ToneCard, choices: ToneChoices, { lensChanged, lens }: LensAccepted): ToneAccepted {
  return {
    tempoBpm: valueOf(card.tempo, choices.tempo),
    key: valueOf(card.key, choices.key),
    lensChanged,
    lens,
    examples: [...card.examples],
    swing: valueOf(card.swing, choices.swing),
  };
}

const chosenOf = <Value>(row: ToneRow<Value>, { chosen }: Ticked): Value | null => (chosen === null ? null : (row.choices[chosen]?.value ?? null));

export const cardGroove = (card: ToneCard, choices: ToneChoices, claude: GroovePick | null): GrooveSuggestion | null =>
  grooveSuggested(claude, chosenOf(card.tempo, choices.tempo), chosenOf(card.swing, choices.swing));

export function drumsShown(reading: ToneReading, tempoChosen: number | null): DrumsReading | null {
  if (tempoChosen !== null) return reading.tempo[tempoChosen]?.drums ?? null;
  return reading.tempo.find((choice) => choice.drums !== null)?.drums ?? null;
}

export interface HeldNow {
  readonly tempoBpm: number;
  readonly key: { readonly root: PitchClass; readonly scale: string } | null;
  readonly swing: ToneSwing | null;
}

const atOrNone = (at: number): number | null => (at < 0 ? null : at);

const selectedWhere = <Value>(row: ToneRow<Value>, matches: (value: Value) => boolean): ToneRow<Value> => ({
  ...row,
  selected: atOrNone(row.choices.findIndex(({ value }) => matches(value))),
});

export function cardAsHeld(card: ToneCard, { tempoBpm, key, swing }: HeldNow): ToneCard {
  return {
    ...card,
    tempo: selectedWhere(card.tempo, (bpm) => tenths(bpm) === tenths(tempoBpm)),
    key: selectedWhere(card.key, (value) => key !== null && value.root === key.root && value.scale === key.scale),
    swing: selectedWhere(card.swing, (value) => swing !== null && value.step === swing.step && tenths(value.percent) === tenths(swing.percent)),
  };
}

export function keptCardAsHeld(whole: ProjectView | null): ToneCard | null {
  const kept = whole?.tone ?? null;
  if (whole === null || kept === null) return null;
  return cardAsHeld(toneCard(kept.reading, kept.examples, []), { tempoBpm: whole.tempoBpm, key: whole.key, swing: kept.swing });
}

export const percentOf = (share: number): number => Math.round(share * 100);

export function loudnessWords(reading: ToneReading): string | null {
  const { integratedLufs, crestDb } = reading;
  if (integratedLufs === null) return null;
  const crest = crestDb === null ? "" : `, crest ${wholeOrTenths(crestDb.median)} dB`;
  return `${minus(integratedLufs.median)} LUFS integrated${rangeWords(integratedLufs, "")}${crest}`;
}

const hzWords = (hz: number): string => (hz >= 1_000 ? `${tenths(hz / 1_000)} kHz` : `${Math.round(hz)} Hz`);

const loudestBand = (bandsDb: readonly (number | null)[]): number | null =>
  bandsDb.reduce<number | null>((best, level, at) => (level !== null && (best === null || level > (bandsDb[best] ?? -Infinity)) ? at : best), null);

export function brightnessWords({ centroidHz, bandsDb }: ToneReading): string | null {
  const loudest = loudestBand(bandsDb);
  const parts = [
    centroidHz === null ? null : `centroid ${hzWords(centroidHz.median)}`,
    loudest === null ? null : `most energy in the ${hzWords(OCTAVE_BANDS_HZ[loudest])} octave`,
  ].filter((part) => part !== null);
  return parts.length === 0 ? null : parts.join("; ");
}

export const NO_TONE_NOW = `<tone examples="0">\nThis project has no tone now: set aside any tone in earlier messages.\n</tone>`;

const nearestChoice = (reading: ToneReading, tempoBpm: number): number | null =>
  reading.tempo.reduce<number | null>(
    (best, choice, at) => (best === null || Math.abs(Math.log(choice.bpm / tempoBpm)) < Math.abs(Math.log(reading.tempo[best].bpm / tempoBpm)) ? at : best),
    null,
  );

export const DRUM_BANDS = [
  { band: "low", label: "Low (kick-like)" },
  { band: "mid", label: "Mid (snare-like)" },
  { band: "high", label: "High (hat-like)" },
] as const;

export const lensPicked = (id: string): ToneChoices["lens"] => (id === "" ? { ticked: false, id: null } : { ticked: true, id });

const drumLines = (drums: DrumsReading): string =>
  DRUM_BANDS.map(({ band }) => `${band}: ${drums[band].map(({ share }) => percentOf(share)).join(" ")}`).join("\n");

function tempoLine(reading: ToneReading): string {
  const asRead = reading.tempo.filter((choice) => choice.fold === "asRead");
  if (asRead.length === 0) return "Tempo: none read.";
  return `Tempo: ${asRead.map(tempoAsReadWords).join(" · ")}.`;
}

function keyLine(reading: ToneReading): string {
  if (reading.key.length === 0) return "Key: none read.";
  return `Key: ${reading.key.map(keyGroupWords).join(" · ")}.`;
}

const toneSwingWords = (swing: ToneSwing): string => `${STEP_WORDS[swing.step]} at ${wholeOrTenths(swing.percent)} %`;

function keptSwingWords({ swing, swingOn }: KeptTone): string {
  if (swing === null) return "none kept";
  return swingOn
    ? `kept as the tone's, switched on: ${toneSwingWords(swing)}, start swing from it`
    : `the tone's (${toneSwingWords(swing)}) switched off: start from straight timing`;
}

function swingLine(kept: KeptTone): string {
  const measured = kept.reading.swing.map(swingWords).join(" · ");
  return `Swing: ${keptSwingWords(kept)}${measured === "" ? "" : `; measured ${measured}`}.`;
}

export function measuredSwingLine(reading: ToneReading): string {
  const measured = reading.swing.map(swingWords).join(" · ");
  return measured === "" ? "Swing: none read." : `Swing: measured ${measured}.`;
}

export function measuredLines(reading: ToneReading, tempoBpm: number, swing: string): string[] {
  const at = nearestChoice(reading, tempoBpm);
  const choice = at === null ? null : reading.tempo[at];
  const drums = choice?.drums ?? null;
  const loudness = loudnessWords(reading);
  const brightness = brightnessWords(reading);
  const lines = [
    tempoLine(reading),
    keyLine(reading),
    swing,
    drums === null || choice === null
      ? "Drums: no habits read."
      : `Drums at ${wholeOrTenths(choice.bpm)} bpm, per step of a bar, % of bars with a hit (${examplesWords(drums.examples)}):\n${drumLines(drums)}`,
    loudness === null ? null : `Loudness: ${loudness}.`,
    brightness === null ? null : `Brightness: ${brightness}.`,
  ];
  return lines.filter((line) => line !== null);
}

export function toneBlock(kept: KeptTone, tempoBpm: number): string {
  const { reading } = kept;
  const lines = [
    `This project's tone, measured from ${plural(reading.examples, "example song")} the user picked (numbers only: you never hear them), replacing any tone in earlier messages until a later tone block says otherwise. Write and reshape parts in it where it applies; what the user asks for wins over it.`,
    ...measuredLines(reading, tempoBpm, swingLine(kept)),
  ];
  return `<tone examples="${reading.examples}">\n${lines.join("\n")}\n</tone>`;
}

const TONE_SAID = /<tone examples="\d+">[\s\S]*?<\/tone>/g;

const lastToneSaid = (history: readonly ModelMessage[]): string | null =>
  textsOf(history)
    .flatMap((text) => [...text.matchAll(TONE_SAID)].map((match) => match[0]))
    .at(-1) ?? null;

export function toneToSend(history: readonly ModelMessage[], kept: KeptTone | null, tempoBpm: number): string {
  const said = lastToneSaid(history);
  if (kept === null) return said === null || said === NO_TONE_NOW ? "" : NO_TONE_NOW;
  const block = toneBlock(kept, tempoBpm);
  return said === block ? "" : block;
}

export const TONE_CANCELLED =
  "cancelled: nothing was measured and nothing changed, as no example was picked (the user closed the file panel).";

export const NO_TONE_KEPT = "This project keeps no tone yet: use set_the_tone with start for the user to pick examples.";

export const TONE_BUSY = "SAW is busy with another file panel or project file: try again once it is done.";

export function toneShownWords(card: ToneCard): string {
  const { reading } = card;
  const lines = [
    `The tone card is showing, measured from ${plural(reading.examples, "example")}. Nothing has changed yet: the user ticks the rows they want, may pick a lens, and accepts or dismisses the card. What was read:`,
    `Tempo: ${card.tempo.choices.map(({ words }) => words).join(" · ") || "none read"}.`,
    `Key: ${card.key.choices.slice(0, reading.key.length).map(({ words }) => words).join(" · ") || "none read"}.`,
    `Swing: ${card.swing.choices.map(({ words }) => words).join(" · ") || "none read"}.`,
    `Selected: ${selectedWords(card)}.`,
  ];
  return lines.join("\n");
}

function selectedWords(card: ToneCard): string {
  const picked = (name: string, row: ToneRow<unknown>) => {
    if (row.choices.length === 0) return `${name} none read`;
    return `${name} ${row.selected === null ? "none (the examples tie)" : (row.choices[row.selected]?.words ?? "none")}`;
  };
  return [picked("tempo", card.tempo), picked("key", card.key), picked("swing", card.swing)].join("; ");
}
