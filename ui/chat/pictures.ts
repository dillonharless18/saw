import { NO_PICTURES, PICTURE_TYPES, type Picture, type PictureType } from "../model/provider";

export { NO_PICTURES, type Picture } from "../model/provider";

const LONGEST_EDGE = 2576;
const MOST_VISUAL_TOKENS = 4784;
const TOKEN_SIDE = 28;
export const LARGEST_BYTES = 1024 * 1024;
export const MOST_PICTURES_IN_A_CONVERSATION = 90;
export const MOST_PICTURE_DATA_IN_A_CONVERSATION = 20 * 1024 * 1024;
export const MOST_PICTURE_DATA_KEPT = 40 * 1024 * 1024;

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

const isPictureType = (type: string): type is PictureType => (PICTURE_TYPES as readonly string[]).includes(type);

export const pictureTypeOf = ({ type }: { type: string }): PictureType | null => (isPictureType(type) ? type : null);

export const notAPicture = (name: string) => `"${name}" is not a picture. Paste or drop a PNG, JPEG, WebP or GIF.`;

export const CONVERSATION_FULL = "Claude has as many pictures as one conversation can carry. Clear the chat to send more.";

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

export const withoutPicture = (pictures: readonly Picture[], place: number): Picture[] => pictures.filter((_, at) => at !== place);

const dataIn = (pictures: readonly Picture[]) => pictures.reduce((sum, picture) => sum + picture.data.length, 0);

export interface Room {
  taken: Picture[];
  refused: string | null;
}

export function roomFor(held: readonly Picture[], adding: readonly Picture[]): Room {
  const taken: Picture[] = [];
  let data = dataIn(held);
  for (const picture of adding) {
    const fits = held.length + taken.length < MOST_PICTURES_IN_A_CONVERSATION && data + picture.data.length <= MOST_PICTURE_DATA_IN_A_CONVERSATION;
    if (!fits) return { taken, refused: CONVERSATION_FULL };
    taken.push(picture);
    data += picture.data.length;
  }
  return { taken, refused: null };
}

const withoutPictures = <T extends { pictures?: readonly Picture[] }>({ pictures: _dropped, ...rest }: T): Omit<T, "pictures"> => rest;

export function newestPicturesWithin<T extends { pictures?: readonly Picture[] }>(entries: readonly T[], budget: number): (T | Omit<T, "pictures">)[] {
  let left = budget;
  const newestFirst = [...entries].reverse().map((entry) => {
    const data = dataIn(entry.pictures ?? NO_PICTURES);
    if (data <= left) {
      left -= data;
      return entry;
    }
    left = 0;
    return withoutPictures(entry);
  });
  return newestFirst.reverse();
}
