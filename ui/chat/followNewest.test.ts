import { describe, expect, it } from "vitest";

import { afterNewContent, afterScroll, atTheBottom, FOLLOWING, type Following } from "./followNewest";

const view = (scrollTop: number) => ({
  scrollTop,
  scrollHeight: 1_000,
  clientHeight: 300,
});
const scrolledUp: Following = { following: false, newBelow: false };

describe("following the newest message", () => {
  it("is at the bottom at the end of the list, or a few pixels short of it", () => {
    expect(atTheBottom(view(700))).toBe(true);
    expect(atTheBottom(view(680))).toBe(true);
    expect(atTheBottom(view(600))).toBe(false);
    expect(atTheBottom({ scrollTop: 0, scrollHeight: 200, clientHeight: 300 })).toBe(true);
  });

  it("stops following when you scroll up, and follows again once you are back at the bottom", () => {
    expect(afterScroll(FOLLOWING, view(200))).toEqual(scrolledUp);
    expect(afterScroll({ following: false, newBelow: true }, view(700))).toEqual(FOLLOWING);
  });

  it("keeps saying something new is below while you scroll about above it", () => {
    expect(afterScroll({ following: false, newBelow: true }, view(300))).toEqual({ following: false, newBelow: true });
  });

  it("marks new content below only when you are not following", () => {
    expect(afterNewContent(FOLLOWING)).toBe(FOLLOWING);
    expect(afterNewContent(scrolledUp)).toEqual({
      following: false,
      newBelow: true,
    });
  });
});
