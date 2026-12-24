import { contrastFailures } from "../themeContrast";
import { failing } from "./checks";
import { colourThemeLine, COLOUR_THEME_NUMBERS, readColourThemeLine, type ColourTheme } from "./colourTheme";
import { colourThemeCalled, type GalleryColourTheme } from "./gallery";
import { SIDES, type Side } from "./tokens";
import { turnedInWords } from "./tryingOn";
import { workedOutOnce } from "./workedOut";
import { LONGEST_NAME } from "./yours";

export interface ColoursPicked {
  keep: string;
  name: string;
  theme: ColourTheme | null;
  made: boolean;
  turned: string[];
}

export interface ColoursChanged extends ColoursPicked {
  before: string;
}

export type ColoursRead = { ok: true; picked: ColoursPicked } | { ok: false; why: string };

export interface ThemeChecked {
  failed: { side: Side; what: string } | null;
  turned: string[];
}

export type CheckTheme = (theme: ColourTheme, name: string) => ThemeChecked;

const LINE_STARTS = "saw-theme:";
const UNNAMED = "A theme Claude made";
const SIDE_WORDS: Record<Side, string> = { dark: "Dark", light: "Light" };
const PART_WORDS: Record<(typeof COLOUR_THEME_NUMBERS)[number]["number"], string> = {
  backgroundHue: "background hue",
  backgroundColour: "how much colour is in the background",
  depth: "depth, deeper to softer",
  accentHue: "accent hue",
  accentStrength: "accent strength",
  noteHue: "the hue of notes",
};

const HOW_TO_WRITE =
  `To make a theme, write "saw-theme:1:" then, joined by colons, ` +
  COLOUR_THEME_NUMBERS.map(({ number, from, to }) => `${PART_WORDS[number]} (${from} to ${to})`).join(", ") +
  `, and n for normal contrast or b for bolder; then a space and a short name for it ("saw-theme:1:345:60:-20:55:100:330:n Plum dusk"). ` +
  "SAW works out every colour from these and turns an accent or note hue too near the warning red or the proposal green.";

const refused = (why: string): ColoursRead => ({ ok: false, why });

function firstFailure(theme: ColourTheme, side: Side): string | null {
  const { tokens } = workedOutOnce(theme, side);
  return failing(tokens)[0]?.what ?? contrastFailures(tokens)[0]?.what ?? null;
}

export function themeChecked(theme: ColourTheme, name: string): ThemeChecked {
  const failed = SIDES.map((side) => ({ side, what: firstFailure(theme, side) })).find(({ what }) => what !== null);
  const turned = SIDES.flatMap((side) => turnedInWords(name, side, workedOutOnce(theme, side).turned) ?? []);
  return { failed: failed ? { side: failed.side, what: failed.what! } : null, turned };
}

function madeOf(written: string, check: CheckTheme): ColoursRead {
  const [line, ...rest] = written.split(/\s+/);
  const name = rest.join(" ") || UNNAMED;
  const read = readColourThemeLine(line);
  if (!read.ok) return refused(`${read.why} ${HOW_TO_WRITE}`);
  if ([...name].length > LONGEST_NAME) return refused(`A colour theme's name is at most ${LONGEST_NAME} characters; this one has ${[...name].length}.`);
  const { failed, turned } = check(read.theme, name);
  if (failed !== null)
    return refused(`${name} fails SAW's checks in ${SIDE_WORDS[failed.side]} (${failed.what}), so the colours were not changed: move its accent or note hue, or its depth, and try again.`);
  return { ok: true, picked: { keep: colourThemeLine(read.theme), name, theme: read.theme, made: true, turned } };
}

export function coloursAsked(asked: string, every: readonly GalleryColourTheme[], check: CheckTheme): ColoursRead {
  const written = asked.trim();
  if (written.startsWith(LINE_STARTS)) return madeOf(written, check);
  const found = colourThemeCalled(written, every);
  if (found === null) return refused(`There is no colour theme called "${written}". The themes are ${every.map(({ name }) => `"${name}"`).join(", ")}. ${HOW_TO_WRITE}`);
  return { ok: true, picked: { keep: found.name, name: found.name, theme: found.theme, made: false, turned: [] } };
}

export function coloursChangedInWords({ name, made, turned, before }: ColoursChanged): string {
  const offered = made ? "keep them, put the old ones back or save them under a name" : "keep them or put the old ones back";
  const said = `The colours are ${name} now, kept for SAW as a whole and not an undo step; before, they were "${before}". A card under your answer lets the user ${offered}`;
  return [said, ...turned].join(". ");
}
