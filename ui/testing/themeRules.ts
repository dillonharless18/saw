import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";

export const themeText = readFileSync(join(__dirname, "..", "theme.css"), "utf8");

const blockOpening = (opening: string) => {
  const at = themeText.indexOf(opening);
  if (at === -1) throw new Error(`theme.css has no "${opening}" block`);
  return themeText.slice(at, themeText.indexOf("}", at));
};

export const tokenBlocks = { dark: blockOpening(":root {"), light: blockOpening(':root[data-theme="light"] {') } as const;

export const rule = (selector: string) => {
  const at = themeText.indexOf(`\n${selector} {`);
  expect(at).toBeGreaterThan(-1);
  return themeText.slice(at, themeText.indexOf("}", at));
};

const declaresIn = (body: string, property: string, value: string) => new RegExp(`\\s${property}:\\s*${value};`).test(body);

export const declares = (selector: string, property: string, value: string) => declaresIn(rule(selector), property, value);

const mediaBlock = (query: string) => {
  const at = themeText.indexOf(`\n@media ${query} {`);
  expect(at).toBeGreaterThan(-1);
  const end = themeText.indexOf("\n}", at);
  return themeText.slice(at, end);
};

export const declaresWhen = (query: string, selector: string, property: string, value: string) => {
  const block = mediaBlock(query);
  const at = block.indexOf(`\n  ${selector} {`);
  expect(at).toBeGreaterThan(-1);
  return declaresIn(block.slice(at, block.indexOf("}", at)), property, value);
};

export const zIndexOf = (selector: string) => {
  const found = /\sz-index:\s*(-?\d+);/.exec(rule(selector));
  if (!found) throw new Error(`${selector} sets no z-index`);
  return Number(found[1]);
};

export const token = (selector: string, property: string) => {
  const found = new RegExp(`\\s${property}:\\s*var\\((--[\\w-]+)\\);`).exec(rule(selector));
  if (!found) throw new Error(`${selector} sets no ${property} token`);
  return found[1];
};

export const allRules = () =>
  [...themeText.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selectors, body]) => ({
    selectors: selectors.split(",").map((each) => each.trim().split("\n").pop()!.trim()),
    body,
  }));

export const declaresLast = (selector: string, property: string, value: string) =>
  declaresIn(allRules().filter(({ selectors }) => selectors.includes(selector)).at(-1)?.body ?? "", property, value);

const tokensIn = (block: string) => Object.fromEntries([...block.matchAll(/\s(--[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value.trim()]));

export const stylesheetColours = (name: "dark" | "light"): Record<string, string> => {
  const dark = tokensIn(tokenBlocks.dark);
  return name === "dark" ? dark : { ...dark, ...tokensIn(tokenBlocks.light) };
};
