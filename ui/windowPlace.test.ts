import { describe, expect, it } from "vitest";

import { placedWithin } from "./windowPlace";

const viewport = { width: 1000, height: 700 };
const size = { width: 300, height: 400 };

describe("a floating window's place", () => {
  it("goes where it is moved while it fits", () => {
    expect(placedWithin({ left: 200, top: 100 }, size, viewport)).toEqual({ left: 200, top: 100 });
  });

  it("stays inside SAW's window when moved past an edge", () => {
    expect(placedWithin({ left: -50, top: -20 }, size, viewport)).toEqual({ left: 0, top: 0 });
    expect(placedWithin({ left: 900, top: 600 }, size, viewport)).toEqual({ left: 700, top: 300 });
  });

  it("keeps its top left corner showing when it is bigger than SAW's window", () => {
    expect(placedWithin({ left: 40, top: 40 }, { width: 1200, height: 900 }, viewport)).toEqual({ left: 0, top: 0 });
  });
});
