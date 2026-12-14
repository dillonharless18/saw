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
  bridge.savedLayouts = [{ name: "Mix", layout: mixing }];
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const panKnob = () => within(screen.getByRole("navigation", { name: "Tracks" })).queryByRole("slider", { name: "Bass: pan" });

describe("a saved layout, by Claude", () => {
  it("is applied through set_view by its name, and Claude is told what it set", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { layout: "Mix" })), says("Your mixing layout is on.")]);

    await askClaude(user, "Switch to my mixing layout.", "Your mixing layout is on.");

    expect(bridge.applyingLayoutCalls).toEqual(["Mix"]);
    await waitFor(() => expect(panKnob()).toBeNull());
    expect(screen.queryByRole("button", { name: /^Pencil/ })).toBeNull();
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain('The layout \\"Mix\\" is applied');
  });

  it("is refused by a name not saved, Claude being told the names saved, and nothing changes", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { layout: "mixing" })), says("Which one?")]);

    await askClaude(user, "Switch to my mixing layout.", "Which one?");

    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain('The saved layouts are: \\"Mix\\"');
    expect(bridge.applyingLayoutCalls).toEqual(["mixing"]);
    expect(panKnob()).not.toBeNull();
  });

  it("is saved, updated and deleted by Claude when the user asks, after the rest of the change", async () => {
    const { bridge, provider, user } = await renderApp([
      asks(viewCall("v1", { layout: "Bare", layout_action: "save", pan_knobs: "off" })),
      asks(viewCall("v2", { layout: "Mix", layout_action: "update" })),
      asks(viewCall("v3", { layout: "Bare", layout_action: "delete" })),
      says("Done."),
    ]);

    await askClaude(user, "save a bare layout, update Mix to this, then delete Bare", "Done.");

    expect(bridge.savedLayouts).toEqual([{ name: "Mix", layout: { ...mixing, toolbarHidden: [], trackHeads: { pan: false, send: true, notesBehind: true } } }]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain('is saved as \\"Bare\\" in View ▸ Layouts');
    expect(JSON.stringify(provider.requests[3].messages.at(-1))).toContain('The saved layout \\"Bare\\" is deleted');
  });

  it("is refused an action without a layout's name, and nothing changes", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { layout_action: "delete" })), says("Which one?")]);

    await askClaude(user, "delete a layout", "Which one?");

    expect(bridge.savedLayouts.map((saved) => saved.name)).toEqual(["Mix"]);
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
    expect(provider.requests[0].system).toContain("set_view layout applies a layout the user saved");
  });
});
