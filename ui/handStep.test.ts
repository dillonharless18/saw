import { describe, expect, it } from "vitest";

import type { EditCommand } from "./bridge";
import { commandStep, sendHandStep } from "./handStep";
import { createFakeBridge, emptyProject, track } from "./testing/fakeBridge";

const twoTracks = { ...emptyProject, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };
const tempo: EditCommand = { type: "setTempo", bpm: 96 };
const length: EditCommand = { type: "setLength", bars: 12 };

describe("a hand step leaves the page through the bridge call its path has always made", () => {
  it("sends one command through applyCommand, and answers with the bridge's answer", async () => {
    const bridge = createFakeBridge(twoTracks);
    const answer = { project: { ...twoTracks, tempoBpm: 96 }, notes: [] };
    bridge.respond = () => answer;

    const made = await sendHandStep(bridge, commandStep(tempo));

    expect(bridge.commands).toEqual([tempo]);
    expect(bridge.batches).toEqual([]);
    expect(made).toBe(answer);
  });

  it("sends a batch through applyCommands as one edit, even a batch of one", async () => {
    const bridge = createFakeBridge(twoTracks);

    await sendHandStep(bridge, { type: "commands", commands: [tempo, length] });
    await sendHandStep(bridge, { type: "commands", commands: [length] });

    expect(bridge.batches).toEqual([[tempo, length], [length]]);
    expect(bridge.commands).toEqual([]);
  });

  it("sends undo and redo as undo and redo", async () => {
    const bridge = createFakeBridge(twoTracks);

    await sendHandStep(bridge, { type: "undo" });
    await sendHandStep(bridge, { type: "redo" });
    await sendHandStep(bridge, { type: "redo" });

    expect(bridge.undoCalls).toBe(1);
    expect(bridge.redoCalls).toBe(2);
  });

  it("sends a card's Undo as an undo of that step", async () => {
    const bridge = createFakeBridge(twoTracks);
    const answer = { project: twoTracks, notes: [], undone: true };
    bridge.respondStepUndo = () => answer;

    const made = await sendHandStep(bridge, { type: "undoStep", step: 7 });

    expect(bridge.stepUndoCalls).toEqual([7]);
    expect(made).toBe(answer);
  });

  it("sends adding and duplicating a track as the shell's own calls, which name the new track", async () => {
    const bridge = createFakeBridge(twoTracks);

    await sendHandStep(bridge, { type: "addTrack", sound: "bass" });
    await sendHandStep(bridge, { type: "duplicateTrack", trackId: 2 });

    expect(bridge.addTrackSounds).toEqual(["bass"]);
    expect(bridge.duplicateCalls).toEqual([2]);
  });
});

const pageSources = import.meta.glob<string>(
  ["./**/*.{ts,tsx}", "!./**/*.test.{ts,tsx}", "!./testing/**", "!./node_modules/**"],
  { query: "?raw", import: "default", eager: true },
);
const CALLS_THAT_CHANGE_THE_HISTORY = /\.(applyCommands?|undo|redo|undoStep|addTrack|duplicateTrack)\b/;
const THE_GATE_AND_THE_BRIDGE = ["./handStep.ts", "./bridge.ts"];

describe("one gate for every hand change", () => {
  it("reads the page's own sources", () => {
    expect(Object.keys(pageSources)).toEqual(expect.arrayContaining(["./App.tsx", ...THE_GATE_AND_THE_BRIDGE]));
  });

  it("leaves no code in the page but the gate calling the bridge for a change to the history", () => {
    const callers = Object.entries(pageSources)
      .filter(([path, source]) => !THE_GATE_AND_THE_BRIDGE.includes(path) && CALLS_THAT_CHANGE_THE_HISTORY.test(source))
      .map(([path]) => path);

    expect(callers).toEqual([]);
  });
});
