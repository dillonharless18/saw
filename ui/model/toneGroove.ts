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

const metCount = (beat: Beat, measured: Measured): number => tagsMet(beat, measured).filter((met) => met === true).length;

const grooveOf = (lens: Lens): PartPicked | undefined => {
  const part = lens.parts.find((each) => each.kind === "groove");
  return part === undefined ? undefined : { lens, part };
};

const GROOVES: readonly PartPicked[] = LENSES.flatMap((lens) => grooveOf(lens) ?? []);

const wholeBpm = (bpm: number): string => `${Math.round(bpm)} bpm`;

function measuredWhy({ lens, part: { beat } }: PartPicked, measured: Measured): string {
  const tempo = tempoMet(beat, measured) === true && measured.bpm !== null && beat.tempo !== undefined;
  const feel = feelMet(beat, measured) === true;
  const heard = [...(tempo && measured.bpm !== null ? [`run at ${wholeBpm(measured.bpm)}`] : []), ...(feel ? [`play ${measured.feel} 8ths`] : [])];
  const tagged = [...(tempo && beat.tempo ? [`runs at ${bpmWorded(beat.tempo)}`] : []), ...(feel ? [`is ${beat.feel}`] : [])];
  return `Your examples ${heard.join(" and ")}; ${lens.name}'s Groove & drums ${tagged.join(" and ")}.`;
}

export function measuredGroove(bpm: number | null, swing: ToneSwing | null): GrooveSuggestion | null {
  const measured = { bpm, feel: measuredFeel(swing) };
  const fits = GROOVES.filter(({ part }) => !contradicts(part.beat, measured) && metCount(part.beat, measured) > 0);
  const best = fits.reduce<PartPicked | null>((most, each) => (most === null || metCount(each.part.beat, measured) > metCount(most.part.beat, measured) ? each : most), null);
  return best === null ? null : { part: partIdOf(best), why: measuredWhy(best, measured) };
}

export function grooveSuggested(claude: GroovePick | null, bpm: number | null, swing: ToneSwing | null): GrooveSuggestion | null {
  const picked = claude === null || claude.why === "" ? undefined : GROOVES.find(({ lens }) => lens.id === claude.lens);
  if (claude !== null && picked !== undefined && !contradicts(picked.part.beat, { bpm, feel: measuredFeel(swing) })) return { part: partIdOf(picked), why: claude.why };
  return measuredGroove(bpm, swing);
}

export const tonesSaved = (saved: readonly LensBlend[]): LensBlend[] => saved.flatMap((lens) => savedCopy(lens) ?? []);

export const toneLensNamed = (id: string): string => LENSES.find((lens) => lens.id === id)?.name ?? id;

export function toneLensOf(id: string, saved: readonly LensBlend[]): ProjectLens {
  if (LENSES.some((lens) => lens.id === id)) return id;
  const named = savedNamed(saved, id);
  return named === undefined ? null : savedCopy(named);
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

export interface LensAcceptedWith {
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

const chosenLens = ({ ticked, id }: LensChoice, saved: readonly LensBlend[]): ProjectLens | undefined => (ticked && id !== null ? toneLensOf(id, saved) : undefined);

export const lensBase = ({ lens, saved, project }: Omit<LensAcceptedWith, "grooveTicked" | "groove">): ProjectLens => chosenLens(lens, saved) ?? project;

export function lensAccepted(choices: LensAcceptedWith): LensAccepted {
  const offer = grooveOffer(lensBase(choices), choices.groove);
  if (choices.grooveTicked && offer.state === "offered") return { lensChanged: true, lens: offer.lens };
  const chosen = chosenLens(choices.lens, choices.saved);
  return chosen === undefined ? { lensChanged: false, lens: null } : { lensChanged: true, lens: chosen };
}
