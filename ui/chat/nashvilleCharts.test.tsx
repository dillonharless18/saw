import { cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
let nextId = 1;
const struck = (pitches: readonly number[], startTick: number): NoteView[] =>
  pitches.map((pitch) => ({ clipId: 1, noteId: nextId++, trackId: 1, pitch, startTick, durationTicks: BAR, velocity: 90, lyric: "" }));

const twoChords: ProjectView = {
  ...project,
  notes: [...struck([60, 64, 67], 0), ...struck([57, 60, 64], BAR)],
};

const chart: ToolCall = { id: "n1", name: "chart_in_numbers", input: { track: "Synth", start_bar: 0, end_bar: 0, key: "C" } };
const write: ToolCall = { id: "n2", name: "write_from_numbers", input: { track: "Synth", start_bar: 1, chart: "1 6m", key: "D" } };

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

describe("Claude and Nashville number charts", () => {
  it("reads the chords as numbers and changes nothing", async () => {
    const { bridge, provider, user } = await renderApp(twoChords, [asks(chart), says("It's a 1 to a 6m.")]);

    await askClaude(user, "what are these chords in numbers?", "It's a 1 to a 6m.");

    expect(bridge.writeCalls).toHaveLength(0);
    expect(toolResult(provider)).toContain("1 6m");
  });

  it("writes the chart in another key as one proposal, named in letters on the card", async () => {
    const { bridge, user } = await renderApp(twoChords, [asks(write), says("Now in D.")]);

    await askClaude(user, "put that in D", "Now in D.");

    expect(bridge.writeCalls).toHaveLength(1);
    expect(bridge.writeCalls[0]).toMatchObject({ track: "Synth", startBar: 1, endBar: 2, summary: "From numbers in D: D Bm" });
  });
});
