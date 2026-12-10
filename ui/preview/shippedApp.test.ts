import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const UI = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const IMPORT = /(?:import|export)\s[^"']*?from\s+["'](\.[^"']+)["']|import\s*\(?\s*["'](\.[^"']+)["']/g;
const SOURCE_ENDINGS = ["", ".ts", ".tsx", "/index.ts", "/index.tsx"];

function sourceFile(from: string, spec: string): string | null {
  const base = resolve(dirname(from), spec);
  for (const ending of SOURCE_ENDINGS) {
    try {
      readFileSync(base + ending);
      return base + ending;
    } catch {
      continue;
    }
  }
  return null;
}

function reachedFrom(entry: string): Set<string> {
  const reached = new Set<string>();
  const waiting = [entry];
  while (waiting.length > 0) {
    const file = waiting.pop()!;
    if (reached.has(file) || !/\.tsx?$/.test(file)) continue;
    reached.add(file);
    for (const match of readFileSync(file, "utf8").matchAll(IMPORT)) {
      const found = sourceFile(file, match[1] ?? match[2]);
      if (found) waiting.push(found);
    }
  }
  return reached;
}

describe("the shipped app", () => {
  const shipped = [...reachedFrom(resolve(UI, "main.tsx"))].map((file) => file.slice(UI.length + 1));

  it("is found by following main.tsx's imports", () => {
    expect(shipped).toContain("App.tsx");
    expect(shipped).toContain("chat/ChatPanel.tsx");
  });

  it("cannot reach the stand-in engine or the preview", () => {
    expect(shipped.filter((file) => file.startsWith("testing/") || file.startsWith("preview/"))).toEqual([]);
  });
});
