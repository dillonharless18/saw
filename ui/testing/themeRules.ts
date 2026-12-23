import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";

const theme = readFileSync(join(__dirname, "..", "theme.css"), "utf8");

const blockOpening = (opening: string) => {
  const at = theme.indexOf(opening);
  if (at === -1) throw new Error(`theme.css has no "${opening}" block`);
  return theme.slice(at, theme.indexOf("}", at));
};

export const tokenBlocks = { dark: blockOpening(":root {"), light: blockOpening(':root[data-theme="light"] {') } as const;

export const tokensOf = (block: string): Record<string, string> => Object.fromEntries([...block.matchAll(/\s(--[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value]));

const darkTokens = tokensOf(tokenBlocks.dark);

export const stylesheetTokens = { dark: darkTokens, light: { ...darkTokens, ...tokensOf(tokenBlocks.light) } } as const;

export const tokensWritingWords = (): string[] => [...new Set([...theme.matchAll(/\n\s*color:\s*var\((--[\w-]+)\);/g)].map(([, name]) => name))];

export const rule = (selector: string) => {
  const at = theme.indexOf(`\n${selector} {`);
  expect(at).toBeGreaterThan(-1);
  return theme.slice(at, theme.indexOf("}", at));
};

const declaresIn = (body: string, property: string, value: string) => new RegExp(`\\s${property}:\\s*${value};`).test(body);

export const declares = (selector: string, property: string, value: string) => declaresIn(rule(selector), property, value);

const mediaBlock = (query: string) => {
  const at = theme.indexOf(`\n@media ${query} {`);
  expect(at).toBeGreaterThan(-1);
  const end = theme.indexOf("\n}", at);
  return theme.slice(at, end);
};

export const declaresWhen = (query: string, selector: string, property: string, value: string) => {
  const block = mediaBlock(query);
  const at = block.indexOf(`\n  ${selector} {`);
  expect(at).toBeGreaterThan(-1);
  return declaresIn(block.slice(at, block.indexOf("}", at)), property, value);
};

export const token = (selector: string, property: string) => {
  const found = new RegExp(`\\s${property}:\\s*var\\((--[\\w-]+)\\);`).exec(rule(selector));
  if (!found) throw new Error(`${selector} sets no ${property} token`);
  return found[1];
};

export const allRules = () =>
  [...theme.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selectors, body]) => ({
    selectors: selectors.split(",").map((each) => each.trim().split("\n").pop()!.trim()),
    body,
  }));

const LIGHT_BLOCK = ':root[data-theme="light"] {';

const tokensIn = (block: string) => Object.fromEntries([...block.matchAll(/\s(--[\w-]+):\s*([^;]+);/g)].map(([, name, value]) => [name, value.trim()]));

const blockFrom = (opening: string) => {
  const at = theme.indexOf(opening);
  expect(at).toBeGreaterThan(-1);
  return theme.slice(at, theme.indexOf("\n}", at));
};

export const stylesheetColours = (name: "dark" | "light"): Record<string, string> => {
  const dark = tokensIn(blockFrom(":root {"));
  return name === "dark" ? dark : { ...dark, ...tokensIn(blockFrom(LIGHT_BLOCK)) };
};
