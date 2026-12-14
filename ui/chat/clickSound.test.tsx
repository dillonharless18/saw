import { cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";

afterEach(cleanup);

const viewCall = (id: string, input: object): ToolCall => ({
  id,
  name: "set_view",
  input: { track: "", grid: "unchanged", select: "unchanged", click_volume: -1, click_pitch: "unchanged", click_length: 0, ...input },
});

async function renderApp(scripts: Script[], bridge = createFakeBridge(project)) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

describe("Claude and the metronome's click", () => {
  it("sets the parts asked for through set_view, keeps the rest, and is told what it set", async () => {
    const { bridge, provider, user } = await renderApp(
      [asks(viewCall("v1", { click_volume: 60, click_pitch: "-3" })), says("The click is quieter and lower.")],
      (() => {
        const bridge = createFakeBridge(project);
        bridge.click = { volume: 100, semitones: 0, lengthMs: 45 };
        return bridge;
      })(),
    );

    await askClaude(user, "make the click quieter and lower", "The click is quieter and lower.");

    expect(bridge.settingClickCalls).toEqual([{ volume: 60, semitones: -3, lengthMs: 45 }]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain(
      "The metronome's click is set to volume 60%, pitch -3 semitones, kept for SAW as a whole and not an undo step",
    );
  });

  it("leaves the click alone when set_view asks for nothing of it", async () => {
    const { bridge, user } = await renderApp([asks(viewCall("v1", { metronome: "on" })), says("The metronome is on.")]);

    await askClaude(user, "turn the metronome on", "The metronome is on.");

    expect(bridge.settingClickCalls).toEqual([]);
  });

  it("is refused a pitch beyond an octave, and nothing is set", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { click_pitch: "13" })), says("That is too high.")]);

    await askClaude(user, "make the click much higher", "That is too high.");

    expect(bridge.settingClickCalls).toEqual([]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("click_pitch (a whole number of semitones from -12 to 12");
  });

  it("says why when the click cannot be kept", async () => {
    const bridge = createFakeBridge(project);
    bridge.clickRefused = "SAW could not keep this setting for the next launch: disk full";
    const { provider, user } = await renderApp([asks(viewCall("v1", { click_length: 60 })), says("I could not.")], bridge);

    await askClaude(user, "make the click longer", "I could not.");

    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("the metronome's click was not changed: SAW could not keep this setting for the next launch: disk full");
  });

  it("is offered the click's three fields, every pitch from -12 to 12, and is told of them in the system prompt", async () => {
    const { provider, user } = await renderApp([asks(viewCall("v1", { click_volume: 50 })), says("Done.")]);

    await askClaude(user, "quieter click", "Done.");

    const offered = offeredTool(provider.requests[0], "set_view").inputSchema as {
      properties: { click_volume: { type: string }; click_pitch: { enum: string[] }; click_length: { type: string } };
    };
    expect(offered.properties.click_volume.type).toBe("integer");
    expect(offered.properties.click_pitch.enum).toEqual([...Array.from({ length: 25 }, (_, at) => String(at - 12)), "unchanged"]);
    expect(offered.properties.click_length.type).toBe("integer");
    expect(provider.requests[0].system).toContain("set_view click_volume, click_pitch and click_length set how the metronome's click sounds");
  });
});
