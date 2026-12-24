export type Rgb = readonly [number, number, number];
export type ReadColour = { rgb: Rgb; alpha: number };

const linear = (channel: number) => {
  const value = channel / 255;
  return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
};

const luminance = ([red, green, blue]: Rgb) => 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue);

export const ratio = (a: Rgb, b: Rgb) => {
  const [lighter, darker] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (lighter + 0.05) / (darker + 0.05);
};

const HEX = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i;
const NUMBER = String.raw`(\d+(?:\.\d+)?)`;
const RGB = new RegExp(String.raw`^rgba?\(\s*${NUMBER}[\s,]+${NUMBER}[\s,]+${NUMBER}(?:\s*[/,]\s*${NUMBER}(%?))?\s*\)$`, "i");

export function readColour(value: string): ReadColour | null {
  const text = value.trim();
  const hex = HEX.exec(text);
  if (hex) return { rgb: [parseInt(hex[1], 16), parseInt(hex[2], 16), parseInt(hex[3], 16)], alpha: 1 };
  const rgb = RGB.exec(text);
  if (!rgb) return null;
  const alpha = rgb[4] === undefined ? 1 : Number(rgb[4]) / (rgb[5] === "%" ? 100 : 1);
  return { rgb: [Number(rgb[1]), Number(rgb[2]), Number(rgb[3])], alpha };
}

export const laidOver = (under: Rgb, top: ReadColour): Rgb => {
  const mixed = (channel: 0 | 1 | 2) => top.alpha * top.rgb[channel] + (1 - top.alpha) * under[channel];
  return [mixed(0), mixed(1), mixed(2)];
};

export function flattened(layers: readonly (ReadColour | null)[]): Rgb | null {
  const read = layers.filter((layer) => layer !== null);
  const [bottom, ...above] = read;
  if (read.length < layers.length || !bottom || bottom.alpha < 1) return null;
  return above.reduce(laidOver, bottom.rgb);
}

const worstOn = (grounds: readonly Rgb[], ink: Rgb) => Math.min(...grounds.map((ground) => ratio(ink, ground)));

export const mostReadableOnEvery = (grounds: readonly Rgb[], inks: readonly Rgb[]): number =>
  inks.reduce((best, ink, place) => (worstOn(grounds, ink) > worstOn(grounds, inks[best]) ? place : best), 0);
