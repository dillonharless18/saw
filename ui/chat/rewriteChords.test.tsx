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
const onlyTheTwo: ProjectView = { ...project, notes: struck([62, 65, 69, 72], 0) };

const rewrite = (method: string): ToolCall => ({ id: "r1", name: "rewrite_chords", input: { track: "Synth", start_bar: 0, end_bar: 0, method, key: "C" } });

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

describe("Claude rewriting chords", () => {
  it("opens one proposal, summed up as the chord before and after with the method named", async () => {
    const { bridge, provider, user } = await renderApp(twoFive, [asks(rewrite("tritone_sub")), says("The G7 is a Db7 now.")]);

    await askClaude(user, "tritone sub the V", "The G7 is a Db7 now.");

    expect(bridge.writeCalls).toHaveLength(1);
    expect(bridge.writeCalls[0]).toMatchObject({ track: "Synth", summary: "Tritone substitution: G7 → Db7 at 2.1.000" });
    expect(toolResult(provider)).toContain("Dm7: left alone (not a dominant seventh, so it has no tritone substitute)");
  });

  it("leads the second chord in with its own dominant, named on the card", async () => {
    const cThenF: ProjectView = { ...project, notes: [...struck([60, 64, 67], 0), ...struck([65, 69, 72], BAR)] };
    const { bridge, user } = await renderApp(cThenF, [asks(rewrite("applied_dominants")), says("A C7 leads into the F now.")]);

    await askClaude(user, "lead into the F", "A C7 leads into the F now.");

    expect(bridge.writeCalls[0]).toMatchObject({ track: "Synth", summary: "Applied dominants: C → C C7 at 1.1.000" });
  });

  it("opens no proposal when nothing would change, and tells Claude why", async () => {
    const { bridge, provider, user } = await renderApp(onlyTheTwo, [asks(rewrite("tritone_sub")), says("There is no dominant to swap.")]);

    await askClaude(user, "tritone sub the V", "There is no dominant to swap.");

    expect(bridge.writeCalls).toHaveLength(0);
    expect(toolResult(provider)).toContain("Nothing to rewrite on Synth");
  });
});
