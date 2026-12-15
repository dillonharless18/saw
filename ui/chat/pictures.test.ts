import { describe, expect, it } from "vitest";

import { CONVERSATION_FULL, howToSend, LARGEST_BYTES, MOST_PICTURE_DATA_IN_A_CONVERSATION, MOST_PICTURES_IN_A_CONVERSATION, newestPicturesWithin, notAPicture, pictureTypeOf, roomFor, sizeForClaude, visualTokens, type Picture } from "./pictures";

const LONGEST_EDGE = 2576;
const MOST_TOKENS = 4784;

const fits = ({ width, height }: { width: number; height: number }) => Math.max(width, height) <= LONGEST_EDGE && visualTokens(width, height) <= MOST_TOKENS;

describe("which files are pictures", () => {
  it("takes PNG, JPEG, WebP and GIF", () => {
    for (const type of ["image/png", "image/jpeg", "image/webp", "image/gif"]) expect(pictureTypeOf({ type })).toBe(type);
  });

  it("refuses anything else", () => {
    expect(pictureTypeOf({ type: "text/plain" })).toBeNull();
    expect(pictureTypeOf({ type: "image/svg+xml" })).toBeNull();
  });

  it("says why, naming the file and what it takes", () => {
    expect(notAPicture("notes.txt")).toBe('"notes.txt" is not a picture. Paste or drop a PNG, JPEG, WebP or GIF.');
  });
});

describe("the size a picture is sent at", () => {
  it("keeps a picture within the model's limits as it is", () => {
    expect(sizeForClaude(1920, 1080)).toEqual({ width: 1920, height: 1080 });
    expect(sizeForClaude(640, 480)).toEqual({ width: 640, height: 480 });
  });

  it("shrinks a picture past the longest edge to within it, keeping its shape", () => {
    const size = sizeForClaude(4000, 400);
    expect(size).toEqual({ width: LONGEST_EDGE, height: 258 });
  });

  it("shrinks a Retina screenshot to the largest size within both limits", () => {
    const size = sizeForClaude(2880, 1800);
    expect(fits(size)).toBe(true);
    expect(fits({ width: size.width + 1, height: Math.round(((size.width + 1) * 1800) / 2880) })).toBe(false);
    expect(size.width / size.height).toBeCloseTo(2880 / 1800, 2);
  });

  it("shrinks a picture past the token limit even when both sides are within the edge", () => {
    const size = sizeForClaude(2500, 2500);
    expect(fits(size)).toBe(true);
    expect(size.width).toBe(size.height);
    expect(size.width).toBeLessThan(2500);
  });
});

describe("how a picture goes to Claude", () => {
  it("goes as it is when it fits", () => {
    expect(howToSend({ width: 1200, height: 800, bytes: 400_000 })).toEqual({ redraw: null });
  });

  it("is redrawn smaller when too large", () => {
    expect(howToSend({ width: 4000, height: 400, bytes: 400_000 })).toEqual({ redraw: { width: LONGEST_EDGE, height: 258 } });
  });

  it("is redrawn at its own size when within the limits but too heavy", () => {
    expect(howToSend({ width: 1200, height: 800, bytes: LARGEST_BYTES + 1 })).toEqual({ redraw: { width: 1200, height: 800 } });
  });
});

const pictureOf = (bytes: number): Picture => ({ mediaType: "image/jpeg", data: "a".repeat(bytes) });

describe("how many pictures one conversation carries", () => {
  it("takes pictures while the conversation has room", () => {
    const adding = [pictureOf(10), pictureOf(10)];

    expect(roomFor([pictureOf(10)], adding)).toEqual({ taken: adding, refused: null });
  });

  it("takes as many as fit and refuses the rest with words, by count", () => {
    const held = Array.from({ length: MOST_PICTURES_IN_A_CONVERSATION - 1 }, () => pictureOf(1));

    expect(roomFor(held, [pictureOf(1), pictureOf(1)])).toEqual({ taken: [pictureOf(1)], refused: CONVERSATION_FULL });
  });

  it("refuses a picture that would take the conversation past what one request can carry", () => {
    const held = [pictureOf(MOST_PICTURE_DATA_IN_A_CONVERSATION - 5)];

    expect(roomFor(held, [pictureOf(6)])).toEqual({ taken: [], refused: CONVERSATION_FULL });
  });
});

describe("the pictures kept with the saved chat", () => {
  it("keeps every picture when they fit", () => {
    const entries = [{ text: "one", pictures: [pictureOf(3)] }, { text: "two" }, { text: "three", pictures: [pictureOf(3)] }];

    expect(newestPicturesWithin(entries, 6)).toEqual(entries);
  });

  it("drops the oldest pictures first, and every one older than the first that does not fit", () => {
    const entries = [{ text: "oldest", pictures: [pictureOf(1)] }, { text: "older", pictures: [pictureOf(5)] }, { text: "newest", pictures: [pictureOf(4)] }];

    expect(newestPicturesWithin(entries, 6)).toEqual([{ text: "oldest" }, { text: "older" }, { text: "newest", pictures: [pictureOf(4)] }]);
  });
});
