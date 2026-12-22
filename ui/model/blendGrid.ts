import type { LensBlend, ProjectLens } from "../bridge";
import {
  BLEND_LIMIT,
  blendNamed,
  blendOf,
  blendTokens,
  clashesBetween,
  LENSES,
  partIdOf,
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

export const picksFromProject = (lens: ProjectLens): BlendPicks =>
  lens === null || typeof lens === "string" ? NOTHING_PICKED : picksFromParts(blendOf(lens.parts.flatMap((id) => partPicked(id) ?? [])).picked);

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
