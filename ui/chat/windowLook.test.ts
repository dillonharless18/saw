import { describe, expect, it } from "vitest";

import { MOST_PICTURES_IN_A_CONVERSATION, type Picture } from "./pictures";
import type { ReadPicture } from "./readPicture";
import { NO_ROOM_FOR_THE_WINDOW, windowLooked } from "./windowLook";

const WINDOW: Picture = { mediaType: "image/png", data: "V0lORE9X" };
const shot = new Blob(["png"], { type: "image/png" });

describe("a look at SAW's window", () => {
  it("reads the window's picture as a PNG file, as a pasted picture is read", async () => {
    const files: File[] = [];
    const read: ReadPicture = async (file) => {
      files.push(file);
      return { picture: WINDOW };
    };

    expect(await windowLooked(shot, read, [])).toEqual(WINDOW);
    expect(files.map((file) => file.type)).toEqual(["image/png"]);
  });

  it("is refused with words for Claude when the conversation holds as many pictures as it can", async () => {
    const held = Array.from({ length: MOST_PICTURES_IN_A_CONVERSATION }, () => WINDOW);

    await expect(windowLooked(shot, async () => ({ picture: WINDOW }), held)).rejects.toThrow(NO_ROOM_FOR_THE_WINDOW);
  });

  it("passes on why a picture that cannot be read was refused", async () => {
    await expect(windowLooked(shot, async () => ({ refused: "could not be read" }), [])).rejects.toThrow("could not be read");
  });
});
