import { describe, expect, it } from "vitest";

import {
  afterATake,
  answered,
  askedToClose,
  backInTheWindow,
  opened,
  openedOnTheTake,
  takeLookedAtAgain,
  takeToShow,
  taughtWhile,
  withNoTakeToShow,
  type TeachSoundsOpen,
} from "./teachSoundsState";

const open: TeachSoundsOpen = { raised: 1, take: null, taughtOnTheTake: false, asking: false };
const onATake: TeachSoundsOpen = { ...open, take: 1 };
const taught: TeachSoundsOpen = { ...onATake, taughtOnTheTake: true };
const asking: TeachSoundsOpen = { ...taught, asking: true };

describe("the Teach Your Sounds window's state", () => {
  it("opens with no take, and opened again while open it is only raised", () => {
    expect(opened(null)).toEqual(open);
    expect(opened(taught)).toEqual({ ...taught, raised: 2 });
  });

  it("opens on the take from the nudge, and shows the take when the nudge is pressed with the window open", () => {
    expect(openedOnTheTake(null)).toEqual(onATake);
    expect(openedOnTheTake(open)).toEqual({ ...onATake, raised: 2 });
  });

  it("keeps what was taught still to apply when the nudge is pressed again on the same take", () => {
    expect(openedOnTheTake(taught)).toEqual({ raised: 2, take: 2, taughtOnTheTake: true, asking: false });
  });

  it("notes something taught only while a take shows in it", () => {
    expect(taughtWhile(onATake, true)).toEqual(taught);
    expect(taughtWhile(onATake, false)).toEqual(onATake);
    expect(taughtWhile(open, false)).toEqual(open);
    expect(taughtWhile(null, true)).toBeNull();
  });

  it("looks at the take again after a keyboard take, with what was taught still to apply", () => {
    expect(afterATake(taught, { beatboxed: false })).toEqual({ ...taught, take: 2 });
  });

  it("shows the new take after a beatbox take, which was matched with everything taught, so nothing is left to apply", () => {
    expect(afterATake(taught, { beatboxed: true })).toEqual({ ...onATake, take: 2 });
  });

  it("stays without a take after a take when it was opened without one, and stays shut when shut", () => {
    expect(afterATake(open, { beatboxed: true })).toEqual(open);
    expect(afterATake(null, { beatboxed: true })).toBeNull();
  });

  it("looks at the take again when another project opens", () => {
    expect(takeLookedAtAgain(taught)).toEqual({ ...taught, take: 2 });
    expect(takeLookedAtAgain(open)).toEqual(open);
    expect(takeLookedAtAgain(null)).toBeNull();
  });

  it("has nothing left to apply once SAW has no take to show", () => {
    expect(withNoTakeToShow(taught)).toEqual(onATake);
    expect(withNoTakeToShow(open)).toEqual(open);
    expect(withNoTakeToShow(null)).toBeNull();
  });

  it("shows no take while a take is being recorded, and the same take again after", () => {
    expect(takeToShow(onATake, { recording: false })).toBe(1);
    expect(takeToShow(onATake, { recording: true })).toBeNull();
    expect(takeToShow(open, { recording: false })).toBeNull();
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
