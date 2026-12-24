import { useLayoutEffect, useMemo, useState } from "react";

import type { Bridge } from "./bridge";
import { showColours, sideOnPage, sidesReadyNow } from "./themes/coloursOnPage";
import { SIDES } from "./themes/tokens";
import { coloursNamed, GALLERY, SAWS_OWN_COLOURS, type GalleryColourTheme } from "./themes/gallery";
import { yoursInGallery, type YourColourTheme } from "./themes/yours";
import { useFailureInConsole, useKeptForSaw, type KeptForSaw } from "./useKeptForSaw";

export type ColourThemeBridge = Pick<Bridge, "colourTheme" | "onColourTheme" | "yourColourThemes" | "onYourColourThemes">;

export type TryColoursOn = (colours: GalleryColourTheme | null) => void;

const KEPT_COLOUR_THEME: KeptForSaw<ColourThemeBridge, string> = {
  read: (bridge) => bridge.colourTheme(),
  listen: (bridge, heard) => bridge.onColourTheme(heard),
  couldNotRead: "SAW could not read its colour theme",
};

const KEPT_YOUR_COLOUR_THEMES: KeptForSaw<ColourThemeBridge, YourColourTheme[]> = {
  read: (bridge) => bridge.yourColourThemes(),
  listen: (bridge, heard) => bridge.onYourColourThemes(heard),
  couldNotRead: "SAW could not read your colour themes",
};

const NONE_OF_YOURS: YourColourTheme[] = [];

export function useKeptColourTheme(bridge: ColourThemeBridge): { colourTheme: string | null; failed: string | null } {
  const { value, failed } = useKeptForSaw(bridge, KEPT_COLOUR_THEME);
  return { colourTheme: value, failed };
}

export interface EveryColourTheme {
  yours: YourColourTheme[];
  every: readonly GalleryColourTheme[];
  failed: string | null;
}

export function useEveryColourTheme(bridge: ColourThemeBridge): EveryColourTheme {
  const { value, failed } = useKeptForSaw(bridge, KEPT_YOUR_COLOUR_THEMES);
  const yours = value ?? NONE_OF_YOURS;
  const every = useMemo(() => [...GALLERY, ...yoursInGallery(yours)], [yours]);
  return { yours, every, failed };
}

export function useColourTheme(bridge: ColourThemeBridge): TryColoursOn {
  const { colourTheme: kept, failed } = useKeptColourTheme(bridge);
  const { every, failed: yoursFailed } = useEveryColourTheme(bridge);
  const [triedOn, setTriedOn] = useState<GalleryColourTheme | null>(null);
  useFailureInConsole(failed);
  useFailureInConsole(yoursFailed);
  const shown = triedOn ?? coloursNamed(kept ?? SAWS_OWN_COLOURS.name, every);
  useLayoutEffect(() => {
    const readyNow = sidesReadyNow(shown.theme, sideOnPage(document));
    showColours(document, shown, readyNow);
    if (readyNow.length === SIDES.length) return;
    const timer = window.setTimeout(() => showColours(document, shown), 0);
    return () => window.clearTimeout(timer);
  }, [shown]);
  useLayoutEffect(() => () => showColours(document, SAWS_OWN_COLOURS), []);
  return setTriedOn;
}
