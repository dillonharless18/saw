import { NEW_NOTE_VELOCITY } from "../pianoRoll/editing";
import { proposedVelocityAlpha, velocityAlpha } from "../pianoRoll/rollPicture";
import { hexToOklch, hueDistance, oklabDistance, seenWith, VISIONS } from "./colour";

export const BOLDLY_READABLE = 12;
export const EASILY_READABLE = 7;
export const READABLE = 4.5;
export const VISIBLE = 3;
export const COUNTABLE = 2;
export const SET_APART_FROM_ITS_GROUND = 1.2;

export const APART = 0.07;
export const PLAINLY_APART = 0.14;
export const KEPT_CLEAR_DEGREES = 17;
const GREY_UNDER_CHROMA = 0.04;

export const NOTE_AS_DRAWN = velocityAlpha(NEW_NOTE_VELOCITY);
export const PROPOSED_AS_DRAWN = proposedVelocityAlpha(NEW_NOTE_VELOCITY);
export const LIT_SWITCH_SHARE = 0.22;
export const KICK_SHELL_SHARE = 0.7;

export const leastApart = (one: string, other: string): number =>
  Math.min(oklabDistance(one, other), ...VISIONS.map((vision) => oklabDistance(seenWith(one, vision), seenWith(other, vision))));

const NO_HUE_IN_COMMON = 180;

export function huesApart(one: string, other: string): number {
  const a = hexToOklch(one);
  const b = hexToOklch(other);
  return a.c < GREY_UNDER_CHROMA || b.c < GREY_UNDER_CHROMA ? NO_HUE_IN_COMMON : hueDistance(a.h, b.h);
}
