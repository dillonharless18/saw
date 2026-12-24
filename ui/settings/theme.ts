export const THEMES = ["system", "light", "dark"] as const;

export type Theme = (typeof THEMES)[number];

export type ShownTheme = Exclude<Theme, "system">;

export const THEME_AS_BUILT: Theme = "system";

export const THEME_LABELS: Record<Theme, string> = { system: "Follow My Mac", light: "Light", dark: "Dark" };

export const isTheme = (value: unknown): value is Theme => THEMES.some((theme) => theme === value);

export function shownTheme(theme: Theme, systemIsLight: boolean): ShownTheme {
  if (theme !== "system") return theme;
  return systemIsLight ? "light" : "dark";
}

const THEME_WORDS: Record<Theme, string> = {
  system: "System, following macOS's light or dark appearance",
  light: THEME_LABELS.light,
  dark: THEME_LABELS.dark,
};

export const themeAskedInWords = (theme: Theme) => `SAW's brightness is set to ${THEME_WORDS[theme]}, kept for SAW as a whole and not an undo step`;
