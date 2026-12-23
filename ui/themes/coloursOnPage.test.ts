import { afterEach, describe, expect, it } from "vitest";

import { coloursOf } from "./coloursOf";
import { coloursStylesheet, putColoursOnPage } from "./coloursOnPage";
import { galleryTheme } from "./gallery";
import { THEME_TOKENS } from "./tokens";

const sunset = galleryTheme("Sunset")!.theme!;
const midnight = galleryTheme("Midnight")!.theme!;
const onThePage = () => [...document.querySelectorAll("style#saw-colours")];

afterEach(() => putColoursOnPage(document, null));

describe("a theme's colours as stylesheet text", () => {
  const sheet = coloursStylesheet(sunset);
  const [dark, light] = sheet.split("\n\n");

  it("sets every token for the dark side on the page's root, then for the light side where the page's data-theme says light, as theme.css does", () => {
    expect(sheet.split("\n\n")).toHaveLength(2);
    expect(dark.startsWith(":root {\n")).toBe(true);
    expect(light.startsWith(':root[data-theme="light"] {\n')).toBe(true);
    for (const token of THEME_TOKENS) {
      expect(dark).toContain(`\n  ${token}: ${coloursOf(sunset, "dark").tokens[token]};\n`);
      expect(light).toContain(`\n  ${token}: ${coloursOf(sunset, "light").tokens[token]};\n`);
    }
  });

  it("sets nothing else: no rule but the two, no token the stylesheet keeps to itself", () => {
    expect(sheet.match(/\{/g)).toHaveLength(2);
    expect(sheet.match(/--[\w-]+:/g)).toHaveLength(2 * THEME_TOKENS.length);
    expect(sheet).not.toMatch(/--(lit-fill|bus-fill|clip-edge-held|kit-brass|kit-ink|note-behind|clip-gap|outside-proposal)/);
  });

  it("is no text at all for SAW's own look", () => {
    expect(coloursStylesheet(null)).toBe("");
  });
});

describe("a theme's colours put on the page", () => {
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

  it("leave a page that never had a theme alone", () => {
    putColoursOnPage(document, null);
    expect(onThePage()).toEqual([]);
  });
});
