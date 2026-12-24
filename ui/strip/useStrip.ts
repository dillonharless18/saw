import { useState } from "react";

import type { Bridge } from "../bridge";
import { useFailureInConsole, useKeptForSaw, type KeptForSaw } from "../useKeptForSaw";
import { sameKept, stripArranged, stripKept, type StripArranged, type StripKept } from "./stripChoice";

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

export const waitingFor = (kept: StripKept | null, sent: StripArranged | null): StripArranged | null =>
  sent === null || (kept !== null && sameKept(kept, stripKept(sent))) ? null : sent;

export function useStrip(bridge: StripBridge): Strip {
  const { value, failed } = useKeptForSaw(bridge, KEPT_STRIP);
  const [sent, setSent] = useState<StripArranged | null>(null);
  useFailureInConsole(failed);
  const waiting = waitingFor(value, sent);
  if (waiting !== sent) setSent(waiting);
  return {
    arranged: waiting ?? stripArranged(value ?? NOTHING_KEPT),
    arrange: (arranged) => {
      setSent(arranged);
      bridge.setStrip(stripKept(arranged)).catch((why: unknown) => {
        setSent(null);
        console.error("SAW could not keep the strip as arranged:", why);
      });
    },
  };
}
