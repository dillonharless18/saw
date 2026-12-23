import type { ColourTheme } from "./colourTheme";
import { coloursOf } from "./coloursOf";
import { COLOUR_TOKENS, SIDES, type ColourTokens, type Side } from "./tokens";

const OPENS: Record<Side, string> = { dark: ":root {", light: ':root[data-theme="light"] {' };
const STYLE_ID = "saw-colours";

const block = (side: Side, tokens: ColourTokens) => [OPENS[side], ...COLOUR_TOKENS.map((token) => `  ${token}: ${tokens[token]};`), "}"].join("\n");

export const coloursStylesheet = (theme: ColourTheme | null): string => (theme === null ? "" : SIDES.map((side) => block(side, coloursOf(theme, side).tokens)).join("\n\n"));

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
