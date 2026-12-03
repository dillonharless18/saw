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
    expect(writing).toEqual({ text: "On it.", status: THINKING });
    expect(pendingAfter(writing, { type: "tool", call: writes })).toEqual({ text: "On it.", status: "Writing Drums, bars 9 to 16…" });
  });

  it("starts over, thinking, when the turn starts over", () => {
    const working = pendingAfter({ text: "Abandoned", status: THINKING }, { type: "tool", call: writes });
    expect(pendingAfter(working, { type: "restart" })).toEqual(NOTHING_YET);
  });
});
