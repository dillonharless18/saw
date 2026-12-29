import { useMemo } from "react";

import type { Bridge } from "./bridge";
import { useKeptSwitch, type KeptSwitch } from "./settings/useKeptSwitch";

export type VelocityAsYouDragBridge = Pick<Bridge, "velocityAsYouDrag" | "setVelocityAsYouDrag" | "onVelocityAsYouDrag">;

const ON_AT_FIRST = true;

export const velocityAsYouDragKept = (bridge: VelocityAsYouDragBridge): KeptSwitch => ({
  read: () => bridge.velocityAsYouDrag(),
  write: (on) => bridge.setVelocityAsYouDrag(on),
  heard: (callback) => bridge.onVelocityAsYouDrag(callback),
});

export function useVelocityAsYouDrag(bridge: VelocityAsYouDragBridge): boolean {
  const kept = useMemo(() => velocityAsYouDragKept(bridge), [bridge]);
  return useKeptSwitch(kept).on ?? ON_AT_FIRST;
}
