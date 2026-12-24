import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { allRules, declares, stylesheetColours } from "./testing/themeRules";
import { ON_FILL, ON_TEXT } from "./themeContrast";

const THE_MAIN_ACTION = ["button.primary", ".question-recommended"];

const WHAT_YOU_ARE_WORKING_ON = [
  ".track-list .track.is-selected",
  ".track-list .track.is-shown",
  ".mix-strip.is-selected .mix-strip-foot",
  ".song-map-row.is-showing .song-map-lane",
  '.side-strip button[aria-pressed="true"]',
  '.settings-panes > button[aria-selected="true"]',
  '.teach-views > button[aria-selected="true"]',
  ".lyrics-switch button.is-chosen",
  '.lyrics-list button[aria-pressed="true"]',
  ".teach-track-pad.is-picked",
  ".teach-track-row.is-picked",
  ".teach-stack.is-picked",
  '.teach-stack-pad[aria-pressed="true"]',
  ".kit-piece.is-picked .kit-piece-face",
  '.automation-lane-point[data-selected="true"]::after',
  ".automation-lane-box",
  ".track-name-box",
  ".clip-name-box",
  ".lyric-box",
];

const WHERE_WHAT_YOU_MOVE_LANDS = [
  ".track-row.drops-above::before",
  ".track-row.drops-below::after",
  ".mix-strip.is-drop-target",
  ".teach-track-row.is-over",
  ".teach-stack.is-over",
  ".kit-piece.is-over .kit-piece-face",
];

const THE_KEYBOARDS_FOCUS = [/:focus-visible/, /^\.clip-menu \[role\^="menuitem"\]:hover:not\(:disabled\)$/, /^\.stress-mark:hover$/];

const LEFT_FOR_THEIR_OWN_TICKETS = [".song-map-cycle.is-on", ".stress-mark.is-yours"];

const THE_TOKENS = [":root", ".saws-own-colours"];

const allowed = (selector: string) =>
  [...THE_MAIN_ACTION, ...WHAT_YOU_ARE_WORKING_ON, ...WHERE_WHAT_YOU_MOVE_LANDS, ...LEFT_FOR_THEIR_OWN_TICKETS, ...THE_TOKENS].includes(selector) ||
  THE_KEYBOARDS_FOCUS.some((focus) => focus.test(selector));

const usesTheAccent = (body: string) => /var\(--(accent|accent-as-words|lit-fill)\)/.test(body);

describe("the accent", () => {
  it("is drawn only on a screen's main action and on what you are working on, besides the keyboard's focus and two uses with tickets of their own", () => {
    const elsewhere = allRules()
      .filter(({ body }) => usesTheAccent(body))
      .flatMap(({ selectors }) => selectors)
      .filter((selector) => !allowed(selector));
    expect(elsewhere).toEqual([]);
  });

  it("is passed on only to the tint of what you are working on and to the clip edge you hold", () => {
    const fromTheAccent = Object.entries(stylesheetColours("dark"))
      .filter(([, value]) => value.includes("var(--accent)"))
      .map(([token]) => token);
    expect(fromTheAccent.sort()).toEqual(["--clip-edge-held", "--lit-fill"]);
  });

  it("is painted on the piano roll's canvas only as the held clip edge, and on the ruler only as the cycle's bar (bugs 553)", () => {
    const painter = (file: string) => readFileSync(join(__dirname, "pianoRoll", file), "utf8");
    expect(painter("paintRoll.ts")).not.toContain('"--accent"');
    expect(painter("paintRoll.ts")).toContain('clipEdgeHeld: "--clip-edge-held"');
    expect(painter("rulerPicture.ts")).toContain('const CYCLE_COLOURS_ON = { shade: "cycleRegion", bar: "accent" }');
    expect(painter("rulerPicture.ts").match(/"accent"/g)).toHaveLength(2);
  });

  it("lights no switch that is on: those are filled with the on fill", () => {
    const onSwitches = ['.toolbar-switch[aria-pressed="true"]', '.effect-slot-switch[aria-pressed="true"]', '.settings-choice .segmented > button[aria-pressed="true"]', '.colour-tile[aria-selected="true"]'];
    for (const selector of onSwitches) expect(declares(selector, "background", "var\\(--on-fill\\)"), selector).toBe(true);
  });

  it("leaves the fader's, slider's and knob's fill neutral", () => {
    expect(declares(".slider-fill", "background", "var\\(--text\\)")).toBe(true);
    expect(declares(".upright-fader-fill", "background", "var\\(--text\\)")).toBe(true);
    expect(declares(".knob-value", "stroke", "var\\(--text\\)")).toBe(true);
  });

  it("shows a control held by a curve by its shape, a hollow thumb or a dashed pointer, not by the accent", () => {
    expect(declares(".slider-set-elsewhere .slider-thumb", "background", "var\\(--surface\\)")).toBe(true);
    expect(declares(".upright-fader.slider-set-elsewhere .upright-fader-thumb", "background", "var\\(--surface\\)")).toBe(true);
    expect(declares(".knob.slider-set-elsewhere .knob-pointer", "stroke-dasharray", "2 1.5")).toBe(true);
  });
});

describe("the on fill", () => {
  it("is the quiet text's grey with the page's colour for words, which every theme holds at 4.5 to 1", () => {
    expect([ON_FILL, ON_TEXT]).toEqual(["--text-muted", "--bg"]);
  });
});
