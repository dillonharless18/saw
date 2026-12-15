import type { PictureType } from "../model/provider";
import { howToSend, notAPicture, pictureTypeOf, unreadable, type Picture, type Size } from "./pictures";

export interface PictureDrawing {
  measure(file: Blob): Promise<Size>;
  redraw(file: Blob, size: Size): Promise<string>;
  base64Of(file: Blob): Promise<string>;
}

export type PictureRead = { picture: Picture } | { refused: string };

export type ReadPicture = (file: File) => Promise<PictureRead>;

const withoutDataPrefix = (dataUrl: string) => dataUrl.slice(dataUrl.indexOf(",") + 1);

const REDRAWN_QUALITY = 0.9;

export const BROWSER_DRAWING: PictureDrawing = {
  async measure(file) {
    const bitmap = await createImageBitmap(file);
    const size = { width: bitmap.width, height: bitmap.height };
    bitmap.close();
    return size;
  },
  async redraw(file, { width, height }) {
    const bitmap = await createImageBitmap(file);
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("no canvas to draw on");
    context.fillStyle = "#fff";
    context.fillRect(0, 0, width, height);
    context.imageSmoothingQuality = "high";
    context.drawImage(bitmap, 0, 0, width, height);
    bitmap.close();
    return withoutDataPrefix(canvas.toDataURL("image/jpeg", REDRAWN_QUALITY));
  },
  base64Of: (file) =>
    new Promise((read, fail) => {
      const reader = new FileReader();
      reader.onload = () => read(withoutDataPrefix(String(reader.result)));
      reader.onerror = () => fail(reader.error);
      reader.readAsDataURL(file);
    }),
};

async function pictureOf(file: File, mediaType: PictureType, drawing: PictureDrawing): Promise<Picture> {
  const measured = { ...(await drawing.measure(file)), bytes: file.size };
  const { redraw } = howToSend(measured);
  if (redraw) return { mediaType: "image/jpeg", data: await drawing.redraw(file, redraw) };
  return { mediaType, data: await drawing.base64Of(file) };
}

export async function readPicture(file: File, drawing: PictureDrawing = BROWSER_DRAWING): Promise<PictureRead> {
  const mediaType = pictureTypeOf(file);
  if (!mediaType) return { refused: notAPicture(file.name) };
  try {
    return { picture: await pictureOf(file, mediaType, drawing) };
  } catch {
    return { refused: unreadable(file.name) };
  }
}
