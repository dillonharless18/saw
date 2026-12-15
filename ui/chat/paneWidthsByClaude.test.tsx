import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

afterEach(cleanup);

const twoTracks = { ...project, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };

const viewCall = (id: string, input: object): ToolCall => ({
  id,
  name: "set_view",
  input: { track: "", grid: "unchanged", select: "unchanged", track_list_width: 0, chat_width: 0, layout: "", layout_action: "apply", ...input },
});

async function renderApp(scripts: Script[]) {
  const bridge = createFakeBridge(twoTracks);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const widthShown = (name: string) => Number(screen.getByRole("separator", { name }).getAttribute("aria-valuenow"));

describe("the side panes' widths, by Claude", () => {
  it("widens the track list through set_view, leaving the chat as it is, and Claude is told what it set", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { track_list_width: 380 })), says("The track list is wider.")]);

    await askClaude(user, "Make the track list wider.", "The track list is wider.");

    expect(bridge.paneWidthsCalls).toEqual([{ trackList: 380, chat: 340 }]);
    await waitFor(() => expect(widthShown("Resize track list")).toBe(380));
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("The track list is 380 pixels wide, kept with the project's layout and not an undo step");
  });

  it("is refused past a pane's limits, Claude being told them, and nothing changes", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { chat_width: 900 })), says("That is too wide.")]);

    await askClaude(user, "Make the chat huge.", "That is too wide.");

    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("chat_width (the chat's width, a whole number of pixels from 280 to 600, or 0)");
    expect(bridge.paneWidthsCalls).toEqual([]);
    expect(widthShown("Resize chat")).toBe(340);
  });
});
