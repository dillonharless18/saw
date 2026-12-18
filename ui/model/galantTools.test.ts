import { describe, expect, it } from "vitest";
import type { FindAsked } from "./galant/run";
import { findSchemataTool, insertSchemaTool } from "./tools";
import { createFakeBridge } from "../testing/fakeBridge";

const CHARACTERS_A_TOKEN = 4;
const tokensOf = (spec: unknown) => Math.ceil(JSON.stringify(spec).length / CHARACTERS_A_TOKEN);

describe("the find_schemata tool", () => {
  it("passes Claude's request on to the search and returns what it tells", async () => {
    const asked: FindAsked[] = [];
    const tool = findSchemataTool(async (request) => (asked.push(request), "1 found."));
    expect(await tool.run({ melody_track: "Lead", bass_track: "Bass", start_bar: 1, end_bar: 8 })).toBe("1 found.");
    expect(asked).toEqual([{ melodyTrack: "Lead", bassTrack: "Bass", startBar: 1, endBar: 8 }]);
  });

  it("changes nothing, and says schemata are offered only where the lens fits", () => {
    const { description, strict, inputSchema } = findSchemataTool(async () => "").spec;
    expect(strict).toBe(false);
    expect(description).toContain("It changes nothing.");
    expect(description).toContain("offered only under the Classical or Pop lens, or with no lens");
    expect((inputSchema as { required: string[] }).required).toEqual(["melody_track", "bass_track", "start_bar", "end_bar"]);
  });
});

describe("the insert_schema tool", () => {
  it("is a proposal, not strict, and lists every schema with its degrees", () => {
    const { description, strict, inputSchema } = insertSchemaTool(createFakeBridge(), () => null, () => {}).spec;
    expect(strict).toBe(false);
    expect(description).toContain("prinner 6 5 4 3 over 4 3 2 1");
    expect(description).toContain("romanesca 1 5 1 1 over 1 7 6 3, romanesca_pachelbel 3 2 1 7 over 1 5 6 3, romanesca_stepwise 3 2 1 7 over 1 7 6 5");
    expect((inputSchema as { properties: { schema: { enum: string[] } } }).properties.schema.enum).toEqual(expect.arrayContaining(["romanesca_pachelbel", "romanesca_stepwise"]));
    expect(description).toContain("opens a proposal the user hears and accepts or rejects");
    expect((inputSchema as { required: string[] }).required).toEqual(["schema", "key", "melody_track", "bass_track", "start_bar", "bars", "style"]);
  });
});

describe("what the two tools cost", () => {
  it("is under 750 tokens with every request", () => {
    const find = findSchemataTool(async () => "").spec;
    const insert = insertSchemaTool(createFakeBridge(), () => null, () => {}).spec;
    expect(tokensOf(find) + tokensOf(insert)).toBeLessThan(750);
  });
});
