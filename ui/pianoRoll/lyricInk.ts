import { flattened, mostReadableOn, readColour } from "../contrastMaths";
import type { Colour, Colours, Layer, LyricInk } from "./rollPicture";

export const LYRIC_INKS: readonly [Colour, Colour] = ["lyricDark", "lyricLight"];

const asDrawn = (colours: Colours, { colour, alpha }: Layer) => {
  const read = readColour(colours[colour]);
  return read && { rgb: read.rgb, alpha: read.alpha * alpha };
};

export function readableInk(colours: Colours, over: readonly Layer[]): Colour {
  const ground = flattened(over.map((layer) => asDrawn(colours, layer)));
  const inks = LYRIC_INKS.map((ink) => readColour(colours[ink])).filter((ink) => ink !== null);
  if (!ground || inks.length < LYRIC_INKS.length) return LYRIC_INKS[0];
  return LYRIC_INKS[mostReadableOn(ground, inks.map(({ rgb }) => rgb))];
}

export const lyricColour = (colours: Colours, ink: LyricInk): Colour => ("colour" in ink ? ink.colour : readableInk(colours, ink.readableOver));
