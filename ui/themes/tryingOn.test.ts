import { describe, expect, it } from "vitest";

import { coloursShown, focusLeft, focusReached, NOTHING_TRIED_ON, pointerLeft, pointerReached, tileAfterKey, triedOn, turnedInWords } from "./tryingOn";

const SIXTEEN = 16;
const SIX_ACROSS = 6;
const after = (at: number, key: string) => tileAfterKey(at, key, SIXTEEN, SIX_ACROSS);

describe("which colour theme shows", () => {
  it("is the kept one while none is pointed at or reached by the keyboard", () => {
    expect(coloursShown("Sunset", NOTHING_TRIED_ON)).toBe("Sunset");
    expect(triedOn(NOTHING_TRIED_ON)).toBeNull();
  });

  it("is the one pointed at, and the kept one again once the pointer has left it", () => {
    const pointing = pointerReached(NOTHING_TRIED_ON, "Mint");

    expect(coloursShown("Sunset", pointing)).toBe("Mint");
    expect(coloursShown("Sunset", pointerLeft(pointing, "Mint"))).toBe("Sunset");
  });

  it("is the one the keyboard is on, and the kept one again once the keyboard has left the gallery", () => {
    const onTape = focusReached(NOTHING_TRIED_ON, "Tape");

    expect(coloursShown("Sunset", onTape)).toBe("Tape");
    expect(coloursShown("Sunset", focusLeft(onTape, "Tape"))).toBe("Sunset");
  });

  it("is whichever the pointer or the keyboard reached last, so the arrows are not held back by a pointer left resting on a tile", () => {
    const restingOnMint = pointerReached(NOTHING_TRIED_ON, "Mint");
    const thenArrowedToTape = focusReached(restingOnMint, "Tape");
    const thenPointedAtRose = pointerReached(thenArrowedToTape, "Rose");

    expect(triedOn(thenArrowedToTape)).toBe("Tape");
    expect(triedOn(thenPointedAtRose)).toBe("Rose");
  });

  it("falls back to the other one when the last to move has left", () => {
    const both = focusReached(pointerReached(NOTHING_TRIED_ON, "Mint"), "Tape");

    expect(triedOn(focusLeft(both, "Tape"))).toBe("Mint");
    expect(triedOn(pointerLeft(pointerReached(both, "Rose"), "Rose"))).toBe("Tape");
  });

  it("is not disturbed by a leave from a tile that is no longer the one reached", () => {
    const onTape = focusReached(pointerReached(NOTHING_TRIED_ON, "Mint"), "Tape");

    expect(focusLeft(onTape, "Sunset")).toBe(onTape);
    expect(pointerLeft(onTape, "Rose")).toBe(onTape);
  });
});

describe("the arrow keys in the gallery", () => {
  it("move one tile left or right and stop at the ends", () => {
    expect(after(0, "ArrowRight")).toBe(1);
    expect(after(5, "ArrowRight")).toBe(6);
    expect(after(15, "ArrowRight")).toBe(15);
    expect(after(6, "ArrowLeft")).toBe(5);
    expect(after(0, "ArrowLeft")).toBe(0);
  });

  it("move one row up or down, and stay put where there is no tile that way", () => {
    expect(after(1, "ArrowDown")).toBe(7);
    expect(after(7, "ArrowDown")).toBe(13);
    expect(after(10, "ArrowDown")).toBe(10);
    expect(after(13, "ArrowDown")).toBe(13);
    expect(after(13, "ArrowUp")).toBe(7);
    expect(after(3, "ArrowUp")).toBe(3);
  });

  it("go to the first tile with Home and the last with End", () => {
    expect(after(9, "Home")).toBe(0);
    expect(after(9, "End")).toBe(15);
  });

  it("leave every other key alone", () => {
    expect(after(9, "Enter")).toBeNull();
    expect(after(9, "Tab")).toBeNull();
    expect(after(9, "a")).toBeNull();
  });
});

describe("what SAW turned, in words", () => {
  it("is nothing when the theme's hues stand as asked", () => {
    expect(turnedInWords("Midnight", "dark", [])).toBeNull();
  });

  it("names the side, the theme, what was turned and by how many degrees", () => {
    expect(turnedInWords("Forest", "dark", [{ what: "accent", by: 20 }])).toBe(
      "In Dark, SAW turned Forest's accent 20° round the colour wheel, so that every colour that carries a meaning can still be seen and told apart.",
    );
    expect(turnedInWords("Tape", "light", [{ what: "note", by: 8 }])).toBe(
      "In Light, SAW turned Tape's note colour 8° round the colour wheel, so that every colour that carries a meaning can still be seen and told apart.",
    );
  });

  it("names both when both were turned", () => {
    expect(
      turnedInWords("Bold", "light", [
        { what: "accent", by: 2 },
        { what: "note", by: 26 },
      ]),
    ).toBe("In Light, SAW turned Bold's accent 2° and its note colour 26° round the colour wheel, so that every colour that carries a meaning can still be seen and told apart.");
  });
});
