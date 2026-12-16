import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import App from "./App";
import type { PluginKey } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";

afterEach(cleanup);

const SPACE: PluginKey = { key: " ", code: "Space", metaKey: false, shiftKey: false, altKey: false, ctrlKey: false, repeat: false, typing: false };

const command = (key: string, typing = false): PluginKey => ({ ...SPACE, key, code: "Unidentified", metaKey: true, typing });

async function opened() {
  const bridge = createFakeBridge();
  await renderLoaded(<App bridge={bridge} />);
  const press = (key: PluginKey) => act(async () => bridge.pressInPlugin(key));
  return { bridge, press };
}

describe("keys pressed in a plugin's window", () => {
  it("Space from a plugin's window plays, as Space in SAW does", async () => {
    const { bridge, press } = await opened();

    await press(SPACE);

    expect(bridge.toggleCalls).toBe(1);
    expect(await screen.findByText("Playing")).toBeTruthy();
  });

  it("a held Space from a plugin's window plays once", async () => {
    const { bridge, press } = await opened();

    await press(SPACE);
    await press({ ...SPACE, repeat: true });

    expect(bridge.toggleCalls).toBe(1);
  });

  it("⌘S from a plugin's window saves, even while the plugin takes text", async () => {
    const { bridge, press } = await opened();

    await press(command("s", true));

    expect(bridge.saveCalls).toEqual([false]);
  });

  it("⌘Z from a plugin's window undoes, but not while the plugin takes text", async () => {
    const { bridge, press } = await opened();

    await press(command("z", true));
    expect(bridge.undoCalls).toBe(0);

    await press(command("z"));
    expect(bridge.undoCalls).toBe(1);
  });
});
