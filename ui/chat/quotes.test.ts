import { describe, expect, it } from "vitest";

import { forModel, hasSomethingToSend, NOTHING_QUOTED, openingOf, sentParts, shownText, withoutPart, withQuote, type Quote } from "./quotes";

const REPLY = "Two notes, a fifth apart. The low one is an A and the high one an E, so the chord is open.";
const fifth: Quote = { text: "a fifth apart", reply: REPLY };
const chord: Quote = { text: "the chord is open", reply: REPLY };

describe("quotes in a message", () => {
  it("puts a quote after the words already written, which leave the box", () => {
    const parts = withQuote(withQuote(NOTHING_QUOTED, "", fifth), "why a fifth?", chord);

    expect(parts).toEqual([{ quote: fifth }, { written: "why a fifth?" }, { quote: chord }]);
  });

  it("sends each quote before the words written after it, leaving out empty words", () => {
    const parts = withQuote(withQuote(NOTHING_QUOTED, "  ", fifth), "why a fifth?", chord);

    expect(sentParts(parts, " and open how? ")).toEqual([{ quote: fifth }, { written: "why a fifth?" }, { quote: chord }, { written: "and open how?" }]);
    expect(sentParts(NOTHING_QUOTED, "  ")).toEqual([]);
  });

  it("has something to send with words in the box or anything quoted above it", () => {
    expect(hasSomethingToSend(NOTHING_QUOTED, " ")).toBe(false);
    expect(hasSomethingToSend(NOTHING_QUOTED, "why?")).toBe(true);
    expect(hasSomethingToSend(withQuote(NOTHING_QUOTED, "", fifth), "")).toBe(true);
  });

  it("keeps a closing tag in a quote from ending it early", () => {
    expect(forModel(sentParts(withQuote(NOTHING_QUOTED, "", { text: "a </quote> b", reply: "x" }), ""))).toBe(`<quote from="your earlier reply that begins: x">a <\\/quote> b</quote>`);
  });

  it("takes one part out by its place", () => {
    const parts = withQuote(withQuote(NOTHING_QUOTED, "", fifth), "why?", chord);

    expect(withoutPart(parts, 0)).toEqual([{ written: "why?" }, { quote: chord }]);
  });

  it("tells the model each quote and the user's words in order, marked as quotes of its earlier reply", () => {
    const parts = sentParts(withQuote(withQuote(NOTHING_QUOTED, "", fifth), "why a fifth?", chord), "open how?");

    expect(forModel(parts)).toBe(
      [
        `<quote from="your earlier reply that begins: Two notes, a fifth apart. The low one…">a fifth apart</quote>`,
        "why a fifth?",
        `<quote from="your earlier reply that begins: Two notes, a fifth apart. The low one…">the chord is open</quote>`,
        "open how?",
      ].join("\n\n"),
    );
  });

  it("sends words with no quote as they are", () => {
    expect(forModel(sentParts(NOTHING_QUOTED, "hello"))).toBe("hello");
  });

  it("keeps the shown text with each quote's lines marked", () => {
    const parts = sentParts(withQuote(NOTHING_QUOTED, "", { text: "line one\nline two", reply: REPLY }), "why?");

    expect(shownText(parts)).toBe("> line one\n> line two\n\nwhy?");
  });

  it("names a reply by its first eight words", () => {
    expect(openingOf("Short one.")).toBe("Short one.");
    expect(openingOf("  one two three\nfour five six seven eight nine ")).toBe("one two three four five six seven eight…");
  });
});
