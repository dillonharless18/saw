import { describe, expect, it } from "vitest";

import type { EditCommand } from "./bridge";
import { refusedWords } from "./refusedEdit";

const notes = [{ clipId: 1, noteId: 1 }];

describe("the words a refused hand edit starts with", () => {
  it.each<[EditCommand, string]>([
    [{ type: "moveNotes", notes, deltaTicks: 0, deltaPitch: 1 }, "Could not move the notes"],
    [{ type: "resizeNotes", notes, deltaTicks: 120 }, "Could not resize the notes"],
    [{ type: "deleteNotes", notes }, "Could not delete the notes"],
    [{ type: "quantiseNotes", notes, stepTicks: 120 }, "Could not quantise the notes"],
    [{ type: "swingNotes", notes, stepTicks: 240, percent: 60 }, "Could not swing the notes"],
    [{ type: "setVelocities", notes: [{ clipId: 1, noteId: 1, velocity: 90 }] }, "Could not change the velocity"],
    [{ type: "setLyrics", notes: [{ clipId: 1, noteId: 1, lyric: "la" }] }, "Could not change the lyric"],
    [{ type: "setCycling", on: true }, "Could not switch the cycle"],
    [{ type: "addNote", trackId: 1, pitch: 60, startTick: 0, durationTicks: 120, velocity: 100 }, "Could not add the note"],
    [{ type: "setCycle", startTick: 0, endTick: 1920 }, "Could not set the cycle"],
    [{ type: "setKey", key: null }, "Could not change the key"],
    [{ type: "setLength", bars: 8 }, "Could not change the project's length"],
    [{ type: "setTempo", bpm: 120 }, "Could not change the tempo"],
  ])("%o: %s", (command, words) => {
    expect(refusedWords(command)).toBe(words);
  });

  it("names no edit it was not given words for", () => {
    expect(refusedWords({ type: "setMasterVolume", percent: 80 })).toBe("Could not make the change");
  });
});
