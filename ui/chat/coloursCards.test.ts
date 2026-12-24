import { describe, expect, it } from "vitest";

import type { ColoursChanged } from "../themes/coloursByClaude";
import { coloursCardShows, NO_COLOURS_CARDS, withColoursCard, withColoursState } from "./coloursCards";

const sunset: ColoursChanged = { keep: "Sunset", name: "Sunset", theme: null, made: false, turned: [], before: "SAW" };

describe("a card for the colours Claude changed", () => {
  it("offers its buttons while the colours kept are still the ones it set", () => {
    const card = withColoursCard(NO_COLOURS_CARDS, 1, sunset).get(1)!;

    expect(coloursCardShows(card, "Sunset")).toBe("buttons");
    expect(coloursCardShows(card, null)).toBe("buttons");
  });

  it("says the colours changed since once something else is kept, and offers nothing", () => {
    expect(coloursCardShows(withColoursCard(NO_COLOURS_CARDS, 1, sunset).get(1)!, "Ocean")).toBe("changedSince");
  });

  it("says what was answered, whatever is kept now", () => {
    const cards = withColoursCard(NO_COLOURS_CARDS, 1, sunset);

    expect(coloursCardShows(withColoursState(cards, 1, { now: "putBack" }).get(1)!, "SAW")).toBe("putBack");
    expect(coloursCardShows(withColoursState(cards, 1, { now: "saved", as: "Dusk" }).get(1)!, "Dusk")).toBe("saved");
    expect(coloursCardShows(withColoursState(cards, 1, { now: "kept" }).get(1)!, "Ocean")).toBe("kept");
  });

  it("settles an open card as changed since once Claude changes the colours again, even when they are put back to it", () => {
    const ocean: ColoursChanged = { ...sunset, keep: "Ocean", name: "Ocean", before: "Sunset" };
    const cards = withColoursCard(withColoursCard(NO_COLOURS_CARDS, 1, sunset), 2, ocean);

    expect(coloursCardShows(cards.get(1)!, "Sunset")).toBe("changedSince");
    expect(coloursCardShows(cards.get(2)!, "Ocean")).toBe("buttons");
  });

  it("leaves an answered card as it was when Claude changes the colours again", () => {
    const answered = withColoursState(withColoursCard(NO_COLOURS_CARDS, 1, sunset), 1, { now: "kept" });

    expect(coloursCardShows(withColoursCard(answered, 2, sunset).get(1)!, "Sunset")).toBe("kept");
  });

  it("leaves the cards as they are when asked about one it does not hold", () => {
    expect(withColoursState(NO_COLOURS_CARDS, 9, { now: "kept" })).toBe(NO_COLOURS_CARDS);
  });
});
