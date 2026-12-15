import { PICTURE_TYPES, type Picture, type PictureType } from "../model/provider";

export type { Picture } from "../model/provider";

const LONGEST_EDGE = 2576;
const MOST_VISUAL_TOKENS = 4784;
const TOKEN_SIDE = 28;
export const LARGEST_BYTES = (5 * 1024 * 1024 * 3) / 4;

export interface Size {
  width: number;
  height: number;
}

export interface Measured extends Size {
  bytes: number;
}

export interface HowToSend {
  redraw: Size | null;
}

export const isPictureType = (type: string): type is PictureType => (PICTURE_TYPES as readonly string[]).includes(type);

export const refusalOf = ({ name, type }: { name: string; type: string }): string | null =>
  isPictureType(type) ? null : `"${name}" is not a picture. Paste or drop a PNG, JPEG, WebP or GIF.`;

export const unreadable = (name: string) => `"${name}" could not be read as a picture.`;

export const visualTokens = (width: number, height: number) => Math.ceil(width / TOKEN_SIDE) * Math.ceil(height / TOKEN_SIDE);

const fitsClaude = ({ width, height }: Size) => Math.max(width, height) <= LONGEST_EDGE && visualTokens(width, height) <= MOST_VISUAL_TOKENS;

const atWidth = (width: number, shape: Size): Size => ({ width, height: Math.max(1, Math.round((width * shape.height) / shape.width)) });

function firstGuess(shape: Size): number {
  const byEdge = LONGEST_EDGE / Math.max(shape.width, shape.height);
  const byTokens = Math.sqrt((MOST_VISUAL_TOKENS * TOKEN_SIDE * TOKEN_SIDE) / (shape.width * shape.height));
  return Math.max(1, Math.floor(shape.width * Math.min(byEdge, byTokens)));
}

export function sizeForClaude(width: number, height: number): Size {
  const shape = { width, height };
  if (fitsClaude(shape)) return shape;
  let size = atWidth(firstGuess(shape), shape);
  while (size.width > 1 && !fitsClaude(size)) size = atWidth(size.width - 1, shape);
  return size;
}

export function howToSend({ width, height, bytes }: Measured): HowToSend {
  const size = sizeForClaude(width, height);
  if (size.width !== width || size.height !== height) return { redraw: size };
  return { redraw: bytes > LARGEST_BYTES ? size : null };
}

export const pictureSource = ({ mediaType, data }: Picture) => `data:${mediaType};base64,${data}`;

export const NO_PICTURES: readonly Picture[] = [];

export const withoutPicture = (pictures: readonly Picture[], place: number): Picture[] => pictures.filter((_, at) => at !== place);
