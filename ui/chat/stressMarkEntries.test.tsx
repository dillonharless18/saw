import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { NO_WORD_MARKS } from "../model/wordStress/wordsMarked";
import { declares } from "../testing/themeRules";
import { StressMarkList } from "./StressMarkList";

afterEach(cleanup);

const nothing = () => undefined;

function renderTonight() {
  render(
    <StressMarkList
      wordMarks={{ ...NO_WORD_MARKS, stressOverrides: { en: { tonight: "01" } }, syllableSplits: { en: { tonight: "to-night" } } }}
      offered={[]}
      places={[]}
      onClear={nothing}
      onClearPlace={nothing}
      onSplit={nothing}
      onWay={nothing}
      waysOf={() => Promise.resolve([])}
    />,
  );
  return screen.getByRole("list", { name: "Every stress mark" }).querySelector("li")!;
}

describe("a stress mark entry", () => {
  it("is the word's line, then one row with Clear, the field, Set and From the notes in that order", () => {
    const entry = renderTonight();
    const [line, row] = [...entry.children];

    expect(line.textContent).toBe("tonight (English): weak · STRONG; syllables typed to-night");
    expect(row.classList.contains("stress-mark-entry-row")).toBe(true);
    const controls = [
      within(entry).getByRole("button", { name: 'Clear the mark on "tonight"' }),
      within(entry).getByRole("textbox", { name: 'Syllables of "tonight", split by hyphens' }),
      within(entry).getByRole("button", { name: 'Type the syllables of "tonight"' }),
      within(entry).getByRole("button", { name: 'Take the syllables of "tonight" from the notes' }),
    ];
    expect([...row.querySelectorAll("button, input")]).toEqual(controls);
  });

  it("keeps its buttons at their own width on one line, the field taking what is left", () => {
    const list = renderTonight().parentElement!;

    expect(list.classList.contains("lyrics-list")).toBe(false);
    expect(declares(".stress-mark-entry-row", "flex-wrap", "nowrap")).toBe(true);
    expect(declares(".stress-mark-entry-row button", "flex", "none")).toBe(true);
    expect(declares(".stress-mark-entry-row button", "white-space", "nowrap")).toBe(true);
    expect(declares(".stress-mark-entry-row input", "flex", "1 1 0")).toBe(true);
  });

  it("leaves the lyrics cards' full-width buttons as they were", () => {
    expect(declares(".lyrics-list button", "width", "100%")).toBe(true);
  });
});
