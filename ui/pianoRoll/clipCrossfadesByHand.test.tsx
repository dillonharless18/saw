import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ClipCrossfade, ClipFades, ClipView, ProjectView } from "../bridge";
import { blockNamed, dragInTheStrip } from "../testing/clipStrip";
import { clipOverBars, createFakeBridge, emptyProject, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const PX_PER_BAR = 768 / BARS;
const RATE = 48_000;
const A_BAR_AT_120_BPM = 2 * RATE;
const VERSE_TAKE = 4;
const CHORUS_TAKE = 5;
const JOIN_X = 4 * PX_PER_BAR;
const HALF_A_HANDLE = 5;

const fades = (inFrames: number, outFrames: number, soundEndBar: number): ClipFades => ({ inFrames, outFrames, rate: RATE, roomFrames: 4 * A_BAR_AT_120_BPM, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: soundEndBar * BAR });

const join = (frames: number, refused: string | null = null): ClipCrossfade => ({
  nextClipId: CHORUS_TAKE,
  joinTick: 4 * BAR,
  heardFrames: frames,
  longestFrames: refused ? 0 : 2 * A_BAR_AT_120_BPM,
  rate: RATE,
  refused,
});

const take = (id: number, name: string, firstBar: number, faded: ClipFades, crossfade: ClipCrossfade | null): ClipView => ({
  ...clipOverBars(id, name, firstBar, 4, BAR),
  kind: "audio",
  fades: faded,
  crossfade,
});

const twoTakes = (crossfade: ClipCrossfade, verseFadeOut = 0): ProjectView => ({
  ...emptyProject,
  tempoBpm: 120,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 0, endTick: BARS * BAR },
  tracks: [
    track(1, "Synth", { clips: [clipOverBars(1, "Riff", 1, 2, BAR)] }),
    track(2, "Vocals", {
      sound: "audio",
      clips: [take(VERSE_TAKE, "Verse take", 1, fades(0, verseFadeOut, 4), crossfade), take(CHORUS_TAKE, "Chorus take", 5, fades(0, 0, 8), null)],
    }),
  ],
});

async function showing(project: ProjectView) {
  const bridge = createFakeBridge(project);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  const user = userEvent.setup();
  await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Vocals" }));
  return { bridge, user };
}

const theLane = () => screen.getByRole("region", { name: "Audio lane" });
const crossfadeHandle = () => within(theLane()).getByLabelText("Crossfade of \u201cVerse take\u201d into the next clip");
const fadeHandle = (end: "in" | "out", name: string) => within(theLane()).queryByLabelText(`Fade ${end} of \u201c${name}\u201d`);
const centreOf = (element: Element) => parseFloat((element as HTMLElement).style.left) + HALF_A_HANDLE;

describe("the crossfade handle at the join of two audio clips", () => {
  it("sits at the join while they do not crossfade, and the fade handles at the join stay", async () => {
    await showing(twoTakes(join(0)));

    expect(centreOf(crossfadeHandle())).toBe(JOIN_X);
    expect(fadeHandle("out", "Verse take")).not.toBeNull();
    expect(fadeHandle("in", "Chorus take")).not.toBeNull();
  });

  it("crossfades them when dragged out from the join, twice as long as the drag, as one edit", async () => {
    const { bridge } = await showing(twoTakes(join(0)));

    await dragInTheStrip(crossfadeHandle(), JOIN_X, JOIN_X + PX_PER_BAR / 4);

    expect(sentOfType(bridge, "crossfadeClips")).toEqual([{ type: "crossfadeClips", clipId: VERSE_TAKE, frames: RATE }]);
  });

  it("takes the crossfade off when dragged back to the join, and stops at the longest it may be", async () => {
    const { bridge } = await showing(twoTakes(join(RATE)));
    const handleAt = JOIN_X + PX_PER_BAR / 4;

    await dragInTheStrip(crossfadeHandle(), handleAt, JOIN_X - PX_PER_BAR);
    await dragInTheStrip(crossfadeHandle(), handleAt, 8 * PX_PER_BAR);

    expect(sentOfType(bridge, "crossfadeClips")).toEqual([
      { type: "crossfadeClips", clipId: VERSE_TAKE, frames: 0 },
      { type: "crossfadeClips", clipId: VERSE_TAKE, frames: 2 * A_BAR_AT_120_BPM },
    ]);
  });

  it("sits at the crossfade's end as heard, draws the crossing lines over both clips, and hides the fade handles it replaces", async () => {
    await showing(twoTakes(join(A_BAR_AT_120_BPM)));

    expect(centreOf(crossfadeHandle())).toBe(JOIN_X + PX_PER_BAR / 2);
    expect(theLane().querySelectorAll(".lane-fade path")).toHaveLength(2);
    expect(fadeHandle("out", "Verse take")).toBeNull();
    expect(fadeHandle("in", "Chorus take")).toBeNull();
    expect(fadeHandle("in", "Verse take")).not.toBeNull();
  });

  it("moves with the drag before it is let go", async () => {
    await showing(twoTakes(join(0)));

    await act(async () => {
      fireEvent.mouseDown(crossfadeHandle(), { button: 0, clientX: JOIN_X });
      fireEvent.mouseMove(window, { clientX: JOIN_X + PX_PER_BAR / 2 });
    });

    expect(centreOf(crossfadeHandle())).toBe(JOIN_X + PX_PER_BAR / 2);
    expect(theLane().querySelectorAll(".lane-fade path")).toHaveLength(2);
    await act(async () => {
      fireEvent.keyDown(window, { key: "Escape" });
    });
  });

  it("says why and does not drag where neither clip hides audio to crossfade with", async () => {
    const why = "\u201cChorus take\u201d has no audio before its start to crossfade with";
    const { bridge } = await showing(twoTakes(join(0, why)));

    await dragInTheStrip(crossfadeHandle(), JOIN_X, JOIN_X + PX_PER_BAR);

    expect((crossfadeHandle() as HTMLElement).title).toBe(`No crossfade here: ${why}.`);
    expect(sentOfType(bridge, "crossfadeClips")).toEqual([]);
  });
});

async function openFades(user: ReturnType<typeof userEvent.setup>) {
  await act(async () => {
    fireEvent.contextMenu(blockNamed("Verse take"), { clientX: 100, clientY: 30 });
  });
  await user.click(within(screen.getByRole("menu", { name: "Clip" })).getByRole("menuitem", { name: "Fades…" }));
}

const crossfadeField = () => screen.getByRole("textbox", { name: "Crossfade with next clip (seconds)" }) as HTMLInputElement;

describe("Fades… on a clip another audio clip starts at the end of", () => {
  it("shows its crossfade in seconds and sets it as typed, in one edit", async () => {
    const { bridge, user } = await showing(twoTakes(join(RATE)));
    await openFades(user);
    expect(crossfadeField().value).toBe("1");

    await user.clear(crossfadeField());
    await user.type(crossfadeField(), "1.5{Enter}");

    await waitFor(() => expect(sentOfType(bridge, "crossfadeClips")).toEqual([{ type: "crossfadeClips", clipId: VERSE_TAKE, frames: 1.5 * RATE }]));
    expect(sentOfType(bridge, "fadeClip")).toEqual([]);
  });

  it("refuses a crossfade beside a fade out, or longer than the hidden audio allows, sending nothing", async () => {
    const { bridge, user } = await showing(twoTakes(join(0), RATE));
    await openFades(user);

    await user.clear(crossfadeField());
    await user.type(crossfadeField(), "1{Enter}");
    expect(screen.getByRole("alert").textContent).toBe("A crossfade replaces the fade out: set one of them to 0.");

    await user.clear(screen.getByRole("textbox", { name: "Fade out (seconds)" }));
    await user.type(screen.getByRole("textbox", { name: "Fade out (seconds)" }), "0");
    await user.clear(crossfadeField());
    await user.type(crossfadeField(), "5{Enter}");
    expect(screen.getByRole("alert").textContent).toBe("The crossfade can last at most 4 seconds.");
    expect(sentOfType(bridge, "crossfadeClips")).toEqual([]);
  });

  it("swaps a fade out for a crossfade, sending only the crossfade, which takes the fade out off", async () => {
    const { bridge, user } = await showing(twoTakes(join(0), RATE));
    await openFades(user);

    await user.clear(screen.getByRole("textbox", { name: "Fade out (seconds)" }));
    await user.type(screen.getByRole("textbox", { name: "Fade out (seconds)" }), "0");
    await user.clear(crossfadeField());
    await user.type(crossfadeField(), "2{Enter}");

    await waitFor(() => expect(sentOfType(bridge, "crossfadeClips")).toEqual([{ type: "crossfadeClips", clipId: VERSE_TAKE, frames: 2 * RATE }]));
    expect(sentOfType(bridge, "fadeClip")).toEqual([]);
  });

  it("sets a crossfade and a fade in together as one step, the crossfade first", async () => {
    const { bridge, user } = await showing(twoTakes(join(RATE)));
    await openFades(user);

    await user.clear(screen.getByRole("textbox", { name: "Fade in (seconds)" }));
    await user.type(screen.getByRole("textbox", { name: "Fade in (seconds)" }), "0.5");
    await user.clear(crossfadeField());
    await user.type(crossfadeField(), "2{Enter}");

    await waitFor(() =>
      expect(bridge.batches).toEqual([
        [
          { type: "crossfadeClips", clipId: VERSE_TAKE, frames: 2 * RATE },
          { type: "fadeClip", clipId: VERSE_TAKE, inFrames: RATE / 2, outFrames: 0 },
        ],
      ]),
    );
    expect(bridge.commands.filter((command) => command.type === "crossfadeClips" || command.type === "fadeClip")).toEqual([]);
  });

  it("keeps the second clip's fade in, which the crossfade replaces, from being typed", async () => {
    const project = twoTakes(join(RATE));
    const [synth, vocals] = project.tracks;
    const chorus = { ...vocals.clips[1], fades: { ...vocals.clips[1].fades!, crossfadeInFrames: RATE / 2 } };
    const { user } = await showing({ ...project, tracks: [synth, { ...vocals, clips: [vocals.clips[0], chorus] }] });
    await act(async () => {
      fireEvent.contextMenu(blockNamed("Chorus take"), { clientX: 500, clientY: 30 });
    });
    await user.click(within(screen.getByRole("menu", { name: "Clip" })).getByRole("menuitem", { name: "Fades…" }));

    const fadeIn = screen.getByRole("textbox", { name: "Fade in (seconds)" }) as HTMLInputElement;
    expect(fadeIn.disabled).toBe(true);
    expect(fadeIn.closest("label")?.title).toBe("It crossfades in from the clip before it: take that crossfade off to fade it in.");
  });

  it("is greyed out with the reason where no crossfade can be set", async () => {
    const why = "\u201cChorus take\u201d has no audio before its start to crossfade with";
    const { user } = await showing(twoTakes(join(0, why)));
    await openFades(user);

    expect(crossfadeField().disabled).toBe(true);
    expect(screen.getByText(`No crossfade here: ${why}.`)).toBeTruthy();
  });

  it("has no crossfade field on a clip nothing starts at the end of", async () => {
    const { user } = await showing(twoTakes(join(0)));
    await act(async () => {
      fireEvent.contextMenu(blockNamed("Chorus take"), { clientX: 500, clientY: 30 });
    });
    await user.click(within(screen.getByRole("menu", { name: "Clip" })).getByRole("menuitem", { name: "Fades…" }));

    expect(screen.queryByRole("textbox", { name: "Crossfade with next clip (seconds)" })).toBeNull();
  });
});
