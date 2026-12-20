import { cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { writePatternTool } from "../model/tools";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const CHARACTERS_A_TOKEN = 4;
const MEASURED_TOKENS = 271;

const withDrums: ProjectView = { ...project, tracks: [track(1, "Synth"), track(2, "Drums", { sound: "drums" })] };

const dembow: ToolCall = { id: "p1", name: "write_pattern", input: { track: "Drums", start_bar: 1, end_bar: 2, pattern: "dembow" } };
const onTheSynth: ToolCall = { id: "p2", name: "write_pattern", input: { track: "Synth", start_bar: 1, end_bar: 2, pattern: "dembow" } };

async function renderApp(start: ProjectView, scripts: Script[]) {
  const bridge = createFakeBridge(start);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const toolResult = (provider: ReturnType<typeof createScriptedProvider>) => {
  const told = provider.requests[1].messages.at(-1);
  return told && "results" in told ? String(told.results[0].content) : "";
};

describe("Claude writes a genre's drum pattern", () => {
  it("as one proposal, written once, with the pattern's summary on the card", async () => {
    const { bridge, provider, user } = await renderApp(withDrums, [asks(dembow), says("There's a dembow.")]);

    await askClaude(user, "give me a reggaeton beat", "There's a dembow.");

    expect(bridge.writeCalls).toHaveLength(1);
    expect(bridge.writeCalls[0]).toMatchObject({ track: "Drums", startBar: 1, endBar: 2, summary: expect.stringMatching(/^Dembow: /) });
    expect(toolResult(provider)).toContain("Proposed dembow on Drums, bars 1 to 2, from Future Music's reggaeton lesson.");
  });

  it("is refused on a track that isn't a drum kit, writing nothing", async () => {
    const { bridge, provider, user } = await renderApp(withDrums, [asks(onTheSynth), says("That's not a kit.")]);

    await askClaude(user, "put a dembow on the synth", "That's not a kit.");

    expect(bridge.writeCalls).toHaveLength(0);
    expect(toolResult(provider)).toContain("Synth isn't a drum kit");
  });
});

describe("the write_pattern tool", () => {
  const { spec } = writePatternTool(createFakeBridge(), () => null, () => {});

  it("is a proposal, not strict, with every field required and the five patterns listed", () => {
    expect(spec.strict).toBe(false);
    expect((spec.inputSchema as { required: string[] }).required).toEqual(["track", "start_bar", "end_bar", "pattern"]);
    expect((spec.inputSchema as { properties: { pattern: { enum: string[] } } }).properties.pattern.enum).toEqual(["dembow", "one_drop", "trap_hats", "boom_bap", "four_on_the_floor"]);
    expect(spec.description).toContain("opens a proposal the user hears and accepts or rejects");
  });

  it("costs what the plan measured with every request", () => {
    expect(Math.ceil(JSON.stringify(spec).length / CHARACTERS_A_TOKEN)).toBeLessThanOrEqual(MEASURED_TOKENS);
  });
});
