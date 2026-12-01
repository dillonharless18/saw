import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { KeyboardName } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderWithKeyboards(opened: KeyboardName[], bridge = createFakeBridge(project)) {
  bridge.keyboardsOpened = opened;
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return screen.findByRole("status", { name: "MIDI keyboard" });
}

describe("the toolbar names the MIDI keyboard", () => {
  it("shows the name of the one keyboard connected", async () => {
    const status = await renderWithKeyboards(["Keystation 49"]);

    expect(status.textContent).toBe("Keystation 49");
    expect(status.title).toBe("MIDI keyboard: Keystation 49");
  });

  it("shows the first of several with a count of the others, and names them all on hover", async () => {
    const status = await renderWithKeyboards(["Keystation 49", "SAW scale", "IAC Bus 1"]);

    expect(status.textContent).toBe("Keystation 49 + 2 more");
    expect(status.title).toBe("MIDI keyboards: Keystation 49, SAW scale, IAC Bus 1");
  });

  it("says 'No MIDI keyboard' when none is connected, with nothing more on hover", async () => {
    const status = await renderWithKeyboards([]);

    expect(status.textContent).toBe("No MIDI keyboard");
    expect(status.hasAttribute("title")).toBe(false);
  });
});

describe("the toolbar follows keyboards plugged in or out", () => {
  it("shows each new list the bridge sends, down to none", async () => {
    const bridge = createFakeBridge(project);
    const status = await renderWithKeyboards(["Keystation 49"], bridge);

    act(() => bridge.emitKeyboards(["Keystation 49", "SAW scale"]));
    expect(status.textContent).toBe("Keystation 49 + 1 more");
    expect(status.title).toBe("MIDI keyboards: Keystation 49, SAW scale");

    act(() => bridge.emitKeyboards([]));
    expect(status.textContent).toBe("No MIDI keyboard");
    expect(status.hasAttribute("title")).toBe(false);
  });

  it("keeps a list heard before the first answer comes rather than that older answer", async () => {
    const bridge = createFakeBridge(project);
    let answer: (opened: KeyboardName[]) => void = () => {};
    bridge.keyboards = () => new Promise((resolve) => (answer = resolve));
    const provider = createScriptedProvider();
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);

    act(() => bridge.emitKeyboards(["SAW scale"]));
    await act(async () => answer([]));

    expect(screen.getByRole("status", { name: "MIDI keyboard" }).textContent).toBe("SAW scale");
  });

  it("shows no keyboard status while the first list fails, then the list the bridge sends", async () => {
    const bridge = createFakeBridge(project);
    bridge.keyboards = () => Promise.reject("no MIDI service");
    const provider = createScriptedProvider();
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);

    expect(screen.queryByRole("status", { name: "MIDI keyboard" })).toBeNull();

    act(() => bridge.emitKeyboards(["SAW scale"]));
    expect(screen.getByRole("status", { name: "MIDI keyboard" }).textContent).toBe("SAW scale");
  });
});
