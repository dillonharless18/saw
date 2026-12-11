import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { KeyView, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const cMajor: KeyView = { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] };
const synthAndDrums: ProjectView = {
  ...project,
  notes: [],
  key: cMajor,
  tracks: [track(1, "Synth"), track(2, "Drums", { sound: "drums" }), track(3, "Vocals", { sound: "audio", clips: [] })],
};
const onVoice: ProjectView = { ...synthAndDrums, recordInput: "voice" };

async function renderApp(start: ProjectView) {
  const bridge = createFakeBridge(start);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const row = (name: string) => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name });
const snapSwitch = () => screen.queryByRole("button", { name: "Snap to key" });

describe("the Snap to key switch", () => {
  it("shows only while R records voice on an instrument track", async () => {
    const { user } = await renderApp(synthAndDrums);
    expect(snapSwitch()).toBeNull();

    await user.click(within(screen.getByRole("group", { name: "Record from" })).getByRole("button", { name: "Voice" }));
    await waitFor(() => expect(snapSwitch()).not.toBeNull());
    await user.click(row("Drums"));
    expect(snapSwitch()).toBeNull();
    await user.click(row("Vocals"));
    expect(snapSwitch()).toBeNull();
  });

  it("is off in a project that never set it, and sends on and off to the bridge", async () => {
    const { bridge, user } = await renderApp(onVoice);
    expect(snapSwitch()!.getAttribute("aria-pressed")).toBe("false");

    await user.click(snapSwitch()!);
    expect(bridge.keySnapCalls).toEqual([true]);
    await waitFor(() => expect(snapSwitch()!.getAttribute("aria-pressed")).toBe("true"));

    await user.click(snapSwitch()!);
    expect(bridge.keySnapCalls).toEqual([true, false]);
    await waitFor(() => expect(snapSwitch()!.getAttribute("aria-pressed")).toBe("false"));
  });

  it("is greyed with 'Set a key first' when the project has no key", async () => {
    const { bridge, user } = await renderApp({ ...onVoice, key: null });

    expect(snapSwitch()!.hasAttribute("disabled")).toBe(true);
    expect(screen.getByText("Set a key first")).toBeTruthy();
    await user.click(snapSwitch()!);
    expect(bridge.keySnapCalls).toEqual([]);
  });

  it("says nothing about a key when there is one", async () => {
    await renderApp(onVoice);

    expect(snapSwitch()!.hasAttribute("disabled")).toBe(false);
    expect(screen.queryByText("Set a key first")).toBeNull();
  });
});
