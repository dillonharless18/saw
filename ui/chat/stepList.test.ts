import { describe, expect, it } from "vitest";

import { stepsSummary, withSteps } from "./stepList";

describe("the folded step list's one line", () => {
  it("names one step", () => {
    expect(stepsSummary(["Wrote Drums, bars 1 to 16"])).toBe("1 step: wrote Drums, bars 1 to 16");
  });

  it("names two steps in full", () => {
    expect(stepsSummary(["Wrote Drums, bars 1 to 16", "Added a bass track"])).toBe(
      "2 steps: wrote Drums, bars 1 to 16; added a bass track",
    );
  });

  it("names the first two of many and says there are more", () => {
    const steps = ["Wrote Drums, bars 1 to 16", "Added a bass track", ...Array.from({ length: 10 }, (_, n) => `Wrote Bass, bar ${n + 1}`)];
    expect(stepsSummary(steps)).toBe("12 steps: wrote Drums, bars 1 to 16; added a bass track…");
  });
});

describe("which entry a reply's steps stay under", () => {
  const steps = ["Wrote Drums, bars 1 to 4"];

  it("puts them under Claude's words, not the notice after them", () => {
    expect(withSteps([{ from: "claude", text: "Partly." }, { from: "notice", text: "You stopped this reply." }], steps)).toEqual([
      { from: "claude", text: "Partly.", steps },
      { from: "notice", text: "You stopped this reply." },
    ]);
  });

  it("puts them under the notice when Claude said nothing", () => {
    expect(withSteps([{ from: "notice", text: "Cut off.", offersCarryOn: true }], steps)).toEqual([
      { from: "notice", text: "Cut off.", offersCarryOn: true, steps },
    ]);
  });

  it("leaves a reply with no steps as it was", () => {
    const said = [{ from: "claude" as const, text: "Hello." }];
    expect(withSteps(said, [])).toEqual(said);
  });
});
