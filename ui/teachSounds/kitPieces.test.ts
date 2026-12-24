import { describe, expect, it } from "vitest";

import { THE_KITS_PADS } from "../testing/kitPads";
import { LEFT_OVER, pieceOf, type Piece } from "./kitPieces";

const KIT_HEIGHT = 300;
const WIDEST_AND_NARROWEST_THE_WINDOW_GIVES_THE_KIT = [924, 878];
const CYMBALS = ["closed hat", "open hat", "crash", "ride", "china", "splash"];
const HAND_PERCUSSION = THE_KITS_PADS.slice(THE_KITS_PADS.indexOf("tambourine"));
const WIDTH_OVER_HEIGHT: Record<Piece["shape"], number> = { drum: 1, cymbal: 1, kick: 1 / 1.3, pad: 1.8 };

interface Drawn {
  pad: string;
  round: boolean;
  x: number;
  y: number;
  halfWidth: number;
  halfHeight: number;
}

function drawn(pad: string, width: number): Drawn {
  const piece = pieceOf(pad);
  const height = (piece.size / 100) * KIT_HEIGHT;
  return {
    pad,
    round: piece.shape === "drum" || piece.shape === "cymbal",
    x: (piece.x / 100) * width,
    y: (piece.y / 100) * KIT_HEIGHT,
    halfWidth: (height * WIDTH_OVER_HEIGHT[piece.shape]) / 2,
    halfHeight: height / 2,
  };
}

function overlap(a: Drawn, b: Drawn): boolean {
  if (a.round && b.round) return Math.hypot(a.x - b.x, a.y - b.y) < a.halfHeight + b.halfHeight;
  if (a.round !== b.round) {
    const [circle, box] = a.round ? [a, b] : [b, a];
    const nearestX = Math.min(Math.max(circle.x, box.x - box.halfWidth), box.x + box.halfWidth);
    const nearestY = Math.min(Math.max(circle.y, box.y - box.halfHeight), box.y + box.halfHeight);
    return Math.hypot(circle.x - nearestX, circle.y - nearestY) < circle.halfHeight;
  }
  return Math.abs(a.x - b.x) < a.halfWidth + b.halfWidth && Math.abs(a.y - b.y) < a.halfHeight + b.halfHeight;
}

describe("the drawn kit", () => {
  it("has a piece of its own for every pad of the kit, and one spare place for a pad it does not know", () => {
    const places = THE_KITS_PADS.map((pad) => `${pieceOf(pad).x},${pieceOf(pad).y}`);

    expect(new Set(places).size).toBe(THE_KITS_PADS.length);
    expect(THE_KITS_PADS.filter((pad) => pieceOf(pad) === LEFT_OVER)).toEqual([]);
    expect(pieceOf("gong")).toBe(LEFT_OVER);
  });

  it("draws the rim and the cymbals round and the hand percussion as pads", () => {
    expect(THE_KITS_PADS.filter((pad) => pieceOf(pad).shape === "cymbal")).toEqual(CYMBALS);
    expect(pieceOf("rim").shape).toBe("drum");
    expect(HAND_PERCUSSION).toHaveLength(10);
    expect(HAND_PERCUSSION.filter((pad) => pieceOf(pad).shape !== "pad")).toEqual([]);
  });

  it("keeps every piece inside the kit and off every other piece, at the widths the window gives it", () => {
    for (const width of WIDEST_AND_NARROWEST_THE_WINDOW_GIVES_THE_KIT) {
      const pieces = [...THE_KITS_PADS, "gong"].map((pad) => drawn(pad, width));
      for (const piece of pieces) {
        expect(piece.x - piece.halfWidth, `${piece.pad} at ${width}`).toBeGreaterThanOrEqual(0);
        expect(piece.x + piece.halfWidth, `${piece.pad} at ${width}`).toBeLessThanOrEqual(width);
        expect(piece.y - piece.halfHeight, `${piece.pad} at ${width}`).toBeGreaterThanOrEqual(0);
        expect(piece.y + piece.halfHeight, `${piece.pad} at ${width}`).toBeLessThanOrEqual(KIT_HEIGHT);
      }
      const touching = pieces.flatMap((a, place) => pieces.slice(place + 1).filter((b) => overlap(a, b)).map((b) => `${a.pad} on ${b.pad}`));
      expect(touching, `at ${width}`).toEqual([]);
    }
  });
});
