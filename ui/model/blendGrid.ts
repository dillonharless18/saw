import type { LensBlend, ProjectLens } from "../bridge";
import {
  BLEND_LIMIT,
  blendNamed,
  blendOf,
  blendTokens,
  clashesBetween,
  LENSES,
  partIdOf,
  partNamed,
  partPicked,
  partToDrop,
  PART_KINDS,
  type Lens,
  type PartKind,
  type PartPicked,
} from "./lenses";

export type BlendPicks = Partial<Record<PartKind, string>>;

export const NOTHING_PICKED: BlendPicks = {};

export const lensesHaving = (kind: PartKind): Lens[] => LENSES.filter((lens) => lens.parts.some((part) => part.kind === kind));

export const picksFromLens = (lens: Lens): BlendPicks => Object.fromEntries(lens.parts.map((part) => [part.kind, lens.id]));

const picksFromParts = (picked: readonly PartPicked[]): BlendPicks => Object.fromEntries(picked.map(({ lens, part }) => [part.kind, lens.id]));

export function picksFromProject(lens: ProjectLens): BlendPicks {
  if (lens === null) return NOTHING_PICKED;
  if (typeof lens !== "string") return picksFromParts(blendOf(lens.parts.flatMap((id) => partPicked(id) ?? [])).picked);
  const builtin = LENSES.find(({ id }) => id === lens);
  return builtin === undefined ? NOTHING_PICKED : picksFromLens(builtin);
}

export function withPick(picks: BlendPicks, kind: PartKind, lensId: string | null): BlendPicks {
  const { [kind]: _was, ...others } = picks;
  return lensId === null ? others : { ...others, [kind]: lensId };
}

export interface GridSaid {
  parts: PartPicked[];
  blend: LensBlend | null;
  tokens: number;
  drop: PartPicked | null;
  clashes: string[];
}

const partsOf = (picks: BlendPicks): PartPicked[] =>
  PART_KINDS.flatMap(({ id: kind }) => {
    const lensId = picks[kind];
    return lensId === undefined ? [] : (partPicked(`${lensId}.${kind}`) ?? []);
  });

const clashWorded = (clash: string): string => `${clash}. Claude will follow the groove.`;

export function gridSaid(picks: BlendPicks): GridSaid {
  const parts = partsOf(picks);
  if (parts.length === 0) return { parts, blend: null, tokens: 0, drop: null, clashes: [] };
  const tokens = blendTokens(parts);
  const over = tokens > BLEND_LIMIT;
  return {
    parts,
    blend: over ? null : { name: blendNamed(parts), parts: parts.map(partIdOf) },
    tokens,
    drop: over ? partToDrop(parts) : null,
    clashes: clashesBetween(parts).map(clashWorded),
  };
}

export function costWorded({ parts, tokens, drop }: GridSaid): string {
  if (parts.length === 0) return "Pick a part in any row to start a blend.";
  const cost = `About ${tokens.toLocaleString("en-US")} tokens of ${BLEND_LIMIT}.`;
  return drop === null ? cost : `${cost} Too many: drop ${partNamed(drop)} to fit.`;
}
