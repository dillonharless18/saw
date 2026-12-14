import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { declares, rule } from "./testing/themeRules";

const theme = readFileSync(join(__dirname, "theme.css"), "utf8");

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

  it("keeps the glide field on its own line, never wrapped", () => {
    expect(declares(".track-glide", "white-space", "nowrap")).toBe(true);
  });
});

describe("one track's block", () => {
  it("leaves more room between two tracks than between the lines inside one", () => {
    expect(pixels(".track-row", "padding")).toBeGreaterThanOrEqual(2 * pixels(".track-row", "gap"));
    expect(declares(".track-row", "border-bottom", "2px solid var\\(--divider\\)")).toBe(true);
  });

  it("gives the Vol fader its line's width, beside Duplicate and Delete when they have no line of their own", () => {
    expect(declares(".track-mix", "display", "flex")).toBe(true);
    expect(declares(".track-mix .track-volume", "flex", "1")).toBe(true);
  });

  it("makes M and S, on the name's line, 24 by 24 px or more", () => {
    expect(declares(".track-head .track-switch", "min-width", "24px")).toBe(true);
    expect(declares(".track-head .track-switch", "min-height", "24px")).toBe(true);
  });

  it("draws the pan and send knobs 22 px across and the icon switches 20 px across and 24 px high", () => {
    expect(declares(".knob", "width", "22px")).toBe(true);
    expect(declares(".knob", "height", "22px")).toBe(true);
    expect(declares(".track-switches .track-icon-switch", "min-width", "20px")).toBe(true);
    expect(declares(".track-switches .track-switch", "min-height", "24px")).toBe(true);
    expect(declares(".track-icon-switch svg", "width", "14px")).toBe(true);
  });

  it("names a knob with a short label beside it, in the sliders' quiet colour", () => {
    expect(declares(".knob-label", "color", "var\\(--text-muted\\)")).toBe(true);
  });

  it("draws the switches for other tracks' notes small, on one line each, sized to their words", () => {
    const behind = ".track-switches .track-switch";
    expect(declares(behind, "flex", "none")).toBe(true);
    expect(declares(behind, "white-space", "nowrap")).toBe(true);
    expect(declares(behind, "min-height", "24px")).toBe(true);
    expect(declares(behind, "font-size", "11px")).toBe(true);
  });

  it("marks a switch for other tracks' notes as on with a grey fill and a --text edge, not the accent", () => {
    const on = rule('.track-switches .track-switch[aria-pressed="true"]');
    expect(declares('.track-switches .track-switch[aria-pressed="true"]', "background", "var\\(--surface-raised\\)")).toBe(true);
    expect(declares('.track-switches .track-switch[aria-pressed="true"]', "border-color", "var\\(--text\\)")).toBe(true);
    expect(on).not.toContain("accent");
    expect(declares('.track-switches .track-switch[aria-pressed="false"]', "border-color", "var\\(--switch-off-border\\)")).toBe(true);
    expect(declares('.track-switches .track-switch[aria-pressed="false"]', "color", "var\\(--text-muted\\)")).toBe(true);
  });

  it("still dashes an overruled switch: its rule comes after the quieter look, which it would otherwise lose to", () => {
    const at = (selector: string) => theme.indexOf(`\n${selector} {`);
    expect(at('.track-switches .track-switch[aria-pressed="true"]')).toBeGreaterThan(-1);
    expect(at(".track-switch.is-overruled[aria-pressed=\"true\"]")).toBeGreaterThan(at('.track-switches .track-switch[aria-pressed="true"]'));
  });

  it("draws the trash can at the tools' icon size", () => {
    expect(declares("button.track-tool svg", "width", "14px")).toBe(true);
    expect(declares("button.track-tool svg", "height", "14px")).toBe(true);
  });
});
