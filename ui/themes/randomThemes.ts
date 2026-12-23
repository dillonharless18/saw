import { CONTRASTS, THEME_NUMBERS, type ColourTheme, type ThemeNumber } from "./colourTheme";

const BOLDER_ONE_IN = 7;

export function randomTheme(random: () => number): ColourTheme {
  const numbers = Object.fromEntries(THEME_NUMBERS.map(({ number, from, to }) => [number, from + Math.floor(random() * (to - from + 1))])) as Record<ThemeNumber, number>;
  return { ...numbers, contrast: CONTRASTS[random() * BOLDER_ONE_IN < 1 ? 1 : 0] };
}
