import { colourThemeLine, COLOUR_THEME_NUMBERS, readColourThemeLine, type ColourTheme, type ColourThemeNumber, type Contrast } from "./colourTheme";
import { colourThemeCalled, GALLERY, galleryColourTheme, SAWS_OWN_COLOURS, type GalleryColourTheme } from "./gallery";

export interface YourColourTheme {
  name: string;
  line: string;
}

export interface KeptColourThemes {
  themes: YourColourTheme[];
  colourTheme: string;
}

export type ColourThemesChange = { ok: true; kept: KeptColourThemes } | { ok: false; why: string };

export const YOURS_SAYS = "One of yours";
export const LONGEST_NAME = 80;
export const FIRST_FREE_NAME = "My theme";
const STARTS_FROM_WHEN_SAWS_OWN = "Graphite";
const FULL_STRENGTH = 100;

const sawsOwnName = (name: string) => colourThemeCalled(name, GALLERY) !== null;

export const yoursInGallery = (yours: readonly YourColourTheme[]): GalleryColourTheme[] =>
  yours.flatMap(({ name, line }) => {
    const read = readColourThemeLine(line);
    return read.ok && !sawsOwnName(name) ? [{ name, says: YOURS_SAYS, theme: read.theme }] : [];
  });

export const isYours = (yours: readonly YourColourTheme[], name: string): boolean => yours.some((each) => each.name === name);

export function nameProblem(name: string, yours: readonly YourColourTheme[], renaming: string | null = null): string | null {
  const trimmed = name.trim();
  const length = [...trimmed].length;
  if (length === 0) return "A colour theme needs a name.";
  if (length > LONGEST_NAME) return `A colour theme's name is at most ${LONGEST_NAME} characters; this one has ${length}.`;
  if (/\p{Cc}/u.test(trimmed)) return "A colour theme's name is one line of plain text; this one has a line break or another character that cannot be shown.";
  const sawsOwn = colourThemeCalled(trimmed, GALLERY);
  if (sawsOwn) return `${sawsOwn.name} is one of SAW's colour themes; pick another name.`;
  const already = colourThemeCalled(trimmed, yours.filter((each) => each.name !== renaming));
  return already ? `You already have a colour theme called ${already.name}; pick another name.` : null;
}

const refused = (why: string): ColourThemesChange => ({ ok: false, why });
const kept = (themes: YourColourTheme[], colourTheme: string): ColourThemesChange => ({ ok: true, kept: { themes, colourTheme } });

export function savedAs(yours: readonly YourColourTheme[], name: string, theme: ColourTheme): ColourThemesChange {
  const problem = nameProblem(name, yours);
  if (problem !== null) return refused(problem);
  const trimmed = name.trim();
  return kept([...yours, { name: trimmed, line: colourThemeLine(theme) }], trimmed);
}

export function renamed(yours: readonly YourColourTheme[], from: string, to: string, keptName: string): ColourThemesChange {
  if (!isYours(yours, from)) return refused(`There is no colour theme of yours called ${from}.`);
  const problem = nameProblem(to, yours, from);
  if (problem !== null) return refused(problem);
  const trimmed = to.trim();
  return kept(
    yours.map((each) => (each.name === from ? { ...each, name: trimmed } : each)),
    keptName === from ? trimmed : keptName,
  );
}

export const deleted = (yours: readonly YourColourTheme[], name: string, keptName: string): ColourThemesChange =>
  kept(
    yours.filter((each) => each.name !== name),
    keptName === name ? SAWS_OWN_COLOURS.name : keptName,
  );

export type ColourThemesChangeOf = (yours: readonly YourColourTheme[]) => ColourThemesChange;

export function freeName(yours: readonly YourColourTheme[]): string {
  const taken = (name: string) => nameProblem(name, yours) !== null;
  const counted = (count: number): string => {
    const name = count === 1 ? FIRST_FREE_NAME : `${FIRST_FREE_NAME} ${count}`;
    return taken(name) ? counted(count + 1) : name;
  };
  return counted(1);
}

export const changedFrom = (start: ColourTheme, theme: ColourTheme): boolean => colourThemeLine(start) !== colourThemeLine(theme);

export const keptUnderAFreeName =
  (theme: ColourTheme): ColourThemesChangeOf =>
  (yours) =>
    savedAs(yours, freeName(yours), theme);

export const startFrom = ({ theme }: GalleryColourTheme): ColourTheme => theme ?? galleryColourTheme(STARTS_FROM_WHEN_SAWS_OWN)!.theme!;

const somewhereIn = (random: () => number, from: number, to: number) => from + Math.floor(random() * (to - from + 1));

export function surprise(random: () => number, contrast: Contrast): ColourTheme {
  const numbers = Object.fromEntries(COLOUR_THEME_NUMBERS.map(({ number, from, to }) => [number, somewhereIn(random, from, to)])) as Record<ColourThemeNumber, number>;
  return { ...numbers, accentStrength: FULL_STRENGTH, contrast };
}
