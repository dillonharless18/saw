import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const theme = readFileSync(join(__dirname, "theme.css"), "utf8");
const lightAt = theme.indexOf("@media (prefers-color-scheme: light)");
const dark = theme.slice(0, lightAt);
const light = theme.slice(lightAt);
const defines = (block: string, token: string) => new RegExp(`\\s${token}:\\s*[^;]+;`).test(block);

describe("the faint colours of a cycle that is off", () => {
  it.each(["--cycle-region-off", "--cycle-bar-off"])("%s is defined in the dark theme and the light theme", (token) => {
    expect(lightAt).toBeGreaterThan(-1);
    expect(defines(dark, token)).toBe(true);
    expect(defines(light, token)).toBe(true);
  });
});
