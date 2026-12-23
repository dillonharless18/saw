import type { LensBlend, ProjectLens, ToneSwing } from "../bridge";
import { savedCopy, savedNamed } from "./savedLenses";
import {
  BLEND_LIMIT,
  blendNamed,
  blendOf,
  blendTokens,
  bpmIn,
  bpmWorded,
  LENSES,
  lensOf,
  partIdOf,
  partPicked,
  SWUNG_FROM,
  type Beat,
  type Feel,
  type Lens,
  type PartPicked,
} from "./lenses";

export interface GrooveSuggestion {
  readonly part: string;
  readonly why: string;
}

export interface GroovePick {
  readonly lens: string;
  readonly why: string;
}

interface Measured {
  readonly bpm: number | null;
  readonly feel: Feel | null;
}

export function measuredFeel(swing: ToneSwing | null): Feel | null {
  if (swing === null || swing.step !== "1/8") return null;
  return swing.percent >= SWUNG_FROM ? "swung" : "straight";
}

const tempoMet = ({ tempo }: Beat, { bpm }: Measured): boolean | null =>
  tempo === undefined || bpm === null ? null : tempo.some((range) => bpmIn(bpm, range));

const feelMet = ({ feel }: Beat, measured: Measured): boolean | null =>
  feel === undefined || measured.feel === null ? null : feel === measured.feel;

const tagsMet = (beat: Beat, measured: Measured): (boolean | null)[] => [tempoMet(beat, measured), feelMet(beat, measured)];

const contradicts = (beat: Beat, measured: Measured): boolean => tagsMet(beat, measured).includes(false);

const TEMPO_MET_WEIGHT = 1;

const SWUNG_FEEL_MET_WEIGHT = 2;

const feelSetsApart = (feel: Feel | undefined): boolean => feel === "swung";

const swungFeelMet = (beat: Beat, measured: Measured): boolean => feelMet(beat, measured) === true && feelSetsApart(beat.feel);

const tempoWeight = (beat: Beat, measured: Measured): number => (tempoMet(beat, measured) === true ? TEMPO_MET_WEIGHT : 0);

const feelWeight = (beat: Beat, measured: Measured): number => (swungFeelMet(beat, measured) ? SWUNG_FEEL_MET_WEIGHT : 0);

const metWeight = (beat: Beat, measured: Measured): number => tempoWeight(beat, measured) + feelWeight(beat, measured);

const enoughToSuggest = (beat: Beat, measured: Measured): boolean => tempoMet(beat, measured) === true || swungFeelMet(beat, measured);

const grooveOf = (lens: Lens): PartPicked | undefined => {
  const part = lens.parts.find((each) => each.kind === "groove");
  return part === undefined ? undefined : { lens, part };
};

const GROOVES: readonly PartPicked[] = LENSES.flatMap((lens) => grooveOf(lens) ?? []);

const wholeBpm = (bpm: number): string => `${Math.round(bpm)} bpm`;

interface Reason {
  readonly heard: string;
  readonly tagged: string;
}

const tempoReason = ({ tempo }: Beat, { bpm }: Measured): Reason[] =>
  tempo !== undefined && bpm !== null && tempo.some((range) => bpmIn(bpm, range)) ? [{ heard: `run at ${wholeBpm(bpm)}`, tagged: `runs at ${bpmWorded(tempo)}` }] : [];

const feelReason = ({ feel }: Beat, measured: Measured): Reason[] =>
  feel !== undefined && feel === measured.feel ? [{ heard: `play ${feel} 8ths`, tagged: `is ${feel}` }] : [];

function measuredWhy({ lens, part: { beat } }: PartPicked, measured: Measured): string {
  const reasons = [...tempoReason(beat, measured), ...feelReason(beat, measured)];
  return `Your examples ${reasons.map((each) => each.heard).join(" and ")}; ${lens.name}'s Groove & drums ${reasons.map((each) => each.tagged).join(" and ")}.`;
}

export function measuredGroove(bpm: number | null, swing: ToneSwing | null): GrooveSuggestion | null {
  const measured = { bpm, feel: measuredFeel(swing) };
  const fits = GROOVES.filter(({ part }) => !contradicts(part.beat, measured) && enoughToSuggest(part.beat, measured));
  const best = fits.reduce<PartPicked | null>((most, each) => (most === null || metWeight(each.part.beat, measured) > metWeight(most.part.beat, measured) ? each : most), null);
  return best === null ? null : { part: partIdOf(best), why: measuredWhy(best, measured) };
}

export function grooveSuggested(claude: GroovePick | null, bpm: number | null, swing: ToneSwing | null): GrooveSuggestion | null {
  const picked = claude === null || claude.why === "" ? undefined : GROOVES.find(({ lens }) => lens.id === claude.lens);
  if (claude !== null && picked !== undefined && !contradicts(picked.part.beat, { bpm, feel: measuredFeel(swing) })) return { part: partIdOf(picked), why: claude.why };
  return measuredGroove(bpm, swing);
}

export const tonesSaved = (saved: readonly LensBlend[]): LensBlend[] => saved.flatMap((lens) => savedCopy(lens) ?? []);

export const toneLensNamed = (id: string): string => LENSES.find((lens) => lens.id === id)?.name ?? id;

export function toneLensOf(id: string, saved: readonly LensBlend[]): ProjectLens | undefined {
  if (LENSES.some((lens) => lens.id === id)) return id;
  const named = savedNamed(saved, id);
  return (named && savedCopy(named)) ?? undefined;
}

export type GrooveOffer = { readonly state: "hidden" } | { readonly state: "offered"; readonly lens: LensBlend } | { readonly state: "too big"; readonly said: string };

const HIDDEN: GrooveOffer = { state: "hidden" };

const partsOf = (lens: ProjectLens): PartPicked[] => {
  const picked = lensOf(lens);
  if (picked === null) return [];
  return typeof lens === "string" ? picked.parts.map((part) => ({ lens: picked, part })) : (lens?.parts ?? []).flatMap((id) => partPicked(id) ?? []);
};

export function grooveOffer(base: ProjectLens, groove: GrooveSuggestion | null): GrooveOffer {
  const suggested = groove === null ? undefined : partPicked(groove.part);
  const now = partsOf(base);
  if (suggested === undefined || now.some((each) => partIdOf(each) === partIdOf(suggested))) return HIDDEN;
  const { picked } = blendOf([...now, suggested]);
  const tokens = blendTokens(picked);
  if (tokens > BLEND_LIMIT) {
    return { state: "too big", said: `With ${lensOf(base)?.name}'s other parts this blend is about ${tokens} tokens, over ${BLEND_LIMIT}: build it in the Lenses panel's blend grid.` };
  }
  return { state: "offered", lens: { name: blendNamed(picked), parts: picked.map(partIdOf) } };
}

export interface LensChoice {
  readonly ticked: boolean;
  readonly id: string | null;
}

interface ToneLensWith {
  readonly lens: LensChoice;
  readonly grooveTicked: boolean;
  readonly groove: GrooveSuggestion | null;
  readonly saved: readonly LensBlend[];
  readonly project: ProjectLens;
}

export interface LensAccepted {
  readonly lensChanged: boolean;
  readonly lens: ProjectLens;
}

interface ToneLensChoice {
  readonly offer: GrooveOffer;
  readonly accepted: LensAccepted;
}

const chosenLens = ({ ticked, id }: LensChoice, saved: readonly LensBlend[]): ProjectLens | undefined => (ticked && id !== null ? toneLensOf(id, saved) : undefined);

const UNCHANGED: LensAccepted = { lensChanged: false, lens: null };

export function toneLensChoice({ lens, grooveTicked, groove, saved, project }: ToneLensWith): ToneLensChoice {
  const chosen = chosenLens(lens, saved);
  const offer = grooveOffer(chosen === undefined ? project : chosen, groove);
  if (grooveTicked && offer.state === "offered") return { offer, accepted: { lensChanged: true, lens: offer.lens } };
  return { offer, accepted: chosen === undefined ? UNCHANGED : { lensChanged: true, lens: chosen } };
}
