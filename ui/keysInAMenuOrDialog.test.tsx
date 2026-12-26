import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ClipFades, ClipView, ProjectView } from "./bridge";
import { blockNamed, pressBlock } from "./testing/clipStrip";
import { clipOverBars, createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { sentOfType, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const RATE = 48_000;
const VERSE = 1;
const TAKE = 4;

const fades: ClipFades = { inFrames: 0, outFrames: 0, rate: RATE, roomFrames: 8 * RATE, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: 4 * BAR };
const take: ClipView = { ...clipOverBars(TAKE, "Take", 1, 4, BAR), kind: "audio", fades, crossfade: null };

const song: ProjectView = {
  ...emptyProject,
  tempoBpm: 120,
  lengthBars: 8,
  lengthTicks: 8 * BAR,
  tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR)] }), track(2, "Vocals", { sound: "audio", clips: [take] }), track(3, "Bass", { sound: "bass" })],
};
const aloneOnItsTrack: ProjectView = { ...song, tracks: [song.tracks[0]] };

async function showing(start: ProjectView, trackName: string) {
  const bridge = createFakeBridge(start);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  const user = userEvent.setup();
  await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: trackName }));
  return { bridge, user };
}

async function openClipMenu(name: string) {
  await pressBlock(name);
  await act(async () => {
    fireEvent.contextMenu(blockNamed(name), { clientX: 300, clientY: 30 });
  });
  return screen.getByRole("menu", { name: "Clip" });
}

const isSelected = (name: string) => blockNamed(name).getAttribute("aria-current") === "true";

describe("a key pressed with the clip menu open", () => {
  it.each(["{Delete}", "{Backspace}", "{ArrowRight}"])("acts only in the menu: %s neither deletes nor nudges the clip", async (key) => {
    const { bridge, user } = await showing(song, "Synth");
    const menu = await openClipMenu("Verse");
    expect(menu.contains(document.activeElement)).toBe(true);

    await user.keyboard(key);

    expect(sentOfType(bridge, "deleteClip")).toEqual([]);
    expect(sentOfType(bridge, "moveClip")).toEqual([]);
    expect(isSelected("Verse")).toBe(true);
  });

  it("leaves a key pressed in a plugin's window to SAW: Space still plays", async () => {
    const { bridge } = await showing(song, "Synth");
    await openClipMenu("Verse");

    await act(async () => bridge.pressInPlugin({ key: " ", code: "Space", metaKey: false, shiftKey: false, altKey: false, ctrlKey: false, repeat: false, typing: false }));

    expect(bridge.toggleCalls).toBe(1);
  });

  it("deletes nothing when no item in it can take the keyboard", async () => {
    const { bridge, user } = await showing(aloneOnItsTrack, "Synth");
    const menu = await openClipMenu("Verse");
    expect(within(menu).getAllByRole("menuitem").every((item) => (item as HTMLButtonElement).disabled)).toBe(true);

    await user.keyboard("{Delete}");

    expect(sentOfType(bridge, "deleteClip")).toEqual([]);
  });
});

describe("Escape in the Fades dialog", () => {
  it.each(["Set", "Cancel"])("closes it from %s and keeps the clip selected", async (button) => {
    const { user } = await showing(song, "Vocals");
    const menu = await openClipMenu("Take");
    await user.click(within(menu).getByRole("menuitem", { name: "Fades…" }));
    const dialog = await screen.findByRole("dialog", { name: "Fades of \u201cTake\u201d" });
    await act(async () => {
      within(dialog).getByRole("button", { name: button }).focus();
    });

    await user.keyboard("{Escape}");

    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Fades of \u201cTake\u201d" })).toBeNull());
    expect(isSelected("Take")).toBe(true);
  });
});
