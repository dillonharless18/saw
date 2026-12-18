import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const HALF_BAR = project.ticksPerBar / 2;
let nextId = 1;
const line = (trackId: number, pitches: readonly number[]): NoteView[] =>
  pitches.map((pitch, at) => ({ clipId: trackId, noteId: nextId++, trackId, pitch, startTick: at * HALF_BAR, durationTicks: HALF_BAR, velocity: 90, lyric: "" }));

const prinnerInD: ProjectView = {
  ...project,
  tracks: [track(1, "Synth"), track(2, "Bass")],
  notes: [...line(1, [71, 69, 67, 66]), ...line(2, [55, 54, 52, 50])],
};

const find: ToolCall = { id: "g1", name: "find_schemata", input: { melody_track: "Synth", bass_track: "Bass", start_bar: 0, end_bar: 0 } };
const insert: ToolCall = { id: "g2", name: "insert_schema", input: { schema: "romanesca", key: "G", melody_track: "Synth", bass_track: "Bass", start_bar: 1, bars: 2, style: "beats" } };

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

const markedInTheRoll = () => Number(screen.getByLabelText("Piano roll").getAttribute("data-marked-notes"));

describe("Claude and galant schemata", () => {
  it("finds a Prinner in another key, marks its notes and changes nothing", async () => {
    const { bridge, provider, user } = await renderApp(prinnerInD, [asks(find), says("That's a Prinner in D.")]);

    await askClaude(user, "any stock patterns here?", "That's a Prinner in D.");

    expect(toolResult(provider)).toContain("Prinner in D");
    expect(bridge.writeCalls).toHaveLength(0);
    await waitFor(() => expect(markedInTheRoll()).toBe(4));
  });

  it("writes a schema's melody and bass as one proposal on two tracks", async () => {
    const { bridge, provider, user } = await renderApp(prinnerInD, [asks(insert), says("Here's a Romanesca.")]);

    await askClaude(user, "start with a Romanesca in G", "Here's a Romanesca.");

    expect(bridge.writeCalls.map(({ track, startBar, endBar }) => [track, startBar, endBar])).toEqual([
      ["Synth", 1, 2],
      ["Bass", 1, 2],
    ]);
    expect(toolResult(provider)).toContain("Proposed a Romanesca (the galant kind) in G on Synth over Bass, bars 1 to 2 (beats)");
  });

  it("names the Pachelbel kind of Romanesca under Pachelbel's bass, D A B F# in D, with the Pop lens", async () => {
    const pachelbel: ProjectView = { ...prinnerInD, lens: "pop", notes: [...line(1, [78, 76, 74, 73]), ...line(2, [50, 45, 47, 42])] };
    const { bridge, provider, user } = await renderApp(pachelbel, [asks(find), says("That's a Romanesca, the Pachelbel kind.")]);

    await askClaude(user, "any stock patterns here?", "That's a Romanesca, the Pachelbel kind.");

    expect(toolResult(provider)).toContain("Romanesca (the Pachelbel kind) in D");
    expect(bridge.writeCalls).toHaveLength(0);
    await waitFor(() => expect(markedInTheRoll()).toBe(4));
  });

  it("offers none under a lens that leaves them out", async () => {
    const { bridge, provider, user } = await renderApp({ ...prinnerInD, lens: "rock" }, [asks(find), says("The Rock lens leaves those out.")]);

    await askClaude(user, "any stock patterns here?", "The Rock lens leaves those out.");

    expect(toolResult(provider)).toContain("The Rock lens leaves the galant schemata out");
    expect(markedInTheRoll()).toBe(0);
    expect(bridge.writeCalls).toHaveLength(0);
  });
});
