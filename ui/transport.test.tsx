import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NamedProject, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { openProposal, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(opened: ProjectView = project) {
  const bridge = createFakeBridge(opened);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const transportButton = () => screen.getByRole("button", { name: /^(Play|Stop)$/ }).textContent;
const hearing = () => screen.getByRole("status", { name: "Now hearing" }).textContent;
const engineReports = async (bridge: ReturnType<typeof createFakeBridge>, playing: boolean) => {
  await act(async () => bridge.emitTransport({ playing, recording: false, countInBeat: null }));
};

const saved: NamedProject = { name: "Saved", project };

describe("the transport the toolbar shows", () => {
  it("follows the engine's transport event alone, with no toggle", async () => {
    const { bridge } = await renderApp();
    expect(transportButton()).toBe("Play");

    await engineReports(bridge, true);
    expect(transportButton()).toBe("Stop");
    expect(screen.getByText("Playing")).toBeTruthy();

    await engineReports(bridge, false);
    expect(transportButton()).toBe("Play");
    expect(screen.getByText("Stopped")).toBeTruthy();
    expect(bridge.toggleCalls).toBe(0);
  });

  it("offers Space to play a proposal only while the engine says it is stopped", async () => {
    const { bridge } = await renderApp({ ...project, proposal: openProposal });
    expect(hearing()).toMatch(/Stopped on the proposal.*Space plays/);

    await engineReports(bridge, true);
    expect(hearing()).toMatch(/Hearing the proposal/);
    expect(hearing()).not.toMatch(/Space plays/);

    await engineReports(bridge, false);
    expect(hearing()).toMatch(/Space plays/);
  });

  it("shows Stopped on a project that is opened while playing", async () => {
    const { bridge, user } = await renderApp();
    await user.click(screen.getByRole("button", { name: "Play" }));
    expect(transportButton()).toBe("Stop");

    bridge.pickedInOpenPanel = saved;
    await user.keyboard("{Meta>}o{/Meta}");

    await waitFor(() => expect(transportButton()).toBe("Play"));
    expect(screen.getByText("Stopped")).toBeTruthy();
  });

  it("shows Stopped on a project that is created while playing", async () => {
    const { user } = await renderApp();
    await user.click(screen.getByRole("button", { name: "Play" }));
    expect(transportButton()).toBe("Stop");

    await user.keyboard("{Meta>}n{/Meta}");
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Create" }));

    await waitFor(() => expect(transportButton()).toBe("Play"));
    expect(screen.getByText("Stopped")).toBeTruthy();
  });

  it("shows Stopped on a new project at once, before the engine has reported that it stopped", async () => {
    const { bridge, user } = await renderApp();
    await engineReports(bridge, true);
    bridge.emitTransport = () => {};

    await user.keyboard("{Meta>}n{/Meta}");
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Create" }));

    await waitFor(() => expect(transportButton()).toBe("Play"));
  });
});
