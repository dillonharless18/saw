import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";

import tauriConfig from "../../src-tauri/tauri.conf.json";
import { noticesShown, SHIPPED_NOTICES } from "./notices";

const UI = join(__dirname, "..");
const VITE_CONFIG = join(__dirname, "../../vite.config.ts");

interface BuildConfig {
  readonly build: { readonly outDir: string };
}

const viteBuildConfig = async (): Promise<BuildConfig> => {
  const { default: config } = (await import(/* @vite-ignore */ VITE_CONFIG)) as { default: (env: object) => BuildConfig };
  return config({ command: "build", mode: "production" });
};
const SKIPPED = new Set(["node_modules"]);

const licencesOnDisk = (folder: string): string[] =>
  readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    if (SKIPPED.has(entry.name)) return [];
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return licencesOnDisk(path);
    return entry.name === "LICENSE" ? [path] : [];
  });

describe("the notices SAW ships", () => {
  it("names each notice by the folder it sits in, in name order, its text as written", () => {
    expect(noticesShown({ "../model/zeta/LICENSE": "Z text", "../model/wordStress/cmudict/LICENSE": "C text\n" })).toEqual([
      { name: "cmudict", text: "C text\n" },
      { name: "zeta", text: "Z text" },
    ]);
  });

  it("shows no notices when none is shipped", () => {
    expect(noticesShown({})).toEqual([]);
  });

  it("finds every LICENSE beside a file under ui/, with no list to keep by hand", () => {
    const found = Object.keys(SHIPPED_NOTICES).map((path) => join(__dirname, path));
    expect(found.sort()).toEqual(licencesOnDisk(UI).sort());
    expect(found.length).toBeGreaterThan(0);
  });

  it("carries CMUdict's notice exactly as its file reads", () => {
    const cmudict = noticesShown(SHIPPED_NOTICES).find((notice) => notice.name === "cmudict");
    expect(cmudict?.text).toBe(readFileSync(join(UI, "model/wordStress/cmudict/LICENSE"), "utf8"));
  });

  it("is built into the page Tauri bundles into each release", async () => {
    const builtInto = join(UI, (await viteBuildConfig()).build.outDir);
    const shipped = join(__dirname, "../../src-tauri", tauriConfig.build.frontendDist);
    expect(relative(shipped, builtInto)).toBe("");
  });
});
