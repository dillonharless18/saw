import { act, cleanup, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { SOUND_STOPPED } from "./soundStopped";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const EXPORTED = "Exported “Untitled.mid” and no stems to “Untitled Export”: drag them into Logic at bar 1.";

async function renderApp() {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const notice = () => screen.queryByRole("alert")?.textContent ?? null;

describe("a sound output that stops", () => {
  it("says in the window that the sound has stopped and how to bring it back", async () => {
    const { bridge } = await renderApp();

    act(() => bridge.emitSoundStopped(true));

    expect(notice()).toBe("Sound has stopped: the Mac's sound output changed or stopped working. Quit SAW and open it again to bring the sound back.");
    expect(notice()).toBe(SOUND_STOPPED);
  });

  it("takes the notice away if the sound comes back", async () => {
    const { bridge } = await renderApp();
    act(() => bridge.emitSoundStopped(true));

    act(() => bridge.emitSoundStopped(false));

    expect(notice()).toBeNull();
  });

  it("leaves another notice alone when the sound comes back", async () => {
    const { bridge } = await renderApp();
    act(() => bridge.emitSoundStopped(true));
    act(() => bridge.finishExport(EXPORTED));

    act(() => bridge.emitSoundStopped(false));

    expect(notice()).toBe(EXPORTED);
  });

  it("can be dismissed like any notice", async () => {
    const { bridge, user } = await renderApp();
    act(() => bridge.emitSoundStopped(true));

    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(notice()).toBeNull();
  });
});
