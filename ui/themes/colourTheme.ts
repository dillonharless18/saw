export const CONTRASTS = ["normal", "bolder"] as const;
export type Contrast = (typeof CONTRASTS)[number];

export interface ColourTheme {
  backgroundHue: number;
  backgroundColour: number;
  depth: number;
  accentHue: number;
  accentStrength: number;
  noteHue: number;
  contrast: Contrast;
}

export type ColourThemeNumber = Exclude<keyof ColourTheme, "contrast">;

interface NumberRange {
  number: ColourThemeNumber;
  called: string;
  from: number;
  to: number;
}

const HUE = { from: 0, to: 359 };
const SHARE = { from: 0, to: 100 };

export const COLOUR_THEME_NUMBERS: readonly NumberRange[] = [
  { number: "backgroundHue", called: "background hue", ...HUE },
  { number: "backgroundColour", called: "amount of colour in the background", ...SHARE },
  { number: "depth", called: "depth", from: -100, to: 100 },
  { number: "accentHue", called: "accent hue", ...HUE },
  { number: "accentStrength", called: "accent strength", ...SHARE },
  { number: "noteHue", called: "note hue", ...HUE },
];

const LINE_STARTS = "saw-theme";
const LINE_VERSION = "1";
const CONTRAST_LETTERS: Record<Contrast, string> = { normal: "n", bolder: "b" };
const PARTS_AFTER_VERSION = COLOUR_THEME_NUMBERS.length + 1;
const COUNT_WORDS = ["none", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
const WHOLE_NUMBER = /^(0|-?[1-9]\d*)$/;
const VERSION_NUMBER = /^[1-9]\d*$/;

export const colourThemeLine = (theme: ColourTheme): string =>
  [LINE_STARTS, LINE_VERSION, ...COLOUR_THEME_NUMBERS.map(({ number }) => theme[number]), CONTRAST_LETTERS[theme.contrast]].join(":");

export type ColourThemeRead = { ok: true; theme: ColourTheme } | { ok: false; why: string };

const refused = (why: string): ColourThemeRead => ({ ok: false, why });

const counted = (count: number) => COUNT_WORDS[count] ?? String(count);

function numberProblem({ called, from, to }: NumberRange, written: string): string | null {
  const wanted = `The ${called} is a whole number from ${from} to ${to}`;
  if (!WHOLE_NUMBER.test(written)) return `${wanted}; this line has "${written}".`;
  const value = Number(written);
  return value < from || value > to ? `${wanted}; this line has ${written}.` : null;
}

export function readColourThemeLine(text: string): ColourThemeRead {
  const [starts, version, ...parts] = text.trim().split(":");
  if (starts !== LINE_STARTS || version === undefined || !VERSION_NUMBER.test(version)) return refused(`A colour theme's line starts with "${LINE_STARTS}:${LINE_VERSION}:"; this is not one.`);
  if (version !== LINE_VERSION) return refused(`This colour theme's line is version ${version}; this SAW reads version ${LINE_VERSION}. A newer SAW may have written it.`);
  if (parts.length !== PARTS_AFTER_VERSION)
    return refused(
      `A colour theme's line has ${counted(PARTS_AFTER_VERSION)} parts after "${LINE_STARTS}:${LINE_VERSION}:", ${counted(COLOUR_THEME_NUMBERS.length)} numbers and a letter; this one has ${counted(parts.length)}.`,
    );
  const written = parts.slice(0, COLOUR_THEME_NUMBERS.length);
  const problem = COLOUR_THEME_NUMBERS.map((range, place) => numberProblem(range, written[place])).find((each) => each !== null);
  if (problem) return refused(problem);
  const letter = parts[COLOUR_THEME_NUMBERS.length];
  const contrast = CONTRASTS.find((each) => CONTRAST_LETTERS[each] === letter);
  if (!contrast) return refused(`A colour theme's line ends in ${CONTRAST_LETTERS.normal} for normal contrast or ${CONTRAST_LETTERS.bolder} for bolder; this one ends in "${letter}".`);
  const numbers = Object.fromEntries(COLOUR_THEME_NUMBERS.map(({ number }, place) => [number, Number(written[place])])) as Record<ColourThemeNumber, number>;
  return { ok: true, theme: { ...numbers, contrast } };
}
