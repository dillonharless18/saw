import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";

const theme = readFileSync(join(__dirname, "..", "theme.css"), "utf8");

export const rule = (selector: string) => {
  const at = theme.indexOf(`\n${selector} {`);
  expect(at).toBeGreaterThan(-1);
  return theme.slice(at, theme.indexOf("}", at));
};

export const declares = (selector: string, property: string, value: string) =>
  new RegExp(`\\s${property}:\\s*${value};`).test(rule(selector));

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
