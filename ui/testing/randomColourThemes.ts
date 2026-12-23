import { CONTRASTS, COLOUR_THEME_NUMBERS, type ColourTheme, type ColourThemeNumber } from "../themes/colourTheme";

const BOLDER_ONE_IN = 7;

export function randomColourTheme(random: () => number): ColourTheme {
  const numbers = Object.fromEntries(COLOUR_THEME_NUMBERS.map(({ number, from, to }) => [number, from + Math.floor(random() * (to - from + 1))])) as Record<ColourThemeNumber, number>;
  return { ...numbers, contrast: CONTRASTS[random() * BOLDER_ONE_IN < 1 ? 1 : 0] };
}
