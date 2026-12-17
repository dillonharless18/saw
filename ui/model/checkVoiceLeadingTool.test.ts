import { describe, expect, it } from "vitest";
import type { VoiceLeadingAsked } from "./counterpoint/checkRun";
import { checkVoiceLeadingTool } from "./tools";

const CHARACTERS_A_TOKEN = 4;

describe("the check_voice_leading tool", () => {
  it("passes Claude's request on to the check and returns what it tells", async () => {
    const asked: VoiceLeadingAsked[] = [];
    const tool = checkVoiceLeadingTool(async (request) => (asked.push(request), "Checked 2 voices on Lead and Bass, bars 1 to 4: no voice-leading faults."));
    expect(await tool.run({ tracks: ["Lead", "Bass"], start_bar: 1, end_bar: 4, rule_set: "" })).toBe("Checked 2 voices on Lead and Bass, bars 1 to 4: no voice-leading faults.");
    expect(asked).toEqual([{ tracks: ["Lead", "Bass"], startBar: 1, endBar: 4, ruleSet: "" }]);
  });

  it("is refused for a request it can't read, without checking", async () => {
    const tool = checkVoiceLeadingTool(async () => {
      throw new Error("not to be called");
    });
    await expect(tool.run({ tracks: ["Lead"], start_bar: 1, end_bar: 2, rule_set: "baroque" })).rejects.toThrow("rule_set must be one of: strict, common_practice, loose");
  });

  it("changes nothing at once, leaves the rules to the lens when asked for none, and proposes fixes", () => {
    const { description, strict, inputSchema } = checkVoiceLeadingTool(async () => "").spec;
    expect(strict).toBe(false);
    expect(description).toContain("It changes nothing.");
    expect(description).toContain("Rules the lens sets aside (parallel fifths in rock) are never checked");
    expect(description).toContain("name the method behind a rule only when the user asks why");
    expect(description).toContain("each a proposal the user accepts or rejects");
    expect((inputSchema as { required: string[] }).required).toEqual(["tracks", "start_bar", "end_bar", "rule_set"]);
  });

  it("costs under 400 tokens with every request", () => {
    const { spec } = checkVoiceLeadingTool(async () => "");
    expect(Math.ceil(JSON.stringify(spec).length / CHARACTERS_A_TOKEN)).toBeLessThan(400);
  });
});
