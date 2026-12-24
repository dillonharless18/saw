import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { tokenBlocks } from "../testing/themeRules";
import { takeStyleOffRoot } from "../testing/rootStyle";
import { coloursOf } from "./coloursOf";
import { coloursStylesheet, putColoursOnPage, showColours } from "./coloursOnPage";
import { galleryColourTheme, SAWS_OWN_COLOURS } from "./gallery";
import { COLOUR_TOKENS } from "./tokens";

const sunset = galleryColourTheme("Sunset")!.theme!;
const midnight = galleryColourTheme("Midnight")!.theme!;
const onThePage = () => [...document.querySelectorAll("style#saw-colours")];

const sawsOwnPage = () => {
  takeStyleOffRoot();
  showColours(document, SAWS_OWN_COLOURS);
};

beforeEach(sawsOwnPage);
afterEach(sawsOwnPage);

describe("a colour theme's colours as stylesheet text", () => {
  const sheet = coloursStylesheet(sunset);
  const [dark, light] = sheet.split("\n\n");

  it("sets every token for the dark side on the page's root, then for the light side where the page's data-theme says light, as theme.css does", () => {
    expect(sheet.split("\n\n")).toHaveLength(2);
    expect(dark.split("\n")[0]).toBe(tokenBlocks.dark.split("\n")[0]);
    expect(light.split("\n")[0]).toBe(tokenBlocks.light.split("\n")[0]);
    const made = { dark: coloursOf(sunset, "dark").tokens, light: coloursOf(sunset, "light").tokens };
    for (const token of COLOUR_TOKENS) {
      expect(dark).toContain(`\n  ${token}: ${made.dark[token]};\n`);
      expect(light).toContain(`\n  ${token}: ${made.light[token]};\n`);
    }
  });

  it("sets nothing else: no rule but the two, no token the stylesheet keeps to itself", () => {
    expect(sheet.match(/\{/g)).toHaveLength(2);
    expect(sheet.match(/--[\w-]+:/g)).toHaveLength(2 * COLOUR_TOKENS.length);
    expect(sheet).not.toMatch(/--(lit-fill|bus-fill|clip-edge-held|kit-brass|kit-ink|note-behind|outside-proposal)/);
  });

  it("is no text at all for SAW's own look", () => {
    expect(coloursStylesheet(null)).toBe("");
  });
});

describe("a colour theme's colours put on the page", () => {
  it("are one style element at the end of the head, after the stylesheet they change", () => {
    putColoursOnPage(document, sunset);
    expect(onThePage()).toHaveLength(1);
    expect(document.head.lastElementChild).toBe(onThePage()[0]);
    expect(onThePage()[0].textContent).toBe(coloursStylesheet(sunset));
  });

  it("are changed in place for another theme", () => {
    putColoursOnPage(document, sunset);
    putColoursOnPage(document, midnight);
    expect(onThePage()).toHaveLength(1);
    expect(onThePage()[0].textContent).toBe(coloursStylesheet(midnight));
  });

  it("are taken off again for SAW's own look, leaving the page as the stylesheet has it", () => {
    putColoursOnPage(document, sunset);
    putColoursOnPage(document, null);
    expect(onThePage()).toEqual([]);
    expect(document.documentElement.getAttribute("style")).toBeNull();
  });

  it("leave a page that never had a colour theme alone", () => {
    putColoursOnPage(document, null);
    expect(onThePage()).toEqual([]);
  });
});

describe("a gallery colour theme shown on the page", () => {
  const named = () => document.documentElement.dataset.colourTheme;

  it("puts its colours on the page and its name on the page's root, where the piano roll watches for a change", () => {
    showColours(document, galleryColourTheme("Sunset")!);
    expect(onThePage()[0].textContent).toBe(coloursStylesheet(sunset));
    expect(named()).toBe("Sunset");

    showColours(document, galleryColourTheme("Midnight")!);
    expect(onThePage()[0].textContent).toBe(coloursStylesheet(midnight));
    expect(named()).toBe("Midnight");
  });

  it("leaves nothing on the page for SAW's own: no colours and no name", () => {
    showColours(document, galleryColourTheme("Sunset")!);
    showColours(document, SAWS_OWN_COLOURS);
    expect(onThePage()).toEqual([]);
    expect(named()).toBeUndefined();
  });
});
