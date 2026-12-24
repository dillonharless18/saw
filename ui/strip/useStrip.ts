import type { Bridge } from "../bridge";
import { useFailureInConsole, useKeptForSaw, type KeptForSaw } from "../useKeptForSaw";
import { stripArranged, stripKept, type StripArranged, type StripKept } from "./stripChoice";

export type StripBridge = Pick<Bridge, "strip" | "setStrip" | "onStrip">;

const KEPT_STRIP: KeptForSaw<StripBridge, StripKept> = {
  read: (bridge) => bridge.strip(),
  listen: (bridge, heard) => bridge.onStrip(heard),
  couldNotRead: "SAW could not read which icons the strip shows",
};

const NOTHING_KEPT: StripKept = [];

export interface Strip {
  readonly arranged: StripArranged;
  readonly arrange: (arranged: StripArranged) => void;
}

export function useStrip(bridge: StripBridge): Strip {
  const { value, failed } = useKeptForSaw(bridge, KEPT_STRIP);
  useFailureInConsole(failed);
  return {
    arranged: stripArranged(value ?? NOTHING_KEPT),
    arrange: (arranged) => {
      bridge.setStrip(stripKept(arranged)).catch((why: unknown) => console.error("SAW could not keep the strip as arranged:", why));
    },
  };
}
