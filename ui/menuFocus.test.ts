import { describe, expect, it } from "vitest";

import { steppedItem } from "./menuFocus";

describe("moving between a menu's items by key", () => {
  it.each([
    ["ArrowDown", 0, 1],
    ["ArrowDown", 2, 0],
    ["ArrowDown", -1, 0],
    ["ArrowUp", 1, 0],
    ["ArrowUp", 0, 2],
    ["ArrowUp", -1, 2],
    ["Home", 2, 0],
    ["End", 0, 2],
  ])("%s from item %i of three goes to item %i", (key, from, to) => {
    expect(steppedItem(from, 3, key)).toBe(to);
  });

  it("leaves other keys, and a menu with nothing to choose, alone", () => {
    expect(steppedItem(0, 3, "a")).toBeNull();
    expect(steppedItem(-1, 0, "ArrowDown")).toBeNull();
  });
});
