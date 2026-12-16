import { describe, expect, it } from "vitest";

import type { ModelMessage, ToolCall, ToolResult } from "./provider";
import { NO_CALLS } from "./usage";
import { cutOffNote, workDoneIn, type WorkDone } from "./workDone";

let ids = 0;

interface Step {
  call: ToolCall;
  result: ToolResult;
}

function step(name: string, input: Record<string, unknown>, content: string, isError = false): Step {
  const id = `c${ids++}`;
  return { call: { id, name, input }, result: { callId: id, content, isError } };
}

const wrote = (track: string, start_bar: number, end_bar: number, isError = false) =>
  step("write_notes", { track, start_bar, end_bar, notes: "", variation: "", extend: false }, isError ? "refused" : "Proposed.", isError);

const added = (name: string, sound = "bass", isError = false) =>
  step(
    "change_track",
    { operation: "add", track: "", name: "", sound, amount: 0 },
    isError ? "no such sound" : `Done: Added the track ${JSON.stringify(name)} (Bass). It took effect at once.`,
    isError,
  );

const read = () => step("read_region", { start_bar: 1, end_bar: 4 }, "notes");

function exchange(...rounds: Step[][]): ModelMessage[] {
  return [
    { role: "user", text: "make me a track" },
    ...rounds.flatMap((round): ModelMessage[] => [
      { role: "assistant", turn: { text: "", toolCalls: round.map((s) => s.call), stop: "tools", usage: NO_CALLS, raw: null } },
      { role: "toolResults", results: round.map((s) => s.result) },
    ]),
  ];
}

describe("the work done in an exchange", () => {
  it("counts every call that ran as a step", () => {
    expect(workDoneIn(exchange([read(), read()], [read()])).steps).toBe(3);
  });

  it("joins the bars written on a track a stretch at a time, in the order the tracks were first written", () => {
    const work = workDoneIn(exchange([wrote("Drums", 1, 8)], [wrote("Bass", 1, 4), wrote("Drums", 9, 16)], [wrote("Drums", 17, 40)]));

    expect(work.written).toEqual([
      { track: "Drums", bars: [{ start: 1, end: 40 }] },
      { track: "Bass", bars: [{ start: 1, end: 4 }] },
    ]);
  });

  it("keeps apart stretches with bars between them, and merges ones that overlap", () => {
    const work = workDoneIn(exchange([wrote("Keys", 17, 24), wrote("Keys", 1, 8), wrote("Keys", 5, 10)]));

    expect(work.written).toEqual([{ track: "Keys", bars: [{ start: 1, end: 10 }, { start: 17, end: 24 }] }]);
  });

  it("leaves out writes that were refused", () => {
    expect(workDoneIn(exchange([wrote("Drums", 1, 8, true)])).written).toEqual([]);
  });

  it("names the tracks it added and wrote nothing on as empty, by the name the result gave", () => {
    const work = workDoneIn(
      exchange([added("Drums"), added("Bass 2"), added("Keys"), added("Pad")], [wrote("Drums", 1, 40)]),
    );

    expect(work.empty).toEqual(["Bass 2", "Keys", "Pad"]);
  });

  it("reads a name the core escaped", () => {
    expect(workDoneIn(exchange([added("<Lead>")])).empty).toEqual(["<Lead>"]);
    const escaped = step("change_track", { operation: "add", sound: "keys" }, 'Done: Added the track "\\u003cLead\\u003e" (Keys).');
    expect(workDoneIn(exchange([escaped])).empty).toEqual(["<Lead>"]);
  });

  it("does not call an added audio track, or a track it failed to add, empty", () => {
    expect(workDoneIn(exchange([added("Audio", "audio"), added("Bass", "bass", true)])).empty).toEqual([]);
  });
});

describe("the note Claude is left at a cut-off", () => {
  const work: WorkDone = {
    steps: 40,
    written: [{ track: "Drums", bars: [{ start: 1, end: 40 }] }],
    empty: ["Bass", "Keys", "Pad"],
  };

  it("says it hit the limit before answering, what it wrote and what is still empty", () => {
    const note = cutOffNote(work);

    expect(note).toContain("stopped after 40 tool calls, the most one question can use, before you answered");
    expect(note).toContain('You wrote "Drums" bars 1 to 40, in a proposal');
    expect(note).toContain('These tracks you added have no notes yet: "Bass", "Keys", "Pad".');
  });

  it("tells it to carry on from there when asked, keeping what is done and adding to the open proposal", () => {
    const note = cutOffNote(work);

    expect(note).toContain("in a proposal the user had not yet accepted or rejected when you were stopped");
    expect(note).toContain("If the user asks you to carry on, continue from where you stopped: do not redo what is done");
    expect(note).toContain("If your proposal is still open then, pass extend true on write_notes and copy_bars so what you write joins it.");
  });

  it("says nothing of writing or empty tracks when there were none", () => {
    const note = cutOffNote({ steps: 40, written: [], empty: [] });

    expect(note).not.toContain("You wrote");
    expect(note).not.toContain("no notes yet");
  });
});
