type Shape = "drum" | "cymbal" | "kick" | "pad";

export interface Piece {
  x: number;
  y: number;
  size: number;
  shape: Shape;
}

const PAD_SIZE = 11.1;
const PAD_COLUMNS = [21.1, 35.6, 50.0, 64.4, 78.9];
const PAD_ROWS = [81.7, 93.6];
const PADS_IN_THE_BLOCK = [
  "tambourine",
  "cowbell",
  "high bongo",
  "low bongo",
  "high conga",
  "low conga",
  "high timbale",
  "low timbale",
  "shaker",
  "clave",
];

const blockPlace = (place: number): Piece => ({
  x: PAD_COLUMNS[Math.floor(place / PAD_ROWS.length)],
  y: PAD_ROWS[place % PAD_ROWS.length],
  size: PAD_SIZE,
  shape: "pad",
});

const PIECES: Record<string, Piece> = {
  kick: { x: 50.1, y: 53.3, size: 38.9, shape: "kick" },
  rim: { x: 20.9, y: 70.0, size: 11.1, shape: "drum" },
  snare: { x: 31.5, y: 54.4, size: 27.8, shape: "drum" },
  clap: { x: 89.9, y: 58.3, size: PAD_SIZE, shape: "pad" },
  "low tom": { x: 69.7, y: 55.6, size: 31.1, shape: "drum" },
  "mid tom": { x: 56.8, y: 20.6, size: 24.4, shape: "drum" },
  "high tom": { x: 40.1, y: 20.0, size: 22.2, shape: "drum" },
  "closed hat": { x: 10.0, y: 54.4, size: 28.9, shape: "cymbal" },
  "open hat": { x: 24.7, y: 15.6, size: 26.7, shape: "cymbal" },
  crash: { x: 8.3, y: 15.6, size: 26.7, shape: "cymbal" },
  ride: { x: 73.2, y: 16.1, size: 26.7, shape: "cymbal" },
  china: { x: 89.9, y: 13.9, size: 22.2, shape: "cymbal" },
  splash: { x: 48.2, y: 7.2, size: 13.9, shape: "cymbal" },
  ...Object.fromEntries(
    PADS_IN_THE_BLOCK.map((pad, place) => [pad, blockPlace(place)]),
  ),
};

export const LEFT_OVER: Piece = { x: 89.9, y: 41.7, size: 8.3, shape: "pad" };

export function pieceOf(pad: string): Piece {
  return PIECES[pad] ?? LEFT_OVER;
}
