import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { NoteView, PadView, ProjectView, ProposalView } from "./bridge";
import { PAD_GUTTER } from "./pianoRoll/PianoRoll";
import { LEAST_PAD_ROW_HEIGHT } from "./pianoRoll/rowScroll";
import { useCanvasStandIn } from "./testing/canvasStandIn";
import { createFakeBridge, PADS, track } from "./testing/fakeBridge";
import { THIRTEEN_PADS, TWENTY_THREE_PADS } from "./testing/kits";
import { click, drag, FIXED_ROLL_HEIGHT, FIXED_ROLL_WIDTH, GRID_STEP, pressKey, project, useFixedRollSize, useRollOfHeight } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

const SWITCH_NAME = "Show Only Sounds in Use";
const SHORT_EDITOR_HEIGHT = 260;
const STEP_PX = 23;
const SYNTH = 1;
const DRUMS = 2;
const MORE_DRUMS = 3;

const EIGHT_PADS = PADS;

const KICK = 36;
const SNARE = 38;
const CLOSED_HAT = 42;
const CRASH = 49;
const SPLASH = 55;

beforeEach(useFixedRollSize);
afterEach(cleanup);

let nextId = 100;
const hitOn = (pitch: number, step = 0, trackId = DRUMS): NoteView => ({
  clipId: trackId,
  noteId: (nextId += 1),
  trackId,
  pitch,
  startTick: step * GRID_STEP,
  durationTicks: GRID_STEP,
  velocity: 100,
  lyric: "",
});

const kitOf = (pads: PadView[], hits: NoteView[], more: Partial<ProjectView> = {}): ProjectView => ({
  ...project,
  pads,
  tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" }), track(MORE_DRUMS, "More Drums", { sound: "drums" })],
  notes: [...project.notes, ...hits],
  ...more,
});

const user = () => userEvent.setup();
const showTrack = async (name: string) => {
  await user().click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name }));
  await act(async () => {});
};

async function renderDrums(open: ProjectView) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  await act(async () => {
    render(<App bridge={bridge} createProvider={() => provider} />);
  });
  await showTrack("Drums");
  return { bridge, canvas: screen.getByLabelText("Step grid") };
}

const theSwitch = () => screen.getByRole("button", { name: SWITCH_NAME });
const isOn = () => theSwitch().getAttribute("aria-pressed") === "true";
const flipTheSwitch = async () => {
  await user().click(theSwitch());
  await act(async () => {});
};

const rowsScroller = (canvas: HTMLElement) => canvas.parentElement as HTMLElement;
const gridHeightOf = (canvas: HTMLElement) => (canvas as HTMLCanvasElement).height;
const FILLS_ITS_FRAME = "100%";

describe("Show Only Sounds in Use", () => {
  let frame: { method: string; args: unknown[] }[] = [];
  useCanvasStandIn((method, args, canvas) => {
    if (canvas.getAttribute("aria-label") !== "Step grid") return;
    if (method === "clearRect") frame = [];
    frame.push({ method, args });
  });
  const rowsDrawn = () => frame.filter((call) => call.method === "fillText").map((call) => call.args[0]);
  const rowMiddles = () => frame.filter((call) => call.method === "fillText").map((call) => call.args[2]);
  const namesFromTheTop = (pads: PadView[]) => pads.map((pad) => pad.name).reverse();

  describe("the switch", () => {
    it("is on the drum editor, off, and named for a pointer and for a screen reader", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK)]));

      expect(isOn()).toBe(false);
      expect(theSwitch().getAttribute("title")).toBe(`${SWITCH_NAME} (U)`);
      expect(theSwitch().getAttribute("aria-keyshortcuts")).toBe("U");
      expect(theSwitch().textContent).toBe("");
      expect(theSwitch().querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
    });

    it("is not on a track of pitches", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, []));
      await showTrack("Synth");

      expect(screen.queryByRole("button", { name: SWITCH_NAME })).toBeNull();
    });

    it("off, draws every pad's row", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK), hitOn(SNARE, 4)]));

      expect(rowsDrawn()).toEqual(namesFromTheTop(THIRTEEN_PADS));
    });

    it("a click turns it on: only the pads with hits keep their rows", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK), hitOn(SNARE, 4), hitOn(CLOSED_HAT, 2)]));

      await flipTheSwitch();

      expect(isOn()).toBe(true);
      expect(rowsDrawn()).toEqual(["closed hat", "snare", "kick"]);
    });

    it("a second click brings every row back", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK)]));

      await flipTheSwitch();
      await flipTheSwitch();

      expect(isOn()).toBe(false);
      expect(rowsDrawn()).toEqual(namesFromTheTop(THIRTEEN_PADS));
    });

    it("a click hands the keys back, so Space still plays", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK)]));

      await flipTheSwitch();

      expect(document.activeElement).not.toBe(theSwitch());
    });

    it("Space on it flips it and does not start playback", async () => {
      const { bridge } = await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK)]));
      theSwitch().focus();

      await pressKey(" ", { code: "Space" }, theSwitch());

      expect(isOn()).toBe(true);
      expect(bridge.toggleCalls).toBe(0);
    });

    it("Enter on it flips it", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK)]));
      theSwitch().focus();

      await user().keyboard("{Enter}");

      expect(isOn()).toBe(true);
    });

    it("U flips it from anywhere on a drum track", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK)]));

      await pressKey("u");
      expect(isOn()).toBe(true);
      expect(rowsDrawn()).toEqual(["kick"]);

      await pressKey("u");
      expect(isOn()).toBe(false);
    });

    it("stays on from one drum track to the next, each showing its own pads in use", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK), hitOn(CRASH, 0, MORE_DRUMS)]));
      await flipTheSwitch();

      await showTrack("More Drums");

      expect(isOn()).toBe(true);
      expect(rowsDrawn()).toEqual(["crash"]);
    });
  });

  describe("nothing that sounds is hidden", () => {
    it("a drum track with no hits shows every row", async () => {
      await renderDrums(kitOf(THIRTEEN_PADS, []));

      await flipTheSwitch();

      expect(rowsDrawn()).toEqual(namesFromTheTop(THIRTEEN_PADS));
    });

    it("a hit recorded onto a hidden pad gives the pad its row", async () => {
      const kick = hitOn(KICK);
      const { bridge } = await renderDrums(kitOf(THIRTEEN_PADS, [kick]));
      await flipTheSwitch();

      await act(async () => {
        bridge.emitRecorded({ project: kitOf(THIRTEEN_PADS, [kick, hitOn(CRASH, 8)]), leftOut: "", beatbox: null });
      });

      expect(rowsDrawn()).toEqual(["crash", "kick"]);
    });

    it("a pad played on a MIDI keyboard gets its row while it sounds, and keeps it", async () => {
      const { bridge } = await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK)]));
      await flipTheSwitch();

      await act(async () => bridge.emitLiveNotes({ trackId: DRUMS, notes: [{ pitch: CLOSED_HAT, startTick: 0, durationTicks: GRID_STEP, velocity: 90 }] }));
      expect(rowsDrawn()).toEqual(["closed hat", "kick"]);

      await act(async () => bridge.emitLiveNotes({ trackId: DRUMS, notes: [] }));
      expect(rowsDrawn()).toEqual(["closed hat", "kick"]);
    });

    it("a hit Claude proposes on a hidden pad gives the pad its row", async () => {
      const kick = hitOn(KICK);
      const proposal: ProposalView = {
        id: 1,
        variations: [{ label: "" }],
        pickedForAll: 0,
        tracks: [],
        parts: [{ trackId: DRUMS, range: { startTick: 0, endTick: 3_840 }, removed: [], added: [hitOn(SPLASH, 12)], clips: [] }],
        hearing: "proposal",
        notApplied: null,
      };
      const { bridge } = await renderDrums(kitOf(THIRTEEN_PADS, [kick]));
      await flipTheSwitch();

      await act(async () => {
        bridge.emitRecorded({ project: kitOf(THIRTEEN_PADS, [kick], { proposal }), leftOut: "", beatbox: null });
      });

      expect(rowsDrawn()).toEqual(["splash", "kick"]);
    });

    it("a row stays when its last hit is deleted, so the rows do not jump while you edit", async () => {
      const { bridge, canvas } = await renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK), hitOn(SNARE, 4)]));
      await flipTheSwitch();
      const rowPx = FIXED_ROLL_HEIGHT / 2;
      const onTheSnareHit = { clientX: PAD_GUTTER + 4.5 * STEP_PX, clientY: rowPx / 2 };

      await click(canvas, onTheSnareHit);
      await pressKey("Delete");

      expect(bridge.commands.map((command) => command.type)).toEqual(["deleteNotes"]);
      expect(rowsDrawn()).toEqual(["snare", "kick"]);
    });
  });

  describe("dragging a hit to another row with the switch on", () => {
    const THREE_ROWS_PX = FIXED_ROLL_HEIGHT / 3;
    const onRow = (fromTheTop: number, step = 0) => ({ clientX: PAD_GUTTER + (step + 0.5) * STEP_PX, clientY: (fromTheTop + 0.5) * THREE_ROWS_PX });
    const HAT_ROW = 0;
    const SNARE_ROW = 1;
    const KICK_ROW = 2;
    const placeOf = (pitch: number) => THIRTEEN_PADS.findIndex((pad) => pad.pitch === pitch);
    const threeRows = () => renderDrums(kitOf(THIRTEEN_PADS, [hitOn(KICK), hitOn(SNARE, 4), hitOn(CLOSED_HAT, 8)]));

    it.each([
      ["the snare's row", SNARE_ROW, SNARE],
      ["the closed hat's row", HAT_ROW, CLOSED_HAT],
    ])("a kick dropped on %s is moved that many pads along the whole kit, so it lands on that pad", async (_name, row, pitch) => {
      const { bridge, canvas } = await threeRows();
      await flipTheSwitch();

      await drag(canvas, onRow(KICK_ROW), onRow(row));

      expect(bridge.commands).toEqual([expect.objectContaining({ type: "moveNotes", deltaTicks: 0, deltaPitch: placeOf(pitch) - placeOf(KICK) })]);
    });

    it("a hat dropped on the kick's row goes down the whole kit to the kick", async () => {
      const { bridge, canvas } = await threeRows();
      await flipTheSwitch();

      await drag(canvas, onRow(HAT_ROW, 8), onRow(KICK_ROW, 8));

      expect(bridge.commands).toEqual([expect.objectContaining({ type: "moveNotes", deltaPitch: placeOf(KICK) - placeOf(CLOSED_HAT) })]);
    });
  });

  describe("rows that stay readable", () => {
    it.each([
      ["eight", EIGHT_PADS, 260],
      ["thirteen", THIRTEEN_PADS, 416],
      ["twenty-three", TWENTY_THREE_PADS, 736],
    ])("%s pads in a short editor: every pad has a row in a grid %i px tall", async (_name, pads, height) => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(pads, []));

      expect(gridHeightOf(canvas)).toBe(height);
      expect(rowsDrawn()).toEqual(namesFromTheTop(pads));
      const rowPx = height / pads.length;
      expect(rowPx).toBeGreaterThanOrEqual(LEAST_PAD_ROW_HEIGHT);
      expect(rowMiddles()).toEqual(pads.map((_pad, fromTheTop) => (fromTheTop + 0.5) * rowPx));
    });

    it("rows that fit share a taller editor's height, as they always did", async () => {
      const { canvas } = await renderDrums(kitOf(THIRTEEN_PADS, []));

      expect(gridHeightOf(canvas)).toBe(FIXED_ROLL_HEIGHT);
      expect(canvas.style.height).toBe(FILLS_ITS_FRAME);
    });

    it("rows that overflow are drawn on a grid as tall as they need, over the editor's whole width", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(THIRTEEN_PADS, []));

      expect(canvas.style.height).toBe("416px");
      expect(canvas.style.width).toBe(`${FIXED_ROLL_WIDTH}px`);
    });

    it("a track of pitches is as tall as the editor", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      await renderDrums(kitOf(TWENTY_THREE_PADS, []));
      await showTrack("Synth");

      expect(gridHeightOf(screen.getByLabelText("Piano roll"))).toBe(SHORT_EDITOR_HEIGHT);
    });

    it("with the switch on, the few rows left share the editor's height again", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(TWENTY_THREE_PADS, [hitOn(KICK), hitOn(SNARE, 4)]));

      await flipTheSwitch();

      expect(gridHeightOf(canvas)).toBe(SHORT_EDITOR_HEIGHT);
      expect(rowMiddles()).toEqual([65, 195]);
    });
  });

  describe("reaching every row", () => {
    const wheelOver = (target: HTMLElement, init: object) => {
      let leftToThePage = true;
      act(() => {
        leftToThePage = fireEvent.wheel(target, { clientX: PAD_GUTTER + 100, clientY: 100, ...init });
      });
      return leftToThePage;
    };
    const UP_AND_DOWN = { deltaY: 40 };
    const SIDEWAYS = { deltaX: 40 };

    it("a drum track whose rows overflow opens at the foot, where the kick is", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(TWENTY_THREE_PADS, []));

      expect(rowsScroller(canvas).scrollTop).toBe(736 - SHORT_EDITOR_HEIGHT);
      expect(rowsScroller(canvas).style.overflowY).toBe("auto");
    });

    it("an up-and-down wheel over rows that overflow is left to scroll the rows", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(THIRTEEN_PADS, []));

      expect(wheelOver(canvas, UP_AND_DOWN)).toBe(true);
    });

    it("a sideways wheel over them still scrolls time", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(THIRTEEN_PADS, []));

      expect(wheelOver(canvas, SIDEWAYS)).toBe(false);
    });

    it("an up-and-down wheel over the ruler still scrolls time", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      await renderDrums(kitOf(THIRTEEN_PADS, []));

      expect(wheelOver(screen.getByLabelText("Ruler"), UP_AND_DOWN)).toBe(false);
    });

    it("an up-and-down wheel scrolls time while every row shows, as before", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(EIGHT_PADS, []));

      expect(wheelOver(canvas, UP_AND_DOWN)).toBe(false);
      expect(rowsScroller(canvas).style.overflowY).toBe("hidden");
    });

    it("choosing a hit on a row out of sight brings its row into view", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(TWENTY_THREE_PADS, [hitOn(SPLASH)]));
      const splashRowTop = (TWENTY_THREE_PADS.length - 1 - 12) * LEAST_PAD_ROW_HEIGHT;

      await pressKey("a", { metaKey: true });

      expect(rowsScroller(canvas).scrollTop).toBe(splashRowTop);
    });

    it("rows that overflow can take the keyboard's focus, so its keys scroll them", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(TWENTY_THREE_PADS, []));

      expect(rowsScroller(canvas).tabIndex).toBe(0);
      expect(screen.getByRole("group", { name: "Pad rows" })).toBe(rowsScroller(canvas));
    });

    it("rows that all show are not a stop for the Tab key", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(EIGHT_PADS, []));

      expect(rowsScroller(canvas).hasAttribute("tabindex")).toBe(false);
    });

    it("rows that start to overflow when a ninth pad gets its row show their foot, where the kick is", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const eightInUse = THIRTEEN_PADS.slice(0, 8).map((pad, step) => hitOn(pad.pitch, step));
      const { bridge, canvas } = await renderDrums(kitOf(THIRTEEN_PADS, eightInUse));
      await flipTheSwitch();
      expect(rowsScroller(canvas).style.overflowY).toBe("hidden");

      await act(async () => {
        bridge.emitRecorded({ project: kitOf(THIRTEEN_PADS, [...eightInUse, hitOn(SPLASH, 12)]), leftOut: "", beatbox: null });
      });

      expect(rowsScroller(canvas).scrollTop).toBe(9 * LEAST_PAD_ROW_HEIGHT - SHORT_EDITOR_HEIGHT);
    });

    it("a row added elsewhere leaves the rows where you scrolled them, though a hit is chosen", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const nineInUse = THIRTEEN_PADS.slice(0, 9).map((pad, step) => hitOn(pad.pitch, step));
      const { bridge, canvas } = await renderDrums(kitOf(THIRTEEN_PADS, nineInUse));
      await flipTheSwitch();
      const onTheKick = { clientX: PAD_GUTTER + 0.5 * STEP_PX, clientY: 8.5 * LEAST_PAD_ROW_HEIGHT };
      await click(canvas, onTheKick);
      rowsScroller(canvas).scrollTop = 0;

      await act(async () => {
        bridge.emitRecorded({ project: kitOf(THIRTEEN_PADS, [...nineInUse, hitOn(SPLASH, 12)]), leftOut: "", beatbox: null });
      });

      expect(rowsScroller(canvas).scrollTop).toBe(0);
    });

    it("turning the switch off shows the foot of the rows again", async () => {
      useRollOfHeight(SHORT_EDITOR_HEIGHT);
      const { canvas } = await renderDrums(kitOf(TWENTY_THREE_PADS, [hitOn(KICK)]));
      await flipTheSwitch();
      expect(rowsScroller(canvas).scrollTop).toBe(0);

      await flipTheSwitch();

      expect(rowsScroller(canvas).scrollTop).toBe(736 - SHORT_EDITOR_HEIGHT);
    });
  });
});
