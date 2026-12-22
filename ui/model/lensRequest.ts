import type { LensBlend, ProjectLens } from "../bridge";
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
  NO_LENS_WORD,
  partIdOf,
  partPicked,
  partToDrop,
  PART_KINDS,
  type Blended,
  type PartKind,
} from "./lenses";
import { droppedParts, droppedWorded, savedCopy, savedNamed } from "./savedLenses";
import { isOneOf, type Checked } from "./toolRequests";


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

export interface BlendChecked {
  blend: LensBlend;
  notes: string[];
}

export function blendChecked(ids: readonly string[]): Checked<BlendChecked> {
  if (ids.length === 0) return { refusal: `A blend needs at least one part, such as jazz.harmony.` };
  const unknown = ids.filter((id) => partPicked(id) === undefined);
  if (unknown.length > 0) return { refusal: unknown.map(notAPart).join(" ") };
  const { picked, replaced } = blendOf(ids.flatMap((id) => partPicked(id) ?? []));
  const tokens = blendTokens(picked);
  if (tokens > BLEND_LIMIT) {
    return { refusal: `This blend comes to about ${tokens} tokens, over the ${BLEND_LIMIT} a blend may have: drop ${partIdOf(partToDrop(picked))} and set it again.` };
  }
  return { request: { blend: { name: blendNamed(picked), parts: picked.map(partIdOf) }, notes: [...replaced.map(replacedNote), ...clashesOf(picked)] } };
}

function blendAsked(ids: readonly string[]): Checked<LensAsked> {
  const checked = blendChecked(ids);
  return "refusal" in checked ? checked : { request: { lens: checked.request.blend, notes: checked.request.notes } };
}

function savedAsked(lens: LensBlend): Checked<LensAsked> {
  const copy = savedCopy(lens);
  if (copy === null) return { refusal: `None of "${lens.name}"'s parts exist now, so it can't be used: ${droppedWorded(lens.parts)}` };
  const dropped = droppedParts(lens);
  return { request: { lens: copy, notes: dropped.length > 0 ? [droppedWorded(dropped)] : [] } };
}

const isTextList = (value: unknown): value is string[] => Array.isArray(value) && value.every((each) => typeof each === "string");

export function lensAsked(input: unknown, saved: readonly LensBlend[]): Checked<LensAsked> {
  const { lens, parts = [] } = (input ?? {}) as { lens?: unknown; parts?: unknown };
  if (!isTextList(parts)) return { refusal: `parts must be a list of parts such as "jazz.harmony", or [].` };
  if (lens === BLEND_ID) return blendAsked(parts);
  if (parts.length > 0) return { refusal: `parts are for a blend: set lens to "${BLEND_ID}" to use them, or send parts as [].` };
  if (lens === NO_LENS_WORD) return { request: { lens: null, notes: [] } };
  if (typeof lens === "string" && LENS_IDS.includes(lens)) return { request: { lens, notes: [] } };
  const savedLens = typeof lens === "string" ? savedNamed(saved, lens) : undefined;
  if (savedLens !== undefined) return savedAsked(savedLens);
  const savedNames = saved.map(({ name }) => `"${name}"`);
  return { refusal: `lens must be one of: ${[...LENS_IDS, ...savedNames].join(", ")}, "${BLEND_ID}", or "${NO_LENS_WORD}".` };
}

export function lensTold({ lens, notes }: LensAsked): string {
  const now = lensOf(lens);
  if (now === NO_LENS) return LENS_SET_ASIDE;
  const said = now.id === BLEND_ID ? `a blend: ${now.name}` : now.name;
  return [`The project's lens is now ${said}:\n${lensBlock(now)}`, ...notes].join("\n");
}

export const SAVE_LENS_OPERATIONS = ["list", "save", "rename", "delete", "start_new"] as const;

export type SaveLensAsked =
  | { operation: "list" }
  | { operation: "start_new" }
  | { operation: "save"; lens: LensBlend; notes: string[] }
  | { operation: "rename"; name: string; to: string }
  | { operation: "delete"; name: string };

const isText = (value: unknown): value is string => typeof value === "string";

export function saveLensAsked(input: unknown): Checked<SaveLensAsked> {
  const { operation, name = "", to = "", parts = [] } = (input ?? {}) as Record<string, unknown>;
  if (!isOneOf(SAVE_LENS_OPERATIONS, operation)) return { refusal: `operation must be one of ${SAVE_LENS_OPERATIONS.map((each) => `"${each}"`).join(", ")}.` };
  if (!isText(name) || !isText(to)) return { refusal: "name and to must be text." };
  if (operation === "list" || operation === "start_new") return { request: { operation } };
  if (name.trim() === "") return { refusal: `${operation} needs the saved lens's name.` };
  if (operation === "rename") return { request: { operation, name, to } };
  if (operation === "delete") return { request: { operation, name } };
  if (!Array.isArray(parts) || !parts.every(isText)) return { refusal: `parts must be a list of parts such as "jazz.harmony".` };
  const checked = blendChecked(parts);
  if ("refusal" in checked) return checked;
  const { blend, notes } = checked.request;
  return { request: { operation, lens: { name, parts: blend.parts }, notes } };
}
