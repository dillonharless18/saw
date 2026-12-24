import { act, cleanup, waitFor } from "@testing-library/react";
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
  input: { track: "", grid: "unchanged", select: "unchanged", ...input },
});

async function renderApp(scripts: Script[] = [], bridge = createFakeBridge(project)) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const shown = () => document.documentElement.dataset.theme;

describe("the theme", () => {
  it("is shown as SAW keeps it from the start", async () => {
    const bridge = createFakeBridge(project);
    bridge.keptTheme = "light";

    await renderApp([], bridge);

    await waitFor(() => expect(shown()).toBe("light"));
  });

  it("follows a theme picked in Settings", async () => {
    const { bridge } = await renderApp();
    await waitFor(() => expect(shown()).toBe("dark"));

    await act(async () => bridge.setTheme("light"));

    expect(shown()).toBe("light");
  });

  it("is set by Claude through set_view, and Claude is told what it set", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { theme: "light" })), says("SAW is light now.")]);

    await askClaude(user, "make it light", "SAW is light now.");

    expect(bridge.settingThemeCalls).toEqual(["light"]);
    expect(shown()).toBe("light");
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("SAW's brightness is set to Light, kept for SAW as a whole and not an undo step");
  });

  it("tells Claude why when it cannot be kept, and shows the theme as it was", async () => {
    const bridge = createFakeBridge(project);
    bridge.themeRefusal = "the disk is full";
    const { provider, user } = await renderApp([asks(viewCall("v1", { theme: "light" })), says("It did not change.")], bridge);

    await askClaude(user, "make it light", "It did not change.");

    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("the brightness was not changed: the disk is full");
    expect(shown()).toBe("dark");
  });

  it("is offered to Claude as System, Light or Dark, in the pane's own words, and not repeated in the system prompt", async () => {
    const { provider, user } = await renderApp([asks(viewCall("v1", { theme: "dark" })), says("Done.")]);

    await askClaude(user, "make it dark", "Done.");

    const offered = offeredTool(provider.requests[0], "set_view").inputSchema as { properties: Record<string, { enum?: string[] }> };
    expect(offered.properties.theme.enum).toEqual(["system", "light", "dark", "unchanged"]);
    expect(offered.properties.theme).toMatchObject({ description: expect.stringContaining('SAW\'s Brightness in Settings ▸ Appearance: "system" is Follow My Mac') });
    expect(provider.requests[0].system).not.toContain("set_view theme");
  });
});
