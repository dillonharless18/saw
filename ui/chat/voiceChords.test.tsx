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

const twoFive: ProjectView = { ...project, notes: [...struck([62, 65, 69, 72], 0), ...struck([55, 59, 62, 65], BAR)] };

const WHOLE_TRACK = { track: "Synth", start_bar: 0, end_bar: 0 };
const voice: ToolCall = {
  id: "v1",
  name: "voice_chords",
  input: { ...WHOLE_TRACK, chords: "", instrument: "any", style: "smooth", lowest: "", highest: "", summary: "Smoother chords." },
};
const suggest: ToolCall = { id: "s1", name: "suggest_substitutions", input: WHOLE_TRACK };

async function renderApp(scripts: Script[]) {
  const bridge = createFakeBridge(twoFive);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const toolResult = (provider: ReturnType<typeof createScriptedProvider>) => {
  const told = provider.requests[1].messages.at(-1);
  return { told, content: told && "results" in told ? String(told.results[0].content) : "" };
};

describe("Claude voicing chords", () => {
  it("proposes the chords on a track voice-led, and tells Claude each chord's notes and voicing group", async () => {
    const { bridge, provider, user } = await renderApp([asks(voice), says("The G7 now keeps the D and F.")]);

    await askClaude(user, "make these chords smoother", "The G7 now keeps the D and F.");

    expect(bridge.writeCalls).toHaveLength(1);
    expect(bridge.writeCalls[0]).toMatchObject({ track: "Synth", summary: "Smoother chords." });
    expect(bridge.writeCalls[0].notes).toContain("2.1.000 G4 1/1 v90");
    const { told, content } = toolResult(provider);
    expect(told).toMatchObject({ role: "toolResults", results: [{ callId: "v1", isError: false }] });
    expect(content).toContain("2.1.000 G7: D4 F4 G4 B4 (V-1)");
  });

  it("lists what could stand in for each chord without changing anything", async () => {
    const { bridge, provider, user } = await renderApp([asks(suggest), says("Try Db7 for the G7.")]);

    await askClaude(user, "any substitutions?", "Try Db7 for the G7.");

    expect(bridge.writeCalls).toHaveLength(0);
    expect(toolResult(provider).content).toContain("Db7 (a dominant a flat fifth away shares its 3rd and 7th: the tritone substitute)");
  });
});
