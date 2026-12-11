import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { EditCommand, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { click, onLow, pressKey, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const cycleSwitch = () => screen.getByRole("button", { name: "Cycle" });
const pressed = () => cycleSwitch().getAttribute("aria-pressed");

async function renderApp(start: ProjectView = project) {
  const bridge = createFakeBridge(start);
  let now = start;
  bridge.respond = (command: EditCommand) => {
    if (command.type === "setCycling") now = { ...now, cycleOn: command.on };
    return { project: now, notes: [] };
  };
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas, user: userEvent.setup() };
}

describe("the cycle switch", () => {
  it("is on in a project that cycles, and C sends one change that turns it off, then on again", async () => {
    const { bridge } = await renderApp();
    expect(pressed()).toBe("true");

    const off = await pressKey("c");
    expect(bridge.commands).toEqual([{ type: "setCycling", on: false }]);
    expect(off.defaultPrevented).toBe(true);
    expect(pressed()).toBe("false");

    await pressKey("c");
    expect(bridge.commands).toEqual([
      { type: "setCycling", on: false },
      { type: "setCycling", on: true },
    ]);
    expect(pressed()).toBe("true");
  });

  it("shows a project whose cycle is off as off", async () => {
    await renderApp({ ...project, cycleOn: false });
    expect(pressed()).toBe("false");
  });

  it("sends the same change when the Cycle button is clicked", async () => {
    const { bridge, user } = await renderApp();

    await user.click(cycleSwitch());

    expect(bridge.commands).toEqual([{ type: "setCycling", on: false }]);
    await waitFor(() => expect(pressed()).toBe("false"));
  });

  it("leaves ⌘C to copy the selected notes", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    const copy = await pressKey("c", { metaKey: true });
    await pressKey("v", { metaKey: true });

    expect(copy.defaultPrevented).toBe(true);
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toHaveLength(1);
    expect(pressed()).toBe("true");
  });

  it("types C into a text field rather than turning the cycle off", async () => {
    const { bridge, user } = await renderApp();
    const chat = (await screen.findByLabelText("Ask Claude")) as HTMLTextAreaElement;

    await user.click(chat);
    await user.keyboard("c");

    expect(chat.value).toBe("c");
    expect(bridge.commands).toEqual([]);
    expect(pressed()).toBe("true");
  });
});
