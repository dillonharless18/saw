import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { pressKey, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const metronomeSwitch = () => screen.getByRole("button", { name: "Metronome" });
const pressed = () => metronomeSwitch().getAttribute("aria-pressed");

async function renderApp(start: ProjectView = project) {
  const bridge = createFakeBridge(start);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

describe("the metronome switch", () => {
  it("is off in a project that has not turned it on, and K sends one change that turns it on, then off again", async () => {
    const { bridge } = await renderApp();
    expect(pressed()).toBe("false");

    const on = await pressKey("k");
    expect(bridge.metronomeCalls).toEqual([true]);
    expect(on.defaultPrevented).toBe(true);
    expect(pressed()).toBe("true");

    await pressKey("k");
    expect(bridge.metronomeCalls).toEqual([true, false]);
    expect(pressed()).toBe("false");
  });

  it("shows a project saved with the metronome on as on", async () => {
    await renderApp({ ...project, metronomeOn: true });
    expect(pressed()).toBe("true");
  });

  it("sends the same change when the Metronome button is clicked, and it is not an edit", async () => {
    const { bridge, user } = await renderApp();

    await user.click(metronomeSwitch());

    expect(bridge.metronomeCalls).toEqual([true]);
    expect(bridge.commands).toEqual([]);
    await waitFor(() => expect(pressed()).toBe("true"));
  });

  it("says so when the switch is refused, and the button stays as it was", async () => {
    const { bridge } = await renderApp();
    bridge.setMetronome = async () => {
      throw new Error("the session is busy");
    };

    await pressKey("k");

    expect((await screen.findByRole("alert")).textContent).toBe("Could not switch the metronome: the session is busy");
    expect(pressed()).toBe("false");
  });

  it("leaves ⌘K to go to the chat", async () => {
    const { bridge } = await renderApp();

    await pressKey("k", { metaKey: true });

    expect(document.activeElement).toBe(await screen.findByLabelText("Ask Claude"));
    expect(bridge.metronomeCalls).toEqual([]);
    expect(pressed()).toBe("false");
  });

  it("types K into a text field rather than switching the metronome", async () => {
    const { bridge, user } = await renderApp();
    const chat = (await screen.findByLabelText("Ask Claude")) as HTMLTextAreaElement;

    await user.click(chat);
    await user.keyboard("k");

    expect(chat.value).toBe("k");
    expect(bridge.metronomeCalls).toEqual([]);
    expect(pressed()).toBe("false");
  });
});
