import { describe, expect, it } from "vitest";

import { answered, askedToClose, backInTheWindow, opened, openedOnTheTake, taughtOnTheTake, type TeachSoundsWindow } from "./teachSoundsState";

const open: TeachSoundsWindow = { raised: 1, take: null, taughtOnTheTake: false, asking: false };
const onATake: TeachSoundsWindow = { ...open, take: 1 };
const taught: TeachSoundsWindow = { ...onATake, taughtOnTheTake: true };
const asking: TeachSoundsWindow = { ...taught, asking: true };

describe("the Teach Your Sounds window's state", () => {
  it("opens with no take, and opened again while open it is only raised", () => {
    expect(opened(null)).toEqual(open);
    expect(opened(taught)).toEqual({ ...taught, raised: 2 });
  });

  it("opens on the take from the nudge, and the nudge pressed again shows the newer take with nothing taught on it yet", () => {
    expect(openedOnTheTake(null)).toEqual(onATake);
    expect(openedOnTheTake(open)).toEqual({ ...onATake, raised: 2 });
    expect(openedOnTheTake(taught)).toEqual({ raised: 2, take: 2, taughtOnTheTake: false, asking: false });
  });

  it("notes something taught only while it shows a take", () => {
    expect(taughtOnTheTake(onATake)).toEqual(taught);
    expect(taughtOnTheTake(open)).toEqual(open);
    expect(taughtOnTheTake(null)).toBeNull();
  });

  it("only closes when nothing was taught on a take", () => {
    expect(askedToClose(open)).toBeNull();
    expect(askedToClose(onATake)).toBeNull();
    expect(askedToClose(null)).toBeNull();
  });

  it("asks before closing once something was taught on a take", () => {
    expect(askedToClose(taught)).toEqual(asking);
  });

  it("goes back to the window, raised and with what was taught still to apply, when the question is put away", () => {
    expect(backInTheWindow(asking)).toEqual({ ...taught, raised: 2 });
    expect(backInTheWindow(open)).toEqual(open);
  });

  it("closes on either answer, and has nothing to close when no question was asked", () => {
    expect(answered(asking)).toBeNull();
    expect(answered(taught)).toEqual(taught);
  });
});
