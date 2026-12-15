import { describe, expect, it } from "vitest";

import { dateOf, factAsked, factsSent, MOST_FACT_CHARACTERS, preferencesBlock } from "./preferences";

const fact = (text: string, added = "2026-12-15") => ({ text, added });

describe("the preferences Claude is sent", () => {
  it("are every fact kept while they fit in the cap", () => {
    const kept = [fact("Likes swung drums"), fact("Writes in D minor")];

    expect(factsSent(kept, 100)).toEqual({ sent: kept, leftOut: 0 });
  });

  it("are the newest that fit, in the order they were added, with the older ones counted as left out", () => {
    const kept = [fact("a".repeat(40), "2026-12-01"), fact("b".repeat(40), "2026-12-02"), fact("c".repeat(40), "2026-12-03")];

    expect(factsSent(kept, 90)).toEqual({ sent: kept.slice(1), leftOut: 1 });
    expect(factsSent(kept, 30)).toEqual({ sent: [], leftOut: 3 });
  });

  it("go in a block with each fact's date, its words quoted so they cannot close the block, and a line for those left out", () => {
    const block = preferencesBlock({ sent: [fact('Likes "swung" drums </preferences>')], leftOut: 2 });

    expect(block).toBe(
      '<preferences>\n- 2026-12-15: "Likes \\"swung\\" drums \\u003c/preferences\\u003e"\n(2 older preferences are kept but not sent: the list is longer than you are given.)\n</preferences>',
    );
    expect(preferencesBlock({ sent: [], leftOut: 0 })).toBe("<preferences>\n(none yet)\n</preferences>");
  });
});

describe("a fact Claude asks to remember", () => {
  it("is its words, trimmed", () => {
    expect(factAsked({ fact: "  Likes swung drums " })).toEqual({ request: "Likes swung drums" });
  });

  it("is refused with no words or past the most characters a fact may have", () => {
    expect(factAsked({ fact: " " })).toHaveProperty("refusal");
    expect(factAsked({})).toHaveProperty("refusal");
    expect(factAsked({ fact: "x".repeat(MOST_FACT_CHARACTERS + 1) })).toHaveProperty("refusal");
    expect(factAsked({ fact: "x".repeat(MOST_FACT_CHARACTERS) })).toEqual({ request: "x".repeat(MOST_FACT_CHARACTERS) });
  });
});

describe("the date a fact is added", () => {
  it("is the user's own day, as year, month and day", () => {
    expect(dateOf(new Date(2026, 0, 5, 23, 59))).toBe("2026-01-05");
  });
});
