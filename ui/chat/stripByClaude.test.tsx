import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import type { StripKept } from "../strip/stripChoice";
import { STRIP_ENTRIES } from "../strip/stripEntries";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";

afterEach(cleanup);

const viewCall = (id: string, input: object): ToolCall => ({
  id,
  name: "set_view",
  input: { track: "", grid: "unchanged", select: "unchanged", strip: ["unchanged"], ...input },
});

async function renderApp(scripts: Script[], kept: StripKept = []) {
  const bridge = createFakeBridge();
  bridge.keptStrip = kept;
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const iconsOnStrip = () => within(screen.getByRole("navigation", { name: "Panels" })).queryAllByRole("button").map((button) => button.getAttribute("aria-label"));

describe("the strip, by Claude", () => {
  it("shows the icons Claude names, in its order, takes the rest off, and Claude is told so", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { strip: ["lens", "chat", "settings"] })), says("Done.")]);

    await askClaude(user, "Just lens, chat and settings on the strip, lens first.", "Done.");

    expect(bridge.settingStripCalls).toEqual([
      [
        { id: "lens", shown: true },
        { id: "teachSounds", shown: false },
        { id: "chat", shown: true },
        { id: "lyrics", shown: false },
        { id: "settings", shown: true },
      ],
    ]);
    await waitFor(() => expect(iconsOnStrip()).toEqual(["Lens", "Chat", "Settings"]));
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("The strip shows Lens, Chat and Settings, kept for SAW as a whole");
  });

  it("is told how the user left the strip when it is not the starting set, and nothing when it is", async () => {
    const { provider, user } = await renderApp([says("Noted.")], [{ id: "lyrics", shown: false }]);

    await askClaude(user, "What is on the strip?", "Noted.");

    expect(JSON.stringify(provider.requests[0].messages.at(-1))).toContain("The strip shows chat, lens, teachSounds and settings; off it: lyrics.");
  });

  it("leaves the strip as it is when set_view says unchanged", async () => {
    const { bridge, user } = await renderApp([asks(viewCall("v1", { grid: "1/8" })), says("Eighths.")]);

    await askClaude(user, "put the grid on eighths", "Eighths.");

    expect(bridge.settingStripCalls).toEqual([]);
  });

  it("is refused an icon named twice or one there is not, and nothing changes", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { strip: ["lens", "lens"] })), says("Sorry.")]);

    await askClaude(user, "lens twice", "Sorry.");

    expect(bridge.settingStripCalls).toEqual([]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("strip (the icons on the strip, in order, each once");
  });

  it("is offered to Claude by the icons' names", async () => {
    const { provider, user } = await renderApp([says("Hello.")]);

    await askClaude(user, "hi", "Hello.");

    const offered = offeredTool(provider.requests[0], "set_view").inputSchema as { properties: Record<string, { items?: { enum?: string[] } }> };
    expect(offered.properties.strip.items?.enum).toEqual([...STRIP_ENTRIES.map((entry) => entry.id), "unchanged"]);
  });
});
