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

const STOPPED = "Sound has stopped: the Mac's sound output went away or stopped working. SAW plays again when the Mac has a sound output; if it doesn't, quit SAW and open it again.";
const EXPORTED = "Exported “Untitled.mid” and no stems to “Untitled Export”: drag them into Logic at bar 1.";

async function renderApp() {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const notice = () => screen.queryByRole("alert")?.textContent ?? null;
const dismiss = () => screen.queryByRole("button", { name: "Dismiss" });

describe("a sound output that stops", () => {
  it("says in the window that the sound has stopped and how to bring it back", async () => {
    const { bridge } = await renderApp();

    act(() => bridge.emitSoundStopped(true));

    expect(notice()).toBe(STOPPED);
  });

  it("takes the notice away if the sound comes back", async () => {
    const { bridge } = await renderApp();
    act(() => bridge.emitSoundStopped(true));

    act(() => bridge.emitSoundStopped(false));

    expect(notice()).toBeNull();
  });

  it("offers no Dismiss, since the sound stays stopped until SAW opens again", async () => {
    const { bridge } = await renderApp();

    act(() => bridge.emitSoundStopped(true));

    expect(dismiss()).toBeNull();
  });

  it("lets another notice show, and says it again once that one is dismissed", async () => {
    const { bridge, user } = await renderApp();
    act(() => bridge.emitSoundStopped(true));
    act(() => bridge.finishExport({ words: EXPORTED, inFinder: null }));
    expect(notice()).toBe(EXPORTED);

    await user.click(dismiss()!);

    expect(notice()).toBe(STOPPED);
  });

  it("leaves another notice alone when the sound comes back", async () => {
    const { bridge } = await renderApp();
    act(() => bridge.emitSoundStopped(true));
    act(() => bridge.finishExport({ words: EXPORTED, inFinder: null }));

    act(() => bridge.emitSoundStopped(false));

    expect(notice()).toBe(EXPORTED);
  });
});
