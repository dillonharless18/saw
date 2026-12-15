import { describe, expect, it } from "vitest";

import { readPicture, type PictureDrawing } from "./readPicture";

function drawingOf(width: number, height: number, { fails = false } = {}) {
  const redrawn: { width: number; height: number }[] = [];
  const drawing: PictureDrawing = {
    measure: async () => {
      if (fails) throw new Error("not a picture");
      return { width, height };
    },
    redraw: async (_file, size) => {
      redrawn.push(size);
      return "REDRAWN";
    },
    base64Of: async () => "ASITIS",
  };
  return { drawing, redrawn };
}

const png = (name = "shot.png") => new File(["png bytes"], name, { type: "image/png" });

describe("reading a pasted or dropped picture", () => {
  it("sends a picture within the limits as it is", async () => {
    const { drawing, redrawn } = drawingOf(1200, 800);

    expect(await readPicture(png(), drawing)).toEqual({ picture: { mediaType: "image/png", data: "ASITIS" } });
    expect(redrawn).toEqual([]);
  });

  it("scales a picture over the model's size limit down to it, as a JPEG", async () => {
    const { drawing, redrawn } = drawingOf(5120, 2880);

    const read = await readPicture(png(), drawing);

    expect(read).toEqual({ picture: { mediaType: "image/jpeg", data: "REDRAWN" } });
    expect(redrawn).toHaveLength(1);
    expect(redrawn[0].width).toBeLessThanOrEqual(2576);
    expect(redrawn[0].width / redrawn[0].height).toBeCloseTo(5120 / 2880, 2);
  });

  it("refuses a file that is not a picture, without reading it", async () => {
    const { drawing } = drawingOf(10, 10);
    const text = new File(["hello"], "notes.txt", { type: "text/plain" });

    expect(await readPicture(text, drawing)).toEqual({ refused: '"notes.txt" is not a picture. Paste or drop a PNG, JPEG, WebP or GIF.' });
  });

  it("refuses a picture that will not decode", async () => {
    const { drawing } = drawingOf(10, 10, { fails: true });

    expect(await readPicture(png("broken.png"), drawing)).toEqual({ refused: '"broken.png" could not be read as a picture.' });
  });
});
