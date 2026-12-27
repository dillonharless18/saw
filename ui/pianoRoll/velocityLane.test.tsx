import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import { PLOT_HEIGHT } from "./laneParts";
import { velocityAtY } from "./velocityStrokes";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, drag, GUTTER, high, low, onLow, pinchOver, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const TOP = 0;
const MIDDLE = 24;
const FLOOR = 48;
const lowPartner: NoteView = { ...low, noteId: 3, pitch: 55, velocity: 90 };
const chordAndHigh: ProjectView = { ...project, notes: [low, lowPartner, high] };
const showTrack = async (user: ReturnType<typeof userEvent.setup>, name: string) => {
  await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name }));
  await act(async () => {});
};
const LOW_X = 0;
const HIGH_X = 384;
const set = (note: NoteView, velocity: number) => ({ ...ref(note), velocity });

async function renderApp(open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas, user: userEvent.setup() };
}

const lane = () => screen.queryByRole("group", { name: "Velocity lane" });
const STEM = /M(-?[\d.]+) [\d.]+V(-?[\d.]+)/g;
const stemsDrawn = (chosen: boolean) =>
  [...(lane()?.querySelector(`.velocity-lane-stem[data-chosen="${chosen}"]`)?.getAttribute("d") ?? "").matchAll(STEM)].map(([, x, top]) => ({ x: Number(x), velocity: velocityAtY(Number(top), PLOT_HEIGHT) }));
const bars = () => stemsDrawn(false);
const chosenBars = () => stemsDrawn(true);
const onBar = (x: number, y: number) => ({ clientX: GUTTER + x, clientY: y });
const velocitySwitch = () => within(screen.getByRole("toolbar", { name: "Show lanes" })).queryByRole("button", { name: "Velocity" });

describe("the velocity lane", () => {
  it("shows a bar for every note of the track, at the note's start, as tall as its velocity", async () => {
    await renderApp(chordAndHigh);

    expect(bars()).toEqual([
      { x: LOW_X, velocity: 100 },
      { x: LOW_X, velocity: 90 },
      { x: HIGH_X, velocity: 100 },
    ]);
  });

  it("moves its bars with the roll's zoom", async () => {
    const between: NoteView = { ...high, noteId: 4, startTick: 1_920, velocity: 77 };
    const { canvas } = await renderApp({ ...project, notes: [low, between, high] });
    const xOfBetween = () => bars().find((bar) => bar.velocity === between.velocity)?.x;
    const before = xOfBetween();

    await pinchOver(canvas);

    expect(xOfBetween()).toBeDefined();
    expect(xOfBetween()).not.toBe(before);
  });

  it("sets a note's velocity to the height its bar is dragged to, as one edit", async () => {
    const { bridge } = await renderApp();

    await drag(lane()!, onBar(HIGH_X, TOP), onBar(HIGH_X, MIDDLE));

    expect(bridge.commands).toEqual([{ type: "setVelocities", notes: [set(high, 64)] }]);
  });

  it("sets a bar with a click on the lane", async () => {
    const { bridge } = await renderApp();

    await click(lane()!, onBar(LOW_X, FLOOR));

    expect(bridge.commands).toEqual([{ type: "setVelocities", notes: [set(low, 1)] }]);
  });

  it.each([
    ["the lane's name", -10],
    ["under the floor", FLOOR + 9],
  ])("takes no press on %s", async (_, y) => {
    const { bridge } = await renderApp();

    await click(lane()!, onBar(HIGH_X, y));

    expect(bridge.commands).toEqual([]);
  });

  it("sets every note a drag crosses in one edit", async () => {
    const { bridge } = await renderApp();

    await drag(lane()!, onBar(LOW_X, TOP), onBar(HIGH_X, TOP));

    expect(bridge.commands).toEqual([{ type: "setVelocities", notes: [set(low, 127), set(high, 127)] }]);
  });

  it("shows the velocity being set and the bars' new heights while dragging, and sends nothing when let go with Escape", async () => {
    const { bridge } = await renderApp();

    await act(async () => {
      fireEvent.mouseDown(lane()!, { button: 0, ...onBar(HIGH_X, TOP) });
      fireEvent.mouseMove(window, onBar(HIGH_X, MIDDLE));
    });
    expect(screen.getByRole("status", { name: "Velocity being set" }).textContent).toBe("Velocity 64");
    expect(bars()[1]).toEqual({ x: HIGH_X, velocity: 64 });

    await act(async () => {
      fireEvent.keyDown(window, { key: "Escape" });
      fireEvent.mouseUp(window, onBar(HIGH_X, MIDDLE));
    });

    expect(bridge.commands).toEqual([]);
    expect(bars()[1]).toEqual({ x: HIGH_X, velocity: 100 });
    expect(screen.queryByRole("status", { name: "Velocity being set" })).toBeNull();
  });

  it("moves the whole of a chord when none of it is selected", async () => {
    const { bridge } = await renderApp(chordAndHigh);

    await drag(lane()!, onBar(LOW_X, TOP), onBar(LOW_X, MIDDLE));

    expect(bridge.commands).toEqual([{ type: "setVelocities", notes: [set(low, 64), set(lowPartner, 64)] }]);
  });

  it("moves only the selected notes of a chord, and shows them chosen", async () => {
    const { bridge, canvas } = await renderApp(chordAndHigh);
    await click(canvas, onLow);
    expect(chosenBars()).toEqual([{ x: LOW_X, velocity: low.velocity }]);
    expect(bars()).toEqual([{ x: LOW_X, velocity: lowPartner.velocity }, { x: HIGH_X, velocity: high.velocity }]);

    await drag(lane()!, onBar(LOW_X, TOP), onBar(LOW_X, MIDDLE));

    expect(bridge.commands.at(-1)).toEqual({ type: "setVelocities", notes: [set(low, 64)] });
  });

  it("leaves the selection as it was, so the next drag moves what this one did", async () => {
    const { bridge, canvas } = await renderApp(chordAndHigh);
    await click(canvas, onLow);
    bridge.respond = () => ({ project: { ...chordAndHigh, notes: [low, lowPartner, { ...high, velocity: 64 }] }, notes: [ref(high)] });

    await drag(lane()!, onBar(HIGH_X, TOP), onBar(HIGH_X, MIDDLE));

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(chosenBars()).toEqual([{ x: LOW_X, velocity: low.velocity }]);
  });

  it("leaves the selection as it was when the drag is undone", async () => {
    const { bridge, canvas } = await renderApp(chordAndHigh);
    await click(canvas, onLow);
    bridge.respond = () => ({ project: { ...chordAndHigh, notes: [low, lowPartner, { ...high, velocity: 64 }], doneSteps: [1] }, notes: [ref(high)] });
    await drag(lane()!, onBar(HIGH_X, TOP), onBar(HIGH_X, MIDDLE));
    bridge.respondHistory = () => ({ project: { ...chordAndHigh, doneSteps: [], redoStep: 1 }, notes: [ref(high)] });

    await pressKey("z", { metaKey: true });

    expect(bridge.undoCalls).toBe(1);
    expect(chosenBars()).toEqual([{ x: LOW_X, velocity: low.velocity }]);
  });

  it("is hidden and shown again by its switch among the lane switches", async () => {
    const { user } = await renderApp();
    expect(velocitySwitch()?.getAttribute("aria-pressed")).toBe("true");

    await user.click(velocitySwitch()!);

    expect(lane()).toBeNull();
    expect(velocitySwitch()?.getAttribute("aria-pressed")).toBe("false");

    await user.click(velocitySwitch()!);

    expect(lane()).not.toBeNull();
  });

  it("is under the step grid of a drum track too", async () => {
    const DRUMS = 2;
    const kick: NoteView = { clipId: 2, noteId: 9, trackId: DRUMS, pitch: 36, startTick: 0, durationTicks: 240, velocity: 70, lyric: "" };
    const { user } = await renderApp({ ...project, tracks: [track(1, "Synth"), track(DRUMS, "Drums", { sound: "drums" })], notes: [...project.notes, kick] });
    await showTrack(user, "Drums");

    expect(screen.getByLabelText("Step grid")).toBeTruthy();
    expect(bars().map((bar) => bar.velocity)).toEqual([70]);
  });

  it("is not offered on an audio track", async () => {
    const VOCALS = 2;
    const { user } = await renderApp({ ...project, tracks: [track(1, "Synth"), track(VOCALS, "Vocals", { sound: "audio", clips: [] })] });
    await showTrack(user, "Vocals");

    expect(lane()).toBeNull();
    expect(velocitySwitch()).toBeNull();
  });
});
