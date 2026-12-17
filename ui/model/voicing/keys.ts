import type { ProjectView } from "../../bridge";
import { invalidInput, type Checked } from "../toolRequests";
import { letterClassOf, pitchClassOf } from "./pitches";
import { MAJOR_THIRD, MINOR_THIRD, type Key } from "./rewrites";

const PROJECT_KEY = "";
const KEY_NAME = /^([A-G])(#|b|)(m?)$/;

export const isKeyAsked = (key: unknown): key is string => typeof key === "string" && (key === PROJECT_KEY || KEY_NAME.test(key.trim()));

export const KEY_REFUSAL = 'key must be a key such as C, Bb or F#m (m for minor), or "" for the project\'s key.';

export function keyOf(project: ProjectView, asked: string): Checked<Key> {
  if (asked === PROJECT_KEY) {
    if (!project.key) return invalidInput("the project has no key set; name one, such as C or Am.");
    const { root, pitchClasses } = project.key;
    const has = (interval: number) => pitchClasses.includes(pitchClassOf(root + interval));
    return { request: { tonic: root, minor: has(MINOR_THIRD) && !has(MAJOR_THIRD) } };
  }
  const named = KEY_NAME.exec(asked.trim());
  if (!named) return invalidInput(KEY_REFUSAL);
  const [, letter, accidental, minor] = named;
  return { request: { tonic: letterClassOf(letter, accidental), minor: minor === "m" } };
}
