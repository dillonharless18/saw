import { describe, expect, it } from "vitest";

import { randomColourTheme } from "../testing/randomColourThemes";
import { seededRandom } from "../testing/seededRandom";
import { coloursOf } from "./coloursOf";
import { alreadyWorkedOut, stillToWorkOut, workedOutOnce } from "./workedOut";

const SEED = 51;
const random = seededRandom(SEED);
const [first, second, third, fourth] = Array.from({ length: 4 }, () => randomColourTheme(random));

describe("a colour theme's colours, worked out once", () => {
  it("are the engine's own, and the same ones handed back however often they are asked for", () => {
    expect(alreadyWorkedOut(first, "dark")).toBeNull();

    const worked = workedOutOnce(first, "dark");

    expect(worked).toEqual(coloursOf(first, "dark"));
    expect(workedOutOnce(first, "dark")).toBe(worked);
    expect(alreadyWorkedOut(first, "dark")).toBe(worked);
  });

  it("are kept for each side on its own", () => {
    workedOutOnce(second, "light");

    expect(alreadyWorkedOut(second, "light")).not.toBeNull();
    expect(alreadyWorkedOut(second, "dark")).toBeNull();
  });
});

describe("what is still to work out", () => {
  it("is every theme on the first side, then every theme on the next, leaving out what is already kept", () => {
    workedOutOnce(third, "light");

    expect(stillToWorkOut([third, fourth], ["light", "dark"])).toEqual([
      { theme: fourth, side: "light" },
      { theme: third, side: "dark" },
      { theme: fourth, side: "dark" },
    ]);
  });

  it("is nothing when there are no themes", () => {
    expect(stillToWorkOut([], ["dark", "light"])).toEqual([]);
  });
});
