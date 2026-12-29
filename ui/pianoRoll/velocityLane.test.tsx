import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import { PLOT_HEIGHT } from "./laneParts";
import { PAD_GUTTER } from "./PianoRoll";
import { velocityAlpha } from "./rollPicture";
import { velocityAtY } from "./velocityStrokes";
import { useCanvasStandIn } from "../testing/canvasStandIn";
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

const velocitySwitch = () => within(screen.getByRole("toolbar", { name: "Show lanes" })).queryByRole("button", { name: "Velocity" });

async function renderApp(open: ProjectView = project, { velocityAsYouDrag = true } = {}) {
  const bridge = createFakeBridge(open);
  bridge.velocityShownAsYouDrag = velocityAsYouDrag;
  const canvas = await renderLoaded(<App bridge={bridge} />);
  const user = userEvent.setup();
  await user.click(velocitySwitch()!);
  return { bridge, canvas, user };
}

const lane = () => screen.queryByRole("group", { name: "Velocity lane" });
const STEM = /M(-?[\d.]+) [\d.]+V(-?[\d.]+)/g;
const stemsDrawn = (chosen: boolean) =>
  [...(lane()?.querySelectorAll(`.velocity-lane-stem[data-chosen="${chosen}"]`) ?? [])].flatMap((stems) =>
    [...(stems.getAttribute("d") ?? "").matchAll(STEM)].map(([, x, top]) => ({ x: Number(x), velocity: velocityAtY(Number(top), PLOT_HEIGHT), strength: Number(stems.parentElement?.getAttribute("opacity")) })),
  );
const bars = () => stemsDrawn(false).map(({ x, velocity }) => ({ x, velocity })).sort((a, b) => a.x - b.x || b.velocity - a.velocity);
const chosenBars = () => stemsDrawn(true).map(({ x, velocity }) => ({ x, velocity }));
const strengths = () => [...stemsDrawn(false), ...stemsDrawn(true)].map(({ velocity, strength }) => ({ velocity, strength }));
const onBar = (x: number, y: number) => ({ clientX: GUTTER + x, clientY: y });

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

  it("leaves the selection as it was when the drag is redone", async () => {
    const { bridge, canvas } = await renderApp(chordAndHigh);
    await click(canvas, onLow);
    const set64 = { ...chordAndHigh, notes: [low, lowPartner, { ...high, velocity: 64 }] };
    bridge.respond = () => ({ project: { ...set64, doneSteps: [1] }, notes: [ref(high)] });
    await drag(lane()!, onBar(HIGH_X, TOP), onBar(HIGH_X, MIDDLE));
    bridge.respondHistory = () => ({ project: { ...chordAndHigh, doneSteps: [], redoStep: 1 }, notes: [ref(high)] });
    await pressKey("z", { metaKey: true });
    bridge.respondHistory = () => ({ project: { ...set64, doneSteps: [1], redoStep: null }, notes: [ref(high)] });

    await pressKey("Z", { metaKey: true, shiftKey: true });

    expect(bridge.redoCalls).toBe(1);
    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(chosenBars()).toEqual([{ x: LOW_X, velocity: low.velocity }]);
  });

  it("leaves Redo of any other edit selecting what it changed", async () => {
    const { bridge, canvas } = await renderApp(chordAndHigh);
    await click(canvas, onLow);
    bridge.respond = () => ({ project: { ...chordAndHigh, doneSteps: [1] }, notes: [ref(high)] });
    await drag(lane()!, onBar(HIGH_X, TOP), onBar(HIGH_X, MIDDLE));
    bridge.respondHistory = () => ({ project: { ...chordAndHigh, doneSteps: [1], redoStep: 2 }, notes: [] });
    await pressKey("z", { metaKey: true });
    bridge.respondHistory = () => ({ project: { ...chordAndHigh, doneSteps: [1, 2], redoStep: null }, notes: [ref(high)] });

    await pressKey("Z", { metaKey: true, shiftKey: true });

    expect(chosenBars()).toEqual([{ x: HIGH_X, velocity: high.velocity }]);
  });

  it("is hidden when SAW opens", async () => {
    await renderLoaded(<App bridge={createFakeBridge(project)} />);

    expect(lane()).toBeNull();
    expect(velocitySwitch()?.getAttribute("aria-pressed")).toBe("false");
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

const pressOnBar = (x: number, y: number) => fireEvent.mouseDown(lane()!, { button: 0, ...onBar(x, y) });
const moveTo = (x: number, y: number) => fireEvent.mouseMove(window, onBar(x, y));
const letGoWithEscape = (x: number, y: number) => {
  fireEvent.keyDown(window, { key: "Escape" });
  fireEvent.mouseUp(window, onBar(x, y));
};

describe("velocity as you drag", () => {
  let roll: HTMLCanvasElement | null = null;
  let strengthsSinceTheRollWasWiped: number[] = [];
  useCanvasStandIn(
    (method, _args, canvas) => {
      if (method === "clearRect" && canvas === roll) strengthsSinceTheRollWasWiped = [];
    },
    (property, value, canvas) => {
      if (property === "globalAlpha" && canvas === roll) strengthsSinceTheRollWasWiped.push(Number(value));
    },
  );
  const rollDraws = (velocity: number) => strengthsSinceTheRollWasWiped.includes(velocityAlpha(velocity));
  const renderWatched = async (open: ProjectView = project, options = {}) => {
    const shown = await renderApp(open, options);
    roll = shown.canvas instanceof HTMLCanvasElement ? shown.canvas : null;
    strengthsSinceTheRollWasWiped = [];
    return shown;
  };

  it("draws each bar as strong as its note, by the roll's own rule, chosen or not", async () => {
    const quiet: NoteView = { ...high, noteId: 4, startTick: 1_920, velocity: 20 };
    const { canvas } = await renderWatched({ ...project, notes: [low, quiet, high] });
    await click(canvas, onLow);

    expect(strengths()).toEqual([
      { velocity: 20, strength: velocityAlpha(20) },
      { velocity: 100, strength: velocityAlpha(100) },
      { velocity: 100, strength: velocityAlpha(100) },
    ]);
  });

  it("shades the roll's notes as the drag sets them, and Escape puts them back, with nothing sent", async () => {
    const { bridge } = await renderWatched();
    expect(rollDraws(64)).toBe(false);

    await act(async () => {
      pressOnBar(HIGH_X, TOP);
      moveTo(HIGH_X, MIDDLE);
    });
    expect(rollDraws(64)).toBe(true);
    expect(strengths()).toContainEqual({ velocity: 64, strength: velocityAlpha(64) });

    await act(async () => letGoWithEscape(HIGH_X, MIDDLE));

    expect(rollDraws(64)).toBe(false);
    expect(bridge.commands).toEqual([]);
  });

  it("still sends one edit when the drag is let go", async () => {
    const { bridge } = await renderWatched();

    await drag(lane()!, onBar(LOW_X, MIDDLE), onBar(HIGH_X, MIDDLE));

    expect(bridge.commands).toEqual([{ type: "setVelocities", notes: [set(low, 64), set(high, 64)] }]);
  });

  it("shades the hits of the drum grid as the drag sets them", async () => {
    const DRUMS = 2;
    const kick: NoteView = { clipId: 2, noteId: 9, trackId: DRUMS, pitch: 36, startTick: 0, durationTicks: 240, velocity: 70, lyric: "" };
    const { user } = await renderWatched({ ...project, tracks: [track(1, "Synth"), track(DRUMS, "Drums", { sound: "drums" })], notes: [...project.notes, kick] });
    await showTrack(user, "Drums");
    roll = screen.getByLabelText<HTMLCanvasElement>("Step grid");
    const onTheKick = (y: number) => ({ clientX: PAD_GUTTER, clientY: y });

    await act(async () => {
      fireEvent.mouseDown(lane()!, { button: 0, ...onTheKick(TOP) });
      fireEvent.mouseMove(window, onTheKick(MIDDLE));
    });

    expect(rollDraws(64)).toBe(true);
  });

  it("when turned off, draws every bar solid and leaves the roll as it is until the drag is let go", async () => {
    await renderWatched(project, { velocityAsYouDrag: false });
    expect(strengths().map(({ strength }) => strength)).toEqual([1, 1]);

    await act(async () => {
      pressOnBar(HIGH_X, TOP);
      moveTo(HIGH_X, MIDDLE);
    });

    expect(rollDraws(64)).toBe(false);
    expect(bars()[1]).toEqual({ x: HIGH_X, velocity: 64 });
  });

  it("is turned off and on by Settings at once", async () => {
    const { bridge } = await renderWatched();

    await act(async () => bridge.velocityAsYouDragHeard(false));
    expect(strengths().map(({ strength }) => strength)).toEqual([1, 1]);

    await act(async () => bridge.velocityAsYouDragHeard(true));
    expect(strengths().map(({ strength }) => strength)).toEqual([velocityAlpha(100), velocityAlpha(100)]);
  });

  it("leaves no stroke behind when turned off mid-drag and on again after it", async () => {
    const { bridge } = await renderWatched();
    await act(async () => {
      pressOnBar(HIGH_X, TOP);
      moveTo(HIGH_X, MIDDLE);
    });

    await act(async () => bridge.velocityAsYouDragHeard(false));
    await act(async () => letGoWithEscape(HIGH_X, MIDDLE));
    await act(async () => bridge.velocityAsYouDragHeard(true));

    expect(rollDraws(64)).toBe(false);
  });
});
