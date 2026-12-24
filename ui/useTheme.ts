import { useEffect, useLayoutEffect, useState } from "react";

import type { Bridge } from "./bridge";
import { shownTheme, THEME_AS_BUILT, type ShownTheme, type Theme } from "./settings/theme";
import { useKeptForSaw, type KeptForSaw } from "./useKeptForSaw";

export type ThemeBridge = Pick<Bridge, "theme" | "onTheme">;

const MACOS_IS_LIGHT = "(prefers-color-scheme: light)";

const macosLooks = () => window.matchMedia?.(MACOS_IS_LIGHT);

const KEPT_THEME: KeptForSaw<ThemeBridge, Theme> = {
  read: (bridge) => bridge.theme(),
  listen: (bridge, heard) => bridge.onTheme(heard),
  couldNotRead: "SAW could not read its theme",
};

export function useKeptTheme(bridge: ThemeBridge): { theme: Theme | null; failed: string | null } {
  const { value, failed } = useKeptForSaw(bridge, KEPT_THEME);
  return { theme: value, failed };
}

function useMacosIsLight(): boolean {
  const [light, setLight] = useState(() => macosLooks()?.matches ?? false);
  useEffect(() => {
    const query = macosLooks();
    if (!query) return;
    const onChange = () => setLight(query.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);
  return light;
}

export function useShownTheme(bridge: ThemeBridge): { shown: ShownTheme; failed: string | null } {
  const { theme: kept, failed } = useKeptTheme(bridge);
  const macosIsLight = useMacosIsLight();
  return { shown: shownTheme(kept ?? THEME_AS_BUILT, macosIsLight), failed };
}

export function useTheme(bridge: ThemeBridge): void {
  const { shown, failed } = useShownTheme(bridge);
  useEffect(() => {
    if (failed !== null) console.error(failed);
  }, [failed]);
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = shown;
  }, [shown]);
  useLayoutEffect(
    () => () => {
      delete document.documentElement.dataset.theme;
    },
    [],
  );
}
