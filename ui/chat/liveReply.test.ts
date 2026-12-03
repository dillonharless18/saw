import { describe, expect, it } from "vitest";

import type { ToolCall } from "../model/provider";
import { NOTHING_YET, pendingAfter, THINKING } from "./liveReply";

const writes: ToolCall = { id: "w1", name: "write_notes", input: { track: "Drums", start_bar: 9, end_bar: 16 } };

describe("what the status line says while Claude works", () => {
  it("says Claude is thinking before anything has come back", () => {
    expect(NOTHING_YET.status).toBe(THINKING);
  });

  it("says what a tool step does while it runs", () => {
    expect(pendingAfter(NOTHING_YET, { type: "tool", call: writes }).status).toBe("Writing Drums, bars 9 to 16…");
  });

  it("says Claude is thinking again once a round's steps have run", () => {
    const working = pendingAfter(NOTHING_YET, { type: "tool", call: writes });
    expect(pendingAfter(working, { type: "thinking" }).status).toBe(THINKING);
  });

  it("keeps the status while text streams, and keeps the text through a step", () => {
    const writing = pendingAfter(NOTHING_YET, { type: "text", delta: "On it." });
    expect(writing).toEqual({ text: "On it.", status: THINKING, steps: [] });
    expect(pendingAfter(writing, { type: "tool", call: writes })).toMatchObject({ text: "On it.", status: "Writing Drums, bars 9 to 16…" });
  });

  it("starts over, thinking, when the turn starts over", () => {
    const working = pendingAfter({ ...NOTHING_YET, text: "Abandoned" }, { type: "tool", call: writes });
    expect(pendingAfter(working, { type: "restart" })).toMatchObject({ text: "", status: THINKING });
  });
});

describe("the steps a reply keeps while Claude works", () => {
  const reads: ToolCall = { id: "r1", name: "read_region", input: { start_bar: 1, end_bar: 4 } };

  it("has none before anything has run", () => {
    expect(NOTHING_YET.steps).toEqual([]);
  });

  it("adds each step as it runs, in the words of what was done", () => {
    const one = pendingAfter(NOTHING_YET, { type: "tool", call: reads });
    const two = pendingAfter(pendingAfter(one, { type: "thinking" }), { type: "tool", call: writes });
    expect(one.steps).toEqual(["Read bars 1 to 4"]);
    expect(two.steps).toEqual(["Read bars 1 to 4", "Wrote Drums, bars 9 to 16"]);
  });

  it("keeps the steps through text and a restart, since they ran", () => {
    const ran = pendingAfter(NOTHING_YET, { type: "tool", call: reads });
    const restarted = pendingAfter(pendingAfter(ran, { type: "text", delta: "Hm" }), { type: "restart" });
    expect(restarted).toEqual({ text: "", status: THINKING, steps: ["Read bars 1 to 4"] });
  });
});

describe("a step whose call was refused", () => {
  const reads: ToolCall = { id: "r1", name: "read_region", input: { start_bar: 1, end_bar: 4 } };
  const working = pendingAfter(pendingAfter(NOTHING_YET, { type: "tool", call: reads }), { type: "tool", call: writes });

  it("reads as not done once the call is refused, leaving the steps before it", () => {
    expect(pendingAfter(working, { type: "toolEnded", call: writes, outcome: "refused" }).steps).toEqual([
      "Read bars 1 to 4",
      "Couldn't write Drums, bars 9 to 16",
    ]);
  });

  it("reads as done when the call went through", () => {
    expect(pendingAfter(working, { type: "toolEnded", call: writes, outcome: "done" }).steps).toEqual([
      "Read bars 1 to 4",
      "Wrote Drums, bars 9 to 16",
    ]);
  });

  it("rewords the step its own call added, even when another step came after it", () => {
    const later = pendingAfter(working, { type: "tool", call: reads });
    expect(pendingAfter(later, { type: "toolEnded", call: writes, outcome: "refused" }).steps).toEqual([
      "Read bars 1 to 4",
      "Couldn't write Drums, bars 9 to 16",
      "Read bars 1 to 4",
    ]);
  });

  it("rewords the step after a restart, which keeps the steps", () => {
    const restarted = pendingAfter(working, { type: "restart" });
    expect(pendingAfter(restarted, { type: "toolEnded", call: writes, outcome: "refused" }).steps).toEqual([
      "Read bars 1 to 4",
      "Couldn't write Drums, bars 9 to 16",
    ]);
  });

  it("leaves the steps as they were for a call that added none", () => {
    expect(pendingAfter(NOTHING_YET, { type: "toolEnded", call: writes, outcome: "refused" }).steps).toEqual([]);
  });

  it("leaves the status line as it was", () => {
    expect(pendingAfter(working, { type: "toolEnded", call: writes, outcome: "refused" }).status).toBe("Writing Drums, bars 9 to 16…");
  });
});
