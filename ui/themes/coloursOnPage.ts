import type { ColourTheme } from "./colourTheme";
import type { GalleryColourTheme } from "./gallery";
import { COLOUR_TOKENS, SIDES, type ColourTokens, type Side } from "./tokens";
import { alreadyWorkedOut, workedOutOnce } from "./workedOut";

const OPENS: Record<Side, string> = { dark: ":root {", light: ':root[data-theme="light"] {' };
const STYLE_ID = "saw-colours";

const block = (side: Side, tokens: ColourTokens) => [OPENS[side], ...COLOUR_TOKENS.map((token) => `  ${token}: ${tokens[token]};`), "}"].join("\n");

export const coloursStylesheet = (theme: ColourTheme | null, sides: readonly Side[] = SIDES): string =>
  theme === null ? "" : sides.map((side) => block(side, workedOutOnce(theme, side).tokens)).join("\n\n");

export const sideOnPage = (page: Document): Side => (page.documentElement.dataset.theme === "light" ? "light" : "dark");

export const sidesReadyNow = (theme: ColourTheme | null, shownFirst: Side): Side[] =>
  theme === null ? [...SIDES] : SIDES.filter((side) => side === shownFirst || alreadyWorkedOut(theme, side) !== null);

export function putColoursOnPage(page: Document, theme: ColourTheme | null, sides: readonly Side[] = SIDES): void {
  const sheet = coloursStylesheet(theme, sides);
  const already = page.getElementById(STYLE_ID);
  if (sheet === "") {
    already?.remove();
    return;
  }
  const style = already ?? page.head.appendChild(Object.assign(page.createElement("style"), { id: STYLE_ID }));
  style.textContent = sheet;
}

export function showColours(page: Document, { name, theme }: GalleryColourTheme, sides: readonly Side[] = SIDES): void {
  putColoursOnPage(page, theme, sides);
  if (theme === null) delete page.documentElement.dataset.colourTheme;
  else page.documentElement.dataset.colourTheme = name;
}
