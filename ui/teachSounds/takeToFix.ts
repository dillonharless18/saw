import type { TakeHitView } from "../bridge";
import { padShown } from "./teaching";
import { hitsShown } from "./teachingViews";

const TAKE_LEAD_SECONDS = 0.15;
const TAKE_TAIL_SECONDS = 0.35;

export interface PlacedTakeHit extends TakeHitView {
  hit: number;
}

export function takeHitsPlaced(hits: readonly TakeHitView[]): { hits: PlacedTakeHit[]; length: number } {
  const placed = hits.map((each, hit) => ({ ...each, hit, seconds: each.seconds + TAKE_LEAD_SECONDS }));
  const last = Math.max(0, ...placed.map((each) => each.seconds));
  return { hits: placed, length: last + TAKE_TAIL_SECONDS };
}

export function takeHitShownName(hit: Pick<PlacedTakeHit, "hit" | "pad" | "unclear">): string {
  return `Hit ${hit.hit + 1}, ${padShown(hit.pad)}${hit.unclear ? ", unclear" : ""}`;
}

export function takeWords(hits: readonly Pick<TakeHitView, "unclear">[]): string {
  const unclear = hits.filter((hit) => hit.unclear).length;
  const teach = "Drag a hit to the drum it should play, or right-click it: SAW learns the sound. When you close this window, SAW asks whether to apply what you taught to this take.";
  if (unclear === 0) return `Every hit matches a sound now. ${teach}`;
  const which = unclear === 1 ? "1 hit didn't clearly match a sound and has" : `${unclear} of ${hitsShown(hits.length)} didn't clearly match a sound and have`;
  return `${which} a dashed edge. ${teach}`;
}
