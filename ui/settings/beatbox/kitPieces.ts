export type Shape = "drum" | "cymbal" | "kick" | "pad";

export interface Piece {
  x: number;
  y: number;
  size: number;
  shape: Shape;
}

const PAD_SIZE = 15;
const PAD_COLUMNS = [85, 95];
const PAD_ROWS = [12, 31, 50, 69, 88];
const PADS_IN_THE_BLOCK = ["tambourine", "cowbell", "high bongo", "low bongo", "high conga", "low conga", "high timbale", "low timbale", "shaker", "clave"];

const blockPlace = (place: number): Piece => ({ x: PAD_COLUMNS[place % PAD_COLUMNS.length], y: PAD_ROWS[Math.floor(place / PAD_COLUMNS.length)], size: PAD_SIZE, shape: "pad" });

const PIECES: Record<string, Piece> = {
  kick: { x: 43, y: 66, size: 50, shape: "kick" },
  rim: { x: 22.5, y: 91, size: 13, shape: "drum" },
  snare: { x: 29, y: 70, size: 36, shape: "drum" },
  clap: { x: 70.5, y: 74, size: PAD_SIZE, shape: "pad" },
  "low tom": { x: 58, y: 70, size: 40, shape: "drum" },
  "mid tom": { x: 51, y: 26, size: 31, shape: "drum" },
  "high tom": { x: 36, y: 26, size: 28, shape: "drum" },
  "closed hat": { x: 15, y: 68, size: 38, shape: "cymbal" },
  "open hat": { x: 21, y: 24, size: 36, shape: "cymbal" },
  crash: { x: 8, y: 24, size: 36, shape: "cymbal" },
  ride: { x: 63.5, y: 27, size: 34, shape: "cymbal" },
  china: { x: 74.5, y: 22, size: 28, shape: "cymbal" },
  splash: { x: 43.5, y: 10, size: 17, shape: "cymbal" },
  ...Object.fromEntries(PADS_IN_THE_BLOCK.map((pad, place) => [pad, blockPlace(place)])),
};

export const LEFT_OVER: Piece = { x: 70.5, y: 93, size: 10, shape: "pad" };

export function pieceOf(pad: string): Piece {
  return PIECES[pad] ?? LEFT_OVER;
}
