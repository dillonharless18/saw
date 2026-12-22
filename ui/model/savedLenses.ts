import type { LensBlend, ProjectLens, SavedLensesRead } from "../bridge";
import { messageOf } from "../errors";
import { BLEND_ID, LENSES, NO_LENS_WORD, partPicked } from "./lenses";
import type { Question } from "./questions";
import type { Checked } from "./toolRequests";

export const LONGEST_SAVED_NAME = 60;

const comparable = (name: string): string => name.trim().toLowerCase();

const RESERVED = [BLEND_ID, NO_LENS_WORD, "no lens"];

export const savedNamed = (saved: readonly LensBlend[], name: string): LensBlend | undefined =>
  saved.find((each) => comparable(each.name) === comparable(name));

export function nameRefusal(name: string, saved: readonly LensBlend[]): string | null {
  const trimmed = name.trim();
  if (trimmed === "") return "A saved lens needs a name.";
  if (trimmed.length > LONGEST_SAVED_NAME) return `A saved lens's name is up to ${LONGEST_SAVED_NAME} characters.`;
  const builtin = LENSES.find((lens) => comparable(lens.name) === comparable(trimmed) || lens.id === comparable(trimmed));
  if (builtin !== undefined) return `"${trimmed}" is a built-in lens's name: pick another.`;
  if (RESERVED.includes(comparable(trimmed))) return `"${trimmed}" is a word SAW keeps for itself: pick another name.`;
  if (savedNamed(saved, trimmed) !== undefined) return `You already have a saved lens named "${trimmed}": pick another name, or rename that one first.`;
  return null;
}

export function withSaved(saved: readonly LensBlend[], lens: LensBlend): Checked<LensBlend[]> {
  const refusal = nameRefusal(lens.name, saved);
  return refusal === null ? { request: [...saved, { name: lens.name.trim(), parts: [...lens.parts] }] } : { refusal };
}

export const notSaved = (name: string): string => `There is no saved lens named "${name}".`;

export function renamed(saved: readonly LensBlend[], from: string, to: string): Checked<LensBlend[]> {
  const was = savedNamed(saved, from);
  if (was === undefined) return { refusal: notSaved(from) };
  const others = saved.filter((each) => each !== was);
  const refusal = nameRefusal(to, others);
  return refusal === null ? { request: saved.map((each) => (each === was ? { ...each, name: to.trim() } : each)) } : { refusal };
}

export function withoutSaved(saved: readonly LensBlend[], name: string): Checked<LensBlend[]> {
  const was = savedNamed(saved, name);
  return was === undefined ? { refusal: notSaved(name) } : { request: saved.filter((each) => each !== was) };
}

export const droppedParts = (lens: LensBlend): string[] => lens.parts.filter((id) => partPicked(id) === undefined);

export const droppedWorded = (dropped: readonly string[]): string =>
  `${dropped.join(", ")} ${dropped.length === 1 ? "is" : "are"} left out: no lens has ${dropped.length === 1 ? "that part" : "those parts"} now.`;

export function savedCopy(lens: LensBlend): LensBlend | null {
  const parts = lens.parts.filter((id) => partPicked(id) !== undefined);
  return parts.length === 0 ? null : { name: lens.name, parts };
}

const sameParts = (a: readonly string[], b: readonly string[]): boolean => a.length === b.length && a.every((id, at) => id === b[at]);

export function isInUse(project: ProjectLens, lens: LensBlend): boolean {
  const copy = savedCopy(lens);
  return copy !== null && project !== null && typeof project !== "string" && project.name === copy.name && sameParts(project.parts, copy.parts);
}

function listedLine(lens: LensBlend): string {
  const dropped = droppedParts(lens);
  const kept = lens.parts.filter((id) => !dropped.includes(id));
  return `"${lens.name}": ${kept.join(", ") || "no parts left"}${dropped.length > 0 ? `. ${droppedWorded(dropped)}` : ""}`;
}

export const savedListed = (saved: readonly LensBlend[]): string =>
  saved.length === 0 ? "The user has no saved lenses." : ["The user's saved lenses:", ...saved.map(listedLine)].join("\n");

export const DELETE_IT = "Delete";

export const deleteQuestion = (name: string): Question => ({
  question: `Delete your saved lens "${name}"? Projects using it keep their copy.`,
  choices: [
    { label: DELETE_IT, line: "It leaves the Lens menu of every project.", recommended: false },
    { label: "Keep it", line: "Nothing changes.", recommended: false },
  ],
});

export const RENAME_IT = "Rename";

export const renameQuestion = (from: string, to: string): Question => ({
  question: `Rename your saved lens "${from}" to "${to}"? Projects using it keep their copy under its old name.`,
  choices: [
    { label: RENAME_IT, line: `It shows as "${to}" in the Lens menu of every project.`, recommended: false },
    { label: "Keep the name", line: "Nothing changes.", recommended: false },
  ],
});

export const START_NEW = "Start a new list";

export const startNewQuestion = (said: string): Question => ({
  question: `${said} Start a new list?`,
  choices: [
    { label: START_NEW, line: "The damaged file is kept beside the new list, under a new name.", recommended: false },
    { label: "Leave it", line: "Nothing changes.", recommended: false },
  ],
});

export const unreadable = (error: unknown): SavedLensesRead => ({ lenses: [], trouble: { cause: "unreadable", said: messageOf(error) } });
