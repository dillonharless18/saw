import { act, cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const STOPPED = "The plugin “au:aumu:dls :appl” on “Piano” stopped, so that track is silent. Restart it to hear it again.";

async function renderApp() {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const notice = () => screen.queryByRole("alert")?.textContent ?? null;
const restart = () => screen.queryByRole("button", { name: "Restart" });

describe("a plugin that stopped", () => {
  it("is told of in the notice, as other notices are, with a Restart", async () => {
    const { bridge } = await renderApp();

    act(() => bridge.stopPlugin({ strip: "track", track: 2, notice: STOPPED }));

    expect(notice()).toBe(STOPPED);
    expect(restart()).not.toBeNull();
  });

  it("restarts the plugin of its track when Restart is pressed, and the notice goes", async () => {
    const { bridge, user } = await renderApp();
    act(() => bridge.stopPlugin({ strip: "track", track: 2, notice: STOPPED }));

    await user.click(restart()!);

    expect(bridge.restartPluginCalls).toEqual([{ strip: "track", track: 2 }]);
    expect(notice()).toBeNull();
  });

  it("restarts the master's effects when the effect that stopped is on the master", async () => {
    const { bridge, user } = await renderApp();
    act(() => bridge.stopPlugin({ strip: "master", notice: "The effect “AULowpass” on Master stopped, so nothing is heard. Restart it to hear it again." }));

    await user.click(restart()!);

    expect(bridge.restartPluginCalls).toEqual([{ strip: "master" }]);
    expect(notice()).toBeNull();
  });

  it("offers no Restart once another notice takes its place", async () => {
    const { bridge } = await renderApp();
    act(() => bridge.stopPlugin({ strip: "track", track: 2, notice: STOPPED }));

    act(() => bridge.finishExport({ words: "Exported “Untitled.mid” and no stems to “Untitled Export”: drag them into Logic at bar 1.", inFinder: null }));

    expect(restart()).toBeNull();
  });
});
