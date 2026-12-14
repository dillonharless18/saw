import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";
import { TOOLBAR_ITEMS } from "../toolbar/toolbarItems";

afterEach(cleanup);

const viewCall = (id: string, input: object): ToolCall => ({
  id,
  name: "set_view",
  input: { track: "", grid: "unchanged", select: "unchanged", toolbar_hidden: ["unchanged"], ...input },
});

async function renderApp(scripts: Script[] = [], start: ProjectView = project) {
  const bridge = createFakeBridge(start);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const projectZone = () => screen.getByRole("group", { name: "Project" });

describe("the toolbar, by Claude", () => {
  it("hides the tempo through set_view, and Claude is told what the toolbar leaves out", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { toolbar_hidden: ["tempo"] })), says("The tempo is off the toolbar.")]);

    await askClaude(user, "Hide the tempo from the toolbar.", "The tempo is off the toolbar.");

    expect(bridge.toolbarHiddenCalls).toEqual([["tempo"]]);
    await waitFor(() => expect(within(projectZone()).queryByLabelText("Tempo")).toBeNull());
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("The toolbar leaves out: Tempo. Their keys still work");
  });

  it("leaves the toolbar as it is when set_view says unchanged", async () => {
    const { bridge, user } = await renderApp([asks(viewCall("v1", { grid: "1/8" })), says("Eighths.")], { ...project, toolbarHidden: ["cycle"] });

    await askClaude(user, "put the grid on eighths", "Eighths.");

    expect(bridge.toolbarHiddenCalls).toEqual([]);
    expect(screen.queryByRole("button", { name: "Cycle" })).toBeNull();
  });

  it("is refused a control that cannot be hidden, and nothing changes", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { toolbar_hidden: ["play"] })), says("I cannot hide Play.")]);

    await askClaude(user, "hide the play button", "I cannot hide Play.");

    expect(bridge.toolbarHiddenCalls).toEqual([]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("toolbar_hidden (every toolbar control to hide");
  });

  it("is offered to Claude by the controls' names, and named in the system prompt", async () => {
    const { provider, user } = await renderApp([asks(viewCall("v1", { toolbar_hidden: [] })), says("Done.")]);

    await askClaude(user, "show every toolbar control", "Done.");

    const offered = offeredTool(provider.requests[0], "set_view").inputSchema as { properties: Record<string, { items?: { enum?: string[] } }> };
    expect(offered.properties.toolbar_hidden.items?.enum).toEqual([...TOOLBAR_ITEMS, "unchanged"]);
    expect(provider.requests[0].system).toContain("set_view toolbar_hidden picks which controls the toolbar leaves out");
  });
});
