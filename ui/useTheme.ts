import { useEffect, useLayoutEffect, useState } from "react";

import type { Bridge } from "./bridge";
import { messageOf } from "./errors";
import { shownTheme, THEME_AS_BUILT, type Theme } from "./settings/theme";

export type ThemeBridge = Pick<Bridge, "theme" | "onTheme">;

const MACOS_IS_LIGHT = "(prefers-color-scheme: light)";

const macosLooks = () => window.matchMedia?.(MACOS_IS_LIGHT);

export function useKeptTheme(bridge: ThemeBridge): { theme: Theme | null; failed: string | null } {
  const [theme, setTheme] = useState<Theme | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    let heard = false;
    const stop = bridge.onTheme((now) => {
      heard = true;
      setTheme(now);
    });
    bridge.theme().then(
      (kept) => {
        if (!heard) setTheme(kept);
      },
      (why: unknown) => setFailed(`SAW could not read its theme: ${messageOf(why)}`),
    );
    return stop;
  }, [bridge]);
  return { theme, failed };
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

export function useTheme(bridge: ThemeBridge): void {
  const { theme: kept, failed } = useKeptTheme(bridge);
  const theme = kept ?? THEME_AS_BUILT;
  useEffect(() => {
    if (failed !== null) console.error(failed);
  }, [failed]);
  const macosIsLight = useMacosIsLight();
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = shownTheme(theme, macosIsLight);
  }, [theme, macosIsLight]);
  useLayoutEffect(
    () => () => {
      delete document.documentElement.dataset.theme;
    },
    [],
  );
}
