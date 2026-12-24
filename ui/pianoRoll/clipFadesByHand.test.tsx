import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ClipFades, ClipView, ProjectView } from "../bridge";
import { openBarOneProposal, PROPOSES_BAR_1 } from "../testing/barOneProposal";
import { blockNamed, dragInTheStrip } from "../testing/clipStrip";
import { discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const PX_PER_BAR = 768 / BARS;
const RATE = 48_000;
const A_BAR_AT_120_BPM = 2 * RATE;
const CHORUS_TAKE = 2;

const fades = (inFrames: number, outFrames: number): ClipFades => ({ inFrames, outFrames, rate: RATE, roomFrames: 4 * A_BAR_AT_120_BPM, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: 6 * BAR });

const chorusTake = (faded: ClipFades): ClipView => ({ ...clipOverBars(CHORUS_TAKE, "Chorus take", 3, 4, BAR), kind: "audio", fades: faded });

const riff: ClipView = clipOverBars(1, "Riff", 1, 2, BAR);

const withTheChorus = (faded: ClipFades): ProjectView => ({
  ...emptyProject,
  tempoBpm: 120,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [track(1, "Synth", { clips: [riff] }), track(2, "Vocals", { sound: "audio", clips: [chorusTake(faded)] })],
});

async function showing(name: string, project: ProjectView) {
  const bridge = createFakeBridge(project);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  const user = userEvent.setup();
  await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name }));
  return { bridge, user };
}

const theLane = () => screen.getByRole("region", { name: "Audio lane" });
const handle = (end: "in" | "out") => within(theLane()).getByLabelText(`Fade ${end} of \u201cChorus take\u201d`);
const leftOf = (element: Element) => parseFloat((element as HTMLElement).style.left);

describe("an audio clip's fade handles in the audio lane", () => {
  it("sit in its top corners while it has no fades", async () => {
    await showing("Vocals", withTheChorus(fades(0, 0)));

    expect(leftOf(handle("in"))).toBe(2 * PX_PER_BAR);
    expect(leftOf(handle("out"))).toBe(6 * PX_PER_BAR - 10);
  });

  it("fade it in when the left one is dragged inwards, as one edit in frames of its file", async () => {
    const { bridge } = await showing("Vocals", withTheChorus(fades(0, 0)));
    const corner = 2 * PX_PER_BAR;

    await dragInTheStrip(handle("in"), corner, corner + PX_PER_BAR / 2);

    expect(sentOfType(bridge, "fadeClip")).toEqual([{ type: "fadeClip", clipId: CHORUS_TAKE, inFrames: RATE, outFrames: 0 }]);
  });

  it("fade it out when the right one is dragged inwards, and take a fade off when dragged back past its corner", async () => {
    const { bridge } = await showing("Vocals", withTheChorus(fades(RATE, 0)));
    const corner = 6 * PX_PER_BAR;

    await dragInTheStrip(handle("out"), corner, corner - PX_PER_BAR);
    await dragInTheStrip(handle("in"), 2.5 * PX_PER_BAR, PX_PER_BAR);

    expect(sentOfType(bridge, "fadeClip")).toEqual([
      { type: "fadeClip", clipId: CHORUS_TAKE, inFrames: RATE, outFrames: A_BAR_AT_120_BPM },
      { type: "fadeClip", clipId: CHORUS_TAKE, inFrames: 0, outFrames: 0 },
    ]);
  });

  it("stop at each other", async () => {
    const { bridge } = await showing("Vocals", withTheChorus(fades(0, A_BAR_AT_120_BPM)));

    await dragInTheStrip(handle("in"), 2 * PX_PER_BAR, 8 * PX_PER_BAR);

    expect(sentOfType(bridge, "fadeClip")).toEqual([{ type: "fadeClip", clipId: CHORUS_TAKE, inFrames: 3 * A_BAR_AT_120_BPM, outFrames: A_BAR_AT_120_BPM }]);
  });

  it("move with the drag before it is let go, and the fade's line is drawn over the waveform", async () => {
    await showing("Vocals", withTheChorus(fades(0, A_BAR_AT_120_BPM)));
    const lines = () => theLane().querySelectorAll(".lane-fade path");
    expect(lines()).toHaveLength(1);

    await act(async () => {
      fireEvent.mouseDown(handle("in"), { button: 0, clientX: 2 * PX_PER_BAR });
      fireEvent.mouseMove(window, { clientX: 3 * PX_PER_BAR });
    });

    expect(leftOf(handle("in"))).toBe(3 * PX_PER_BAR);
    expect(lines()).toHaveLength(2);
    await act(async () => {
      fireEvent.keyDown(window, { key: "Escape" });
    });
  });

  it("set a fade without asking while a proposal is open, which stays open", async () => {
    const bridge = createFakeBridge(withTheChorus(fades(0, 0)));
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider(...PROPOSES_BAR_1)} />);
    const user = userEvent.setup();
    await openBarOneProposal(user);
    bridge.respond = () => ({ project: { ...withTheChorus(fades(RATE, 0)), proposal: bridge.openProposal }, notes: [] });
    await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Vocals" }));

    await dragInTheStrip(handle("in"), 2 * PX_PER_BAR, 2.5 * PX_PER_BAR);

    const faded = { type: "fadeClip", clipId: CHORUS_TAKE, inFrames: RATE, outFrames: 0 };
    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "command", command: faded }]);
    expect(discardPrompt()).toBeNull();
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
  });
});

async function openFades(user: ReturnType<typeof userEvent.setup>, name: string) {
  await act(async () => {
    fireEvent.contextMenu(blockNamed(name), { clientX: 300, clientY: 30 });
  });
  await user.click(within(screen.getByRole("menu", { name: "Clip" })).getByRole("menuitem", { name: "Fades…" }));
}

describe("Fades… in an audio clip's menu", () => {
  it("shows its fades in seconds and sets both as typed, in one edit", async () => {
    const { bridge, user } = await showing("Vocals", withTheChorus(fades(RATE, 0)));
    await openFades(user, "Chorus take");
    const fadeIn = screen.getByRole("textbox", { name: "Fade in (seconds)" });
    const fadeOut = screen.getByRole("textbox", { name: "Fade out (seconds)" });
    expect([(fadeIn as HTMLInputElement).value, (fadeOut as HTMLInputElement).value]).toEqual(["1", "0"]);

    await user.clear(fadeIn);
    await user.type(fadeIn, "0.5");
    await user.clear(fadeOut);
    await user.type(fadeOut, "2{Enter}");

    await waitFor(() => expect(sentOfType(bridge, "fadeClip")).toEqual([{ type: "fadeClip", clipId: CHORUS_TAKE, inFrames: RATE / 2, outFrames: 2 * RATE }]));
    expect(screen.queryByRole("dialog", { name: "Fades of \u201cChorus take\u201d" })).toBeNull();
  });

  it("says why and sends nothing when the fades are not seconds or come to more than the clip sounds", async () => {
    const { bridge, user } = await showing("Vocals", withTheChorus(fades(0, 0)));
    await openFades(user, "Chorus take");
    const fadeIn = screen.getByRole("textbox", { name: "Fade in (seconds)" });

    await user.clear(fadeIn);
    await user.type(fadeIn, "9{Enter}");

    expect(screen.getByRole("alert").textContent).toBe("The two fades come to 9 seconds, longer than the clip's 8 seconds.");
    expect(sentOfType(bridge, "fadeClip")).toEqual([]);
  });

  it("is a dialog like SAW's others: the strip's keys, ⌘K and the File menu do nothing behind it, the window behind is inert, and Escape gives the keys back to the clip", async () => {
    const { bridge, user } = await showing("Vocals", withTheChorus(fades(RATE, 0)));
    const workspace = document.querySelector(".workspace")!;
    await act(async () => blockNamed("Chorus take").focus());
    await user.keyboard("{Shift>}{F10}{/Shift}{End}{Enter}");
    const dialog = screen.getByRole("dialog", { name: "Fades of \u201cChorus take\u201d" });

    await user.keyboard("{Meta>}{Alt>}[Digit3]{/Alt}{/Meta}");
    await user.keyboard("{Meta>}k{/Meta}");
    await user.keyboard("{Meta>}s{/Meta}");
    await act(async () => bridge.chooseFromFileMenu("new"));

    expect(screen.queryByRole("region", { name: "Lenses" })).toBeNull();
    expect(screen.getByRole("textbox", { name: "Fade in (seconds)" })).toBe(document.activeElement);
    expect(screen.queryByRole("dialog", { name: "New project" })).toBeNull();
    expect(bridge.saveCalls).toEqual([]);
    expect(workspace.hasAttribute("inert")).toBe(true);
    expect(document.querySelector(".toolbar")!.hasAttribute("inert")).toBe(true);
    expect(workspace.contains(dialog)).toBe(false);
    const inertAsTheClipTakesTheKeys: boolean[] = [];
    blockNamed("Chorus take").addEventListener("focus", () => inertAsTheClipTakesTheKeys.push(workspace.hasAttribute("inert")));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Fades of \u201cChorus take\u201d" })).toBeNull();
    expect(document.activeElement).toBe(blockNamed("Chorus take"));
    expect(inertAsTheClipTakesTheKeys).toEqual([false]);
    expect(sentOfType(bridge, "fadeClip")).toEqual([]);
  });

  it("gives the keys back to the clip on Cancel too, once the window behind is no longer inert", async () => {
    await showing("Vocals", withTheChorus(fades(RATE, 0)));
    await act(async () => blockNamed("Chorus take").focus());
    await userEvent.setup().keyboard("{Shift>}{F10}{/Shift}{End}{Enter}");

    await userEvent.setup().click(screen.getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog", { name: "Fades of \u201cChorus take\u201d" })).toBeNull();
    expect(document.activeElement).toBe(blockNamed("Chorus take"));
    expect(document.querySelector(".workspace")!.hasAttribute("inert")).toBe(false);
  });

  it("is greyed out on a clip of notes, saying why", async () => {
    await showing("Synth", withTheChorus(fades(0, 0)));

    await act(async () => {
      fireEvent.contextMenu(blockNamed("Riff"), { clientX: 30, clientY: 30 });
    });

    const item = within(screen.getByRole("menu", { name: "Clip" })).getByRole("menuitem", { name: "Fades…" }) as HTMLButtonElement;
    expect(item.disabled).toBe(true);
    expect(item.title).toBe("A clip of notes has no fades: only an audio clip fades in and out.");
  });
});
