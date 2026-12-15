import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { KeyboardName, ProjectView } from "./bridge";
import { NO_KEYBOARD } from "./recordRefusal";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { HEADPHONES_TOLD, MIC_REFUSED, NO_MICROPHONE, USE_HEADPHONES } from "./voiceNotices";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const SYNTH = 1;
const DRUMS = 2;
const VOCALS = 3;
const threeKinds: ProjectView = {
  ...project,
  notes: [],
  tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" }), track(VOCALS, "Vocals", { sound: "audio", clips: [] })],
};
const onVoice: ProjectView = { ...threeKinds, recordInput: "voice" };

async function renderApp(start: ProjectView = threeKinds, opened: KeyboardName[] = ["Keys"]) {
  const bridge = createFakeBridge(start);
  bridge.keyboardsOpened = opened;
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const row = (name: string) => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name });
const inputSwitch = () => screen.queryByRole("group", { name: "Record from" });
const choice = (name: "Keyboard" | "Voice") => within(inputSwitch()!).getByRole("button", { name });
const notice = () => screen.queryByRole("alert")?.textContent ?? null;
const micStatus = () => screen.queryByRole("status", { name: "Microphone" })?.textContent ?? null;

describe("the Keyboard/Voice switch", () => {
  it("shows on instrument and drum tracks, Keyboard in a project that never picked, and hides on audio tracks", async () => {
    const { user } = await renderApp();

    expect(choice("Keyboard").getAttribute("aria-pressed")).toBe("true");
    expect(choice("Voice").getAttribute("aria-pressed")).toBe("false");
    await user.click(row("Drums"));
    expect(choice("Voice").title).toContain("beatbox");
    await user.click(row("Vocals"));
    expect(inputSwitch()).toBeNull();
  });

  it("sends Voice to the bridge and names the mic, and Keyboard back", async () => {
    const { bridge, user } = await renderApp();

    await user.click(choice("Voice"));
    expect(bridge.recordInputCalls).toEqual(["voice"]);
    await waitFor(() => expect(choice("Voice").getAttribute("aria-pressed")).toBe("true"));
    expect(await screen.findByRole("status", { name: "Microphone" })).toBeTruthy();
    expect(micStatus()).toBe("Built-in Microphone");

    await user.click(choice("Keyboard"));
    expect(bridge.recordInputCalls).toEqual(["voice", "keys"]);
    await waitFor(() => expect(micStatus()).toBeNull());
  });

  it("names no mic when none is there", async () => {
    const bridge = createFakeBridge(onVoice);
    bridge.micNamed = null;
    await renderLoaded(<App bridge={bridge} />);

    expect((await screen.findByRole("status", { name: "Microphone" })).textContent).toBe("No microphone");
  });
});

describe("R with Voice", () => {
  it("is not refused with no keyboard connected", async () => {
    const { bridge, user } = await renderApp(onVoice, []);

    await user.keyboard("r");

    expect(bridge.recordCalls).toEqual([SYNTH]);
    expect(notice()).not.toBe(NO_KEYBOARD);
  });

  it("on a drum track records a beatbox, so no keyboard does not refuse it", async () => {
    const { bridge, user } = await renderApp(onVoice, []);
    await user.click(row("Drums"));

    await user.keyboard("r");

    expect(bridge.recordCalls).toEqual([DRUMS]);
    expect(notice()).not.toBe(NO_KEYBOARD);
  });

  it("on a drum track with Keyboard picked records keys, so no keyboard refuses it", async () => {
    const { bridge, user } = await renderApp(threeKinds, []);
    await user.click(row("Drums"));

    await user.keyboard("r");

    expect(bridge.recordCalls).toEqual([]);
    expect(notice()).toBe(NO_KEYBOARD);
  });

  it("shows no Snap to key switch on a drum track", async () => {
    const { user } = await renderApp(onVoice);
    expect(screen.queryByRole("button", { name: /snap to key/i })).not.toBeNull();

    await user.click(row("Drums"));

    expect(inputSwitch()).not.toBeNull();
    expect(screen.queryByRole("button", { name: /snap to key/i })).toBeNull();
  });

  it("after a beatbox take says how many hits didn't clearly match", async () => {
    const { bridge } = await renderApp(onVoice);

    await act(async () => bridge.emitRecorded({ project: onVoice, leftOut: "", beatbox: { hits: 8, unclear: 3 } }));

    expect(notice()).toBe("3 hits didn't clearly match a sound: they went on the nearest pad");
  });

  it("says when no microphone is found", async () => {
    const bridge = createFakeBridge(onVoice);
    bridge.micNamed = null;
    await renderLoaded(<App bridge={bridge} />);

    await userEvent.setup().keyboard("r");

    expect(await screen.findByText(NO_MICROPHONE)).toBeTruthy();
  });

  it("says how to let SAW hear the mic when the mic was refused", async () => {
    const { bridge } = await renderApp(onVoice);

    await act(async () => bridge.emitMicRefused());

    expect(notice()).toBe(MIC_REFUSED);
  });

  it("advises headphones on the first Voice take ever, and never again", async () => {
    const { bridge, user } = await renderApp(onVoice);

    await user.keyboard("r");
    expect(await screen.findByText(USE_HEADPHONES)).toBeTruthy();
    expect(localStorage.getItem(HEADPHONES_TOLD)).not.toBeNull();

    await user.click(screen.getByRole("button", { name: "Stop" }));
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    await user.keyboard("r");
    expect(bridge.recordCalls).toEqual([SYNTH, SYNTH]);
    expect(notice()).toBeNull();
  });

  it("advises headphones again after a first Voice take the mic refused", async () => {
    const { bridge, user } = await renderApp(onVoice);
    await user.keyboard("r");
    await screen.findByText(USE_HEADPHONES);

    await act(async () => bridge.emitMicRefused());
    await user.click(screen.getByRole("button", { name: "Stop" }));
    await user.keyboard("r");

    expect(await screen.findByText(USE_HEADPHONES)).toBeTruthy();
  });

  it("does not advise headphones for a keys take", async () => {
    const { user } = await renderApp();

    await user.keyboard("r");

    expect(notice()).toBeNull();
    expect(localStorage.getItem(HEADPHONES_TOLD)).toBeNull();
  });
});
