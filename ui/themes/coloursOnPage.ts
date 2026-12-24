import type { ColourTheme } from "./colourTheme";
import type { GalleryColourTheme } from "./gallery";
import { COLOUR_TOKENS, SIDES, type ColourTokens, type Side } from "./tokens";
import { workedOutOnce } from "./workedOut";

const OPENS: Record<Side, string> = { dark: ":root {", light: ':root[data-theme="light"] {' };
const STYLE_ID = "saw-colours";

const block = (side: Side, tokens: ColourTokens) => [OPENS[side], ...COLOUR_TOKENS.map((token) => `  ${token}: ${tokens[token]};`), "}"].join("\n");

export const coloursStylesheet = (theme: ColourTheme | null): string => (theme === null ? "" : SIDES.map((side) => block(side, workedOutOnce(theme, side).tokens)).join("\n\n"));

export function putColoursOnPage(page: Document, theme: ColourTheme | null): void {
  const sheet = coloursStylesheet(theme);
  const already = page.getElementById(STYLE_ID);
  if (sheet === "") {
    already?.remove();
    return;
  }
  const style = already ?? page.head.appendChild(Object.assign(page.createElement("style"), { id: STYLE_ID }));
  style.textContent = sheet;
}

export function showColours(page: Document, { name, theme }: GalleryColourTheme): void {
  putColoursOnPage(page, theme);
  if (theme === null) delete page.documentElement.dataset.colourTheme;
  else page.documentElement.dataset.colourTheme = name;
}
