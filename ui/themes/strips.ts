import { COLOUR_THEME_NUMBERS, type ColourTheme, type ColourThemeNumber } from "./colourTheme";
import { oklchToHex } from "./colour";
import { asPicked } from "./coloursOf";
import type { Side } from "./tokens";

export type StripNumber = Exclude<ColourThemeNumber, "accentStrength">;

type ColourOnStrip = (theme: ColourTheme, side: Side) => string;

export interface Strip {
  number: StripNumber;
  label: string;
  shows: ColourOnStrip;
  more: boolean;
  from: number;
  to: number;
}

const PLAIN_LIGHTNESS = 0.62;
const PLAIN_CHROMA = 0.11;

export const backgroundHuePlainly: ColourOnStrip = ({ backgroundHue }) => oklchToHex({ l: PLAIN_LIGHTNESS, c: PLAIN_CHROMA, h: backgroundHue });
export const backgroundColourPlainly: ColourOnStrip = ({ backgroundHue, backgroundColour }) => oklchToHex({ l: PLAIN_LIGHTNESS, c: (PLAIN_CHROMA * backgroundColour) / 100, h: backgroundHue });
const backgroundAsPicked: ColourOnStrip = (theme, side) => asPicked(theme, side).background;
const accentAsPicked: ColourOnStrip = (theme, side) => asPicked(theme, side).accent;
const noteAsPicked: ColourOnStrip = (theme, side) => asPicked(theme, side).note;

const STRIP_WORDS: readonly Omit<Strip, "from" | "to">[] = [
  { number: "backgroundHue", label: "Background", shows: backgroundHuePlainly, more: false },
  { number: "accentHue", label: "Accent", shows: accentAsPicked, more: false },
  { number: "backgroundColour", label: "How much colour in the background", shows: backgroundColourPlainly, more: true },
  { number: "depth", label: "Deeper or softer", shows: backgroundAsPicked, more: true },
  { number: "noteHue", label: "Notes", shows: noteAsPicked, more: true },
];

const rangeOf = (number: ColourThemeNumber) => {
  const range = COLOUR_THEME_NUMBERS.find((each) => each.number === number)!;
  return { from: range.from, to: range.to };
};

export const STRIPS: readonly Strip[] = STRIP_WORDS.map((strip) => ({ ...strip, ...rangeOf(strip.number) }));

const STOPS_ALONG_A_STRIP = 13;

export const heldOnStrip = ({ from, to }: Strip, value: number): number => Math.min(to, Math.max(from, Math.round(value)));

export const withStripAt = (theme: ColourTheme, strip: Strip, value: number): ColourTheme => ({ ...theme, [strip.number]: heldOnStrip(strip, value) });

export const stopsAlong = ({ from, to }: Strip): number[] => Array.from({ length: STOPS_ALONG_A_STRIP }, (_, at) => from + ((to - from) * at) / (STOPS_ALONG_A_STRIP - 1));

export const stripColours = (theme: ColourTheme, strip: Strip, side: Side): string[] => stopsAlong(strip).map((at) => strip.shows(withStripAt(theme, strip, at), side));

export const stripGradient = (colours: readonly string[]): string => `linear-gradient(to right, ${colours.join(", ")})`;
