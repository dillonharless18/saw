import { describe, expect, it } from "vitest";
import type { StressCheckAsked } from "./lyricStressRun";
import { checkLyricStressTool } from "./tools";

describe("the check_lyric_stress tool", () => {
  it("passes Claude's request on to the check and returns what it tells", async () => {
    const asked: StressCheckAsked[] = [];
    const tool = checkLyricStressTool(async (request) => (asked.push(request), "Checked 4 sung words on Vox, bars 1 to 2: no stress mismatches."));
    const told = await tool.run({ track: "Vox", start_bar: 1, end_bar: 2, language: "en", words: "the sky" });
    expect(told).toBe("Checked 4 sung words on Vox, bars 1 to 2: no stress mismatches.");
    expect(asked).toEqual([{ track: "Vox", startBar: 1, endBar: 2, language: "en", words: "the sky" }]);
  });

  it("is refused for a request it can't read, without checking", async () => {
    const tool = checkLyricStressTool(async () => {
      throw new Error("not to be called");
    });
    await expect(tool.run({ track: "Vox", start_bar: 1, end_bar: 2, language: "fr", words: "" })).rejects.toThrow("language must be one of: en, es");
  });

  it("changes nothing at once: fixes go through proposals, and the method is named only when asked why", () => {
    const { description, strict, inputSchema } = checkLyricStressTool(async () => "").spec;
    expect(strict).toBe(false);
    expect(description).toContain("It changes nothing in the song.");
    expect(description).toContain("kept in SAW's own list for every song");
    expect(description).toContain("name the songwriting method behind it only when the user asks why");
    expect(description).toContain("each a proposal the user accepts or rejects");
    expect((inputSchema as { required: string[] }).required).toEqual(["track", "start_bar", "end_bar", "language", "words"]);
  });
});
