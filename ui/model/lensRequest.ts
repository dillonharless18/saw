import type { ProjectLens } from "../bridge";
import {
  BLEND_ID,
  BLEND_LIMIT,
  blendNamed,
  blendOf,
  blendTokens,
  clashesOf,
  LENS_SET_ASIDE,
  LENSES,
  lensBlock,
  lensOf,
  NO_LENS,
  partIdOf,
  partPicked,
  partToDrop,
  PART_KINDS,
  type Blended,
  type PartKind,
  type PartPicked,
} from "./lenses";
import type { Checked } from "./toolRequests";

export const NO_LENS_WORD = "none";

export interface LensAsked {
  lens: ProjectLens;
  notes: string[];
}

const LENS_IDS = LENSES.map(({ id }) => id);

const partIdsOf = (lens: (typeof LENSES)[number]): string => lens.parts.map((part) => `${lens.id}.${part.kind}`).join(", ");

function lensesWith(kind: PartKind): string {
  const having = LENSES.filter((lens) => lens.parts.some((part) => part.kind === kind)).map(({ id }) => id);
  const lacking = LENS_IDS.filter((id) => !having.includes(id));
  if (lacking.length === 0) return "all";
  return lacking.length < having.length ? `all but ${lacking.join(" ")}` : having.join(" ");
}

export const PARTS_LISTED = PART_KINDS.map(({ id }) => `${id}: ${lensesWith(id)}`).join("; ");

function notAPart(id: string): string {
  const lens = LENSES.find((each) => each.id === id.split(".")[0]);
  return lens === undefined
    ? `"${id}" is not a part: parts are <lens>.<kind>, and the lenses are ${LENS_IDS.join(", ")}.`
    : `"${id}" is not a part: ${lens.name}'s parts are ${partIdsOf(lens)}.`;
}

const replacedNote = ([was, by]: Blended["replaced"][number]): string => `${partIdOf(by)} replaced ${partIdOf(was)}: a blend has one part of each kind.`;

function blendAsked(ids: readonly string[]): Checked<LensAsked> {
  if (ids.length === 0) return { refusal: `A blend needs at least one part, such as jazz.harmony.` };
  const unknown = ids.filter((id) => partPicked(id) === undefined);
  if (unknown.length > 0) return { refusal: unknown.map(notAPart).join(" ") };
  const { picked, replaced } = blendOf(ids.map((id) => partPicked(id) as PartPicked));
  const tokens = blendTokens(picked);
  if (tokens > BLEND_LIMIT) {
    return { refusal: `This blend comes to about ${tokens} tokens, over the ${BLEND_LIMIT} a blend may have: drop ${partIdOf(partToDrop(picked))} and set it again.` };
  }
  return { request: { lens: { name: blendNamed(picked), parts: picked.map(partIdOf) }, notes: [...replaced.map(replacedNote), ...clashesOf(picked)] } };
}

const isTextList = (value: unknown): value is string[] => Array.isArray(value) && value.every((each) => typeof each === "string");

export function lensAsked(input: unknown): Checked<LensAsked> {
  const { lens, parts = [] } = (input ?? {}) as { lens?: unknown; parts?: unknown };
  if (!isTextList(parts)) return { refusal: `parts must be a list of parts such as "jazz.harmony", or [].` };
  if (lens === BLEND_ID) return blendAsked(parts);
  if (parts.length > 0) return { refusal: `parts are for a blend: set lens to "${BLEND_ID}" to use them, or send parts as [].` };
  if (lens === NO_LENS_WORD) return { request: { lens: null, notes: [] } };
  if (typeof lens === "string" && LENS_IDS.includes(lens)) return { request: { lens, notes: [] } };
  return { refusal: `lens must be one of: ${LENS_IDS.join(", ")}, "${BLEND_ID}", or "${NO_LENS_WORD}".` };
}

export function lensTold({ lens, notes }: LensAsked): string {
  const now = lensOf(lens);
  if (now === NO_LENS) return LENS_SET_ASIDE;
  const said = now.id === BLEND_ID ? `a blend: ${now.name}` : now.name;
  return [`The project's lens is now ${said}:\n${lensBlock(now)}`, ...notes].join("\n");
}
