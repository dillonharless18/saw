import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ClipCrossfade, ClipFades, ClipView, ProjectView } from "../bridge";
import { blockNamed, pressBlock } from "../testing/clipStrip";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { pressKey, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const RATE = 48_000;
const A_BAR_AT_120_BPM = 2 * RATE;
const VERSE = 1;
const CHORUS = 2;
const VERSE_TAKE = 4;
const CHORUS_TAKE = 5;
const startOfBar = (bar: number) => (bar - 1) * BAR;

const fades = (soundEndBar: number): ClipFades => ({ inFrames: 0, outFrames: 0, rate: RATE, roomFrames: 4 * A_BAR_AT_120_BPM, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: soundEndBar * BAR });

const join: ClipCrossfade = { nextClipId: CHORUS_TAKE, joinTick: 4 * BAR, heardFrames: 0, longestFrames: 2 * A_BAR_AT_120_BPM, rate: RATE, refused: null };

const take = (id: number, name: string, firstBar: number, crossfade: ClipCrossfade | null): ClipView => ({
  ...clipOverBars(id, name, firstBar, 4, BAR),
  kind: "audio",
  fades: fades(firstBar + 3),
  crossfade,
});

const song: ProjectView = {
  ...emptyProject,
  tempoBpm: 120,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [
    track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(CHORUS, "Chorus", 5, 2, BAR)] }),
    track(2, "Vocals", { sound: "audio", clips: [take(VERSE_TAKE, "Verse take", 1, join), take(CHORUS_TAKE, "Chorus take", 5, null)] }),
    track(3, "Drums", { sound: "drums", clips: [clipOverBars(7, "Beat", 1, 2, BAR)] }),
    track(4, "Backing vocals", { sound: "audio" }),
  ],
};

async function renderApp() {
  const bridge = createFakeBridge(song);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const showTrack = async (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name }));

const clipMenu = () => screen.queryByRole("menu", { name: "Clip" });

async function focusBlock(name: string) {
  await act(async () => {
    blockNamed(name).focus();
  });
  return blockNamed(name);
}

describe("the clip menu from the keyboard", () => {
  it("lets each clip block take the keyboard, and says which keys open its menu", async () => {
    await renderApp();

    expect(blockNamed("Verse").tabIndex).toBe(0);
    expect(blockNamed("Verse").getAttribute("aria-keyshortcuts")).toBe("Shift+F10 ContextMenu");
    expect(blockNamed("Verse").title).toContain("Right-click or press Shift-F10 for more.");
  });

  it("opens on Shift-F10 with its first item focused, and Escape gives the keyboard back to the block", async () => {
    const { user } = await renderApp();
    const verse = await focusBlock("Verse");

    await user.keyboard("{Shift>}{F10}{/Shift}");

    expect(clipMenu()).not.toBeNull();
    expect(document.activeElement).toBe(within(clipMenu()!).getAllByRole("menuitem")[0]);
    await user.keyboard("{Escape}");
    expect(clipMenu()).toBeNull();
    expect(document.activeElement).toBe(verse);
  });

  it("opens on the Menu key too", async () => {
    const { user } = await renderApp();
    await focusBlock("Chorus");

    await user.keyboard("{ContextMenu}");

    expect(clipMenu()).not.toBeNull();
  });

  it("does not open while the clip is being renamed", async () => {
    const { user } = await renderApp();
    await user.dblClick(blockNamed("Verse"));
    const nameBox = screen.getByRole("textbox", { name: "Clip name" });

    await pressKey("F10", { shiftKey: true }, nameBox);

    expect(clipMenu()).toBeNull();
  });

  it("reaches Fades… on an audio clip, with its fades and its crossfade, and gives the keyboard back to the block after Set", async () => {
    const { bridge, user } = await renderApp();
    await showTrack(user, "Vocals");
    const verseTake = await focusBlock("Verse take");

    await user.keyboard("{Shift>}{F10}{/Shift}");
    expect(document.activeElement?.textContent).toBe("Move to track…");
    await user.keyboard("{End}");
    expect(document.activeElement?.textContent).toBe("Fades…");
    await user.keyboard("{Enter}");

    expect(screen.getByRole("textbox", { name: "Fade in (seconds)" })).toBe(document.activeElement);
    expect(screen.getByRole("textbox", { name: "Fade out (seconds)" })).toBeTruthy();
    const crossfade = screen.getByRole("textbox", { name: "Crossfade with next clip (seconds)" });
    await user.clear(crossfade);
    await user.type(crossfade, "1{Enter}");

    expect(sentOfType(bridge, "crossfadeClips")).toEqual([{ type: "crossfadeClips", clipId: VERSE_TAKE, frames: RATE }]);
    expect(screen.queryByRole("dialog", { name: "Fades of \u201cVerse take\u201d" })).toBeNull();
    expect(document.activeElement).toBe(verseTake);
  });
});

describe("the editor's keys on a focused clip block", () => {
  async function chorusSelectedAndFocused() {
    const app = await renderApp();
    await pressBlock("Chorus");
    const chorus = await focusBlock("Chorus");
    return { ...app, chorus };
  }

  it("Space still starts playback", async () => {
    const { bridge, chorus } = await chorusSelectedAndFocused();

    fireEvent.keyDown(chorus, { code: "Space", key: " " });

    expect(bridge.toggleCalls).toBe(1);
  });

  it("the right arrow still nudges the selected clip", async () => {
    const { bridge, chorus } = await chorusSelectedAndFocused();

    await pressKey("ArrowRight", {}, chorus);

    expect(bridge.commands).toEqual([{ type: "moveClip", clipId: CHORUS, startTick: startOfBar(6) }]);
  });

  it("Delete still deletes the selected clip", async () => {
    const { bridge, chorus } = await chorusSelectedAndFocused();

    await pressKey("Delete", {}, chorus);

    expect(bridge.commands).toEqual([{ type: "deleteClip", clipId: CHORUS }]);
  });

  it("Command-D still duplicates the selected clip", async () => {
    const { bridge, chorus } = await chorusSelectedAndFocused();

    await pressKey("d", { metaKey: true }, chorus);

    expect(sentOfType(bridge, "duplicateClip")).toEqual([{ type: "duplicateClip", clipId: CHORUS, startTick: startOfBar(7) }]);
  });

  it("B still opens the drum pattern on a drum track", async () => {
    const { user } = await renderApp();
    await showTrack(user, "Drums");
    const beat = await focusBlock("Beat");

    const event = await pressKey("b", {}, beat);

    expect(event.defaultPrevented).toBe(true);
    expect(screen.queryByRole("dialog", { name: "Drum pattern" })).not.toBeNull();
  });
});

describe("a clip menu whose clip goes", () => {
  it("closes for good: a change elsewhere bringing the clip back does not bring the menu back", async () => {
    const { bridge, user } = await renderApp();
    await pressBlock("Chorus");
    await focusBlock("Chorus");
    await user.keyboard("{Shift>}{F10}{/Shift}");
    const withoutTheChorus: ProjectView = { ...song, tracks: song.tracks.map((each) => (each.id === 1 ? { ...each, clips: each.clips.slice(0, 1) } : each)) };

    await act(async () => bridge.editInPlugin(withoutTheChorus));
    expect(clipMenu()).toBeNull();
    await act(async () => bridge.editInPlugin(song));

    await waitFor(() => expect(blockNamed("Chorus")).toBeTruthy());
    expect(clipMenu()).toBeNull();
  });
});

describe("the clip menu from the pointer, as before", () => {
  it("does not move the keyboard to the block when closed", async () => {
    const { user } = await renderApp();
    await act(async () => {
      fireEvent.contextMenu(blockNamed("Verse"), { clientX: 100, clientY: 30 });
    });

    await user.keyboard("{Escape}");

    await waitFor(() => expect(clipMenu()).toBeNull());
    expect(document.activeElement).not.toBe(blockNamed("Verse"));
  });
});
