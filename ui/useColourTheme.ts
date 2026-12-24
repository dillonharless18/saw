import { useEffect, useLayoutEffect, useState } from "react";

import type { Bridge } from "./bridge";
import { showColours } from "./themes/coloursOnPage";
import { coloursNamed, SAWS_OWN_COLOURS } from "./themes/gallery";
import { useKeptForSaw, type KeptForSaw } from "./useKeptForSaw";

export type ColourThemeBridge = Pick<Bridge, "colourTheme" | "onColourTheme">;

export type TryColoursOn = (name: string | null) => void;

const KEPT_COLOUR_THEME: KeptForSaw<ColourThemeBridge, string> = {
  read: (bridge) => bridge.colourTheme(),
  listen: (bridge, heard) => bridge.onColourTheme(heard),
  couldNotRead: "SAW could not read its colour theme",
};

export function useKeptColourTheme(bridge: ColourThemeBridge): { colourTheme: string | null; failed: string | null } {
  const { value, failed } = useKeptForSaw(bridge, KEPT_COLOUR_THEME);
  return { colourTheme: value, failed };
}

export function useColourTheme(bridge: ColourThemeBridge): TryColoursOn {
  const { colourTheme: kept, failed } = useKeptColourTheme(bridge);
  const [triedOn, setTriedOn] = useState<string | null>(null);
  useEffect(() => {
    if (failed !== null) console.error(failed);
  }, [failed]);
  const shown = triedOn ?? kept ?? SAWS_OWN_COLOURS.name;
  useLayoutEffect(() => {
    showColours(document, coloursNamed(shown));
  }, [shown]);
  useLayoutEffect(() => () => showColours(document, SAWS_OWN_COLOURS), []);
  return setTriedOn;
}
