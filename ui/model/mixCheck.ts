import { WHOLE_TRACK } from "./barRange";
import { invalidInput, type Checked } from "./toolRequests";

export const MIX_TARGETS = ["streaming", "broadcast", "k20", "k14", "k12"] as const;
export type MixTarget = (typeof MIX_TARGETS)[number];

export interface MixCheckAsked {
  startBar: number;
  endBar: number;
  target: MixTarget;
}

const isBar = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= WHOLE_TRACK;
const isTarget = (value: unknown): value is MixTarget => MIX_TARGETS.some((target) => target === value);

export function mixCheckAsked(input: unknown): Checked<MixCheckAsked> {
  const { start_bar: startBar, end_bar: endBar, target } = (input ?? {}) as Record<string, unknown>;
  if (!isBar(startBar) || !isBar(endBar)) return invalidInput("start_bar and end_bar must be bars counted from 1, or both 0 for the whole song.");
  if ((startBar === WHOLE_TRACK) !== (endBar === WHOLE_TRACK)) return invalidInput("give both start_bar and end_bar, or both 0 for the whole song.");
  if (endBar < startBar) return invalidInput("end_bar must not come before start_bar.");
  if (!isTarget(target)) return invalidInput(`target must be one of: ${MIX_TARGETS.join(", ")}.`);
  return { request: { startBar, endBar, target } };
}
