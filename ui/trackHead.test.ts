import { describe, expect, it } from "vitest";

import { allRules, declares, rule } from "./testing/themeRules";

const pixels = (selector: string, property: string) => {
  const found = new RegExp(`\\s${property}:\\s*(\\d+)px[^;]*;`).exec(rule(selector));
  if (!found) throw new Error(`${selector} sets no ${property} in px`);
  return Number(found[1]);
};

describe("a track's head in the track list", () => {
  it("keeps the track's name on one line, cut with an ellipsis", () => {
    expect(declares(".track-list .track", "white-space", "nowrap")).toBe(true);
    expect(declares(".track-list .track", "overflow", "hidden")).toBe(true);
    expect(declares(".track-list .track", "text-overflow", "ellipsis")).toBe(true);
    expect(rule(".track-list .track")).not.toContain("overflow-wrap");
  });

  it("gives the name its line's whole width, and the name box the same", () => {
    expect(declares(".track-list .track", "flex", "1")).toBe(true);
    expect(declares(".track-list .track", "min-width", "0")).toBe(true);
    expect(declares(".track-name-box", "flex", "1")).toBe(true);
    expect(declares(".track-name-box", "min-width", "0")).toBe(true);
  });

  it("puts the sound menu and the Effects menu on one line, never wrapped, the sound menu with the larger share", () => {
    expect(declares(".track-menus", "display", "flex")).toBe(true);
    expect(rule(".track-menus")).not.toContain("flex-wrap");
    expect(declares(".track-sound", "flex", "3 1 0")).toBe(true);
    expect(declares(".track-sound", "min-width", "0")).toBe(true);
    expect(declares(".track-effects-menu", "flex", "2 1 0")).toBe(true);
    expect(declares(".track-effects-menu", "min-width", "0")).toBe(true);
  });
});

describe("one track's block", () => {
  it("leaves more room between two tracks than between the lines inside one", () => {
    expect(pixels(".track-row", "padding")).toBeGreaterThanOrEqual(2 * pixels(".track-row", "row-gap"));
    expect(declares(".track-row", "border-bottom", "2px solid var\\(--divider\\)")).toBe(true);
  });

  it("puts the fold arrow in a column of its own, and starts every other line of the head at one edge after it", () => {
    expect(declares(".track-row", "display", "grid")).toBe(true);
    expect(declares(".track-row", "grid-template-columns", "24px minmax\\(0, 1fr\\)")).toBe(true);
    expect(declares(".track-row > *", "grid-column", "2")).toBe(true);
    expect(declares(".track-row > .track-fold", "grid-column", "1")).toBe(true);
    expect(declares(".track-row > .track-fold", "grid-row", "1")).toBe(true);
  });

  it("leaves the head room on its right, so its controls do not run into the track list's edge", () => {
    expect(declares(".track-row", "padding", "12px 8px 12px 0")).toBe(true);
  });

  it("shares the Notes line between its two switches, each 24 px high or more and never wrapped", () => {
    expect(declares(".track-behind", "display", "flex")).toBe(true);
    expect(declares(".track-behind .track-switch", "flex", "1 1 0")).toBe(true);
    expect(declares(".track-behind .track-switch", "min-height", "24px")).toBe(true);
    expect(declares(".track-behind .track-switch", "white-space", "nowrap")).toBe(true);
    expect(declares(".track-behind-caption", "flex", "none")).toBe(true);
  });

  it("dims a switch the all-tracks switch overrules, and gives an overruled one that is on a dashed edge of the on fill and the heavier words of every switch that is on, so on and off still differ", () => {
    expect(declares(".track-switch.is-overruled", "color", "var\\(--text-muted\\)")).toBe(true);
    expect(declares('.track-switch.is-overruled[aria-pressed="true"]', "border-style", "dashed")).toBe(true);
    expect(declares('.track-switch.is-overruled[aria-pressed="true"]', "border-color", "var\\(--on-fill\\)")).toBe(true);
    const trackSwitchOn = allRules().find(({ selectors }) => selectors.includes('.track-switch[aria-pressed="true"]'));
    expect(trackSwitchOn?.body).toMatch(/\sfont-weight:\s*600;/);
    expect(rule(".track-switch.is-overruled")).not.toContain("border-style");
  });

  it("gives the Vol fader its line's width", () => {
    expect(declares(".track-mix", "display", "flex")).toBe(true);
    expect(declares(".track-mix .track-volume", "flex", "1")).toBe(true);
  });

  it("makes M and S, on the name's line, 24 by 24 px or more", () => {
    expect(declares(".track-head .track-switch", "min-width", "24px")).toBe(true);
    expect(declares(".track-head .track-switch", "min-height", "24px")).toBe(true);
  });

  it("draws the pan knob 22 px across", () => {
    expect(declares(".knob", "width", "22px")).toBe(true);
    expect(declares(".knob", "height", "22px")).toBe(true);
  });

  it("names a knob with a short label beside it, in the sliders' quiet colour", () => {
    expect(declares(".knob-label", "color", "var\\(--text-muted\\)")).toBe(true);
  });
});

describe("the track list", () => {
  it("is 280 px wide as built, a quarter wider than the 224 px it was, so a head's controls have room, and as wide as dragged after", () => {
    expect(declares(".track-list", "flex", "0 1 var\\(--track-list-width, 280px\\)")).toBe(true);
    expect(declares(".track-list", "min-width", "var\\(--track-list-least, 200px\\)")).toBe(true);
  });
});

describe("a track's menu", () => {
  it("is drawn as the other menus are, its ticks in a column of their own, its words lined up with the plain items'", () => {
    expect(declares(".track-menu-tick", "width", "12px")).toBe(true);
    expect(declares('.track-menu [role="menuitem"]', "padding-left", "20px")).toBe(true);
  });

  it("says an overruled switch's note smaller and quieter, under its words", () => {
    expect(declares(".track-menu-note", "display", "block")).toBe(true);
    expect(declares(".track-menu-note", "color", "var\\(--text-muted\\)")).toBe(true);
  });
});
