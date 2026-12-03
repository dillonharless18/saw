import { describe, expect, it } from "vitest";

import { afterNewContent, afterScroll, atTheBottom, FOLLOWING, type Following } from "./followNewest";

const view = (scrollTop: number, scrollHeight = 1_000) => ({ scrollTop, scrollHeight, clientHeight: 300 });
const scrolledUp: Following = { following: false, newBelow: false };
const newBelow: Following = { following: false, newBelow: true };

describe("following the newest message", () => {
  it("is at the bottom at the end of the list, or a few pixels short of it", () => {
    expect(atTheBottom(view(700))).toBe(true);
    expect(atTheBottom(view(680))).toBe(true);
    expect(atTheBottom(view(600))).toBe(false);
    expect(atTheBottom(view(0, 200))).toBe(true);
  });

  it("stops following when you scroll up, and follows again once you are back at the bottom", () => {
    expect(afterScroll(FOLLOWING, view(200), 700)).toEqual(scrolledUp);
    expect(afterScroll(newBelow, view(700), 200)).toEqual(FOLLOWING);
  });

  it("keeps following when the list grew under its own scroll to the end, though that is no longer the bottom", () => {
    expect(afterScroll(FOLLOWING, view(700, 1_200), 700)).toBe(FOLLOWING);
    expect(afterScroll(FOLLOWING, view(700, 1_200), 500)).toBe(FOLLOWING);
  });

  it("keeps saying something new is below while you scroll about above it", () => {
    expect(afterScroll(newBelow, view(300), 400)).toEqual(newBelow);
    expect(afterScroll(newBelow, view(400), 300)).toEqual(newBelow);
  });

  it("marks new content below only when you are not following", () => {
    expect(afterNewContent(FOLLOWING)).toBe(FOLLOWING);
    expect(afterNewContent(scrolledUp)).toEqual(newBelow);
  });
});
