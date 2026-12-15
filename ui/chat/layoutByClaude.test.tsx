import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge, fakeLayoutOf, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";

afterEach(cleanup);

const twoTracks = { ...project, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };

const mixing = fakeLayoutOf({ ...twoTracks, toolbarHidden: ["pencil"], trackHeads: { pan: false, send: true, notesBehind: true } });

const viewCall = (id: string, input: object): ToolCall => ({
  id,
  name: "set_view",
  input: { track: "", grid: "unchanged", select: "unchanged", layout: "", layout_action: "apply", ...input },
});

async function renderApp(scripts: Script[]) {
  const bridge = createFakeBridge(twoTracks);
  bridge.savedLayouts = [{ name: "Mixing", layout: mixing }];
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const panKnob = () => within(screen.getByRole("navigation", { name: "Tracks" })).queryByRole("slider", { name: "Bass: pan" });

describe("Write and Mix, by Claude", () => {
  it("shows Mix through set_view's layout \"Mix\", changing nothing else and leaving the project unedited, and Write brings the piano roll back", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { layout: "Mix" })), says("Here are your strips."), asks(viewCall("v2", { layout: "write" })), says("The piano roll is back.")]);

    await askClaude(user, "Let me balance the levels.", "Here are your strips.");

    expect(bridge.arrangementCalls).toEqual(["mix"]);
    await waitFor(() => expect(screen.queryByRole("region", { name: "Mixer" })).not.toBeNull());
    expect(bridge.savedLayouts.map((saved) => saved.name)).toEqual(["Mixing"]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain('The layout \\"Mix\\" is applied');

    await askClaude(user, "Show me the notes again.", "The piano roll is back.");

    await waitFor(() => expect(screen.queryByRole("region", { name: "Mixer" })).toBeNull());
    expect(bridge.arrangementCalls).toEqual(["mix", "write"]);
  });
});

describe("a saved layout, by Claude", () => {
  it("is applied through set_view by its name, and Claude is told what it set", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { layout: "Mixing" })), says("Your mixing layout is on.")]);

    await askClaude(user, "Switch to my mixing layout.", "Your mixing layout is on.");

    expect(bridge.applyingLayoutCalls).toEqual(["Mixing"]);
    await waitFor(() => expect(panKnob()).toBeNull());
    expect(screen.queryByRole("button", { name: /^Pencil/ })).toBeNull();
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain('The layout \\"Mixing\\" is applied');
  });

  it("is refused by a name not saved, Claude being told the names saved, and nothing changes", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { layout: "mixes" })), says("Which one?")]);

    await askClaude(user, "Switch to my mixing layout.", "Which one?");

    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain('SAW’s own are \\"Write\\" and \\"Mix\\"; the saved layouts are: \\"Mixing\\"');
    expect(bridge.applyingLayoutCalls).toEqual(["mixes"]);
    expect(panKnob()).not.toBeNull();
  });

  it("is saved, updated and deleted by Claude when the user asks, after the rest of the change", async () => {
    const { bridge, provider, user } = await renderApp([
      asks(viewCall("v1", { layout: "Bare", layout_action: "save", pan_knobs: "off" })),
      asks(viewCall("v2", { layout: "Mixing", layout_action: "update" })),
      asks(viewCall("v3", { layout: "Bare", layout_action: "delete" })),
      says("Done."),
    ]);

    await askClaude(user, "save a bare layout, update Mix to this, then delete Bare", "Done.");

    expect(bridge.savedLayouts).toEqual([{ name: "Mixing", layout: { ...mixing, toolbarHidden: [], trackHeads: { pan: false, send: true, notesBehind: true } } }]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain('is saved as \\"Bare\\" in View ▸ Layouts');
    expect(JSON.stringify(provider.requests[3].messages.at(-1))).toContain('The saved layout \\"Bare\\" is deleted');
  });

  it("is refused an action without a layout's name, and nothing changes", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { layout_action: "delete" })), says("Which one?")]);

    await askClaude(user, "delete a layout", "Which one?");

    expect(bridge.savedLayouts.map((saved) => saved.name)).toEqual(["Mixing"]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("layout_action (");
  });

  it("is left alone when set_view's layout is empty", async () => {
    const { bridge, user } = await renderApp([asks(viewCall("v1", { grid: "1/8" })), says("Eighths.")]);

    await askClaude(user, "put the grid on eighths", "Eighths.");

    expect(bridge.applyingLayoutCalls).toEqual([]);
  });

  it("is offered to Claude as a name, and named in the system prompt", async () => {
    const { provider, user } = await renderApp([asks(viewCall("v1", { layout: "Mix" })), says("Done.")]);

    await askClaude(user, "mixing layout please", "Done.");

    const offered = offeredTool(provider.requests[0], "set_view").inputSchema as { properties: Record<string, { type?: string }> };
    expect(offered.properties.layout.type).toBe("string");
    expect(provider.requests[0].system).toContain("set_view layout also applies a layout the user saved");
  });
});
