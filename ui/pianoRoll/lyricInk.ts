import { flattened, mostReadableOnEvery, readColour } from "../contrastMaths";
import type { Colour, Colours, Layer, LyricPaint } from "./rollPicture";

export const LYRIC_INKS: readonly [Colour, Colour] = ["lyricDark", "lyricLight"];

const asDrawn = (colours: Colours, { colour, alpha }: Layer) => {
  const read = readColour(colours[colour]);
  return read && { rgb: read.rgb, alpha: read.alpha * alpha };
};

export const groundAsDrawn = (colours: Colours, layers: readonly Layer[]) => flattened(layers.map((layer) => asDrawn(colours, layer)));

export function readableInk(colours: Colours, over: readonly Layer[]): Colour {
  const ground = groundAsDrawn(colours, over);
  const inks = LYRIC_INKS.map((ink) => readColour(colours[ink])).filter((ink) => ink !== null);
  if (!ground || inks.length < LYRIC_INKS.length) return LYRIC_INKS[0];
  return LYRIC_INKS[mostReadableOnEvery([ground], inks.map(({ rgb }) => rgb))];
}

export interface Written {
  colour: Colour;
  x: number;
  width: number;
}

export function writtenIn(colours: Colours, { ink, within }: LyricPaint): Written[] {
  if ("colour" in ink) return [{ colour: ink.colour, x: within.x, width: within.width }];
  return ink.readableOver.map(({ from, to, over }) => ({ colour: readableInk(colours, over), x: from, width: to - from }));
}
