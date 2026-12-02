import { describe, expect, it } from "vitest";

import { ModelError } from "../model/provider";
import {
  CUT_OFF_NOTICE,
  EMPTY_REPLY,
  failureSaid,
  cutOffNotice,
  outcomeSaid,
  REFUSED_NOTICE,
  STOPPED_NOTICE,
} from "./replyOutcome";

describe("what the panel says when a reply ends", () => {
  it("says the reply", () => {
    expect(outcomeSaid({ status: "answered", text: "Two notes." }, "")).toEqual([{ from: "claude", text: "Two notes." }]);
  });

  it("says an empty reply was empty", () => {
    expect(outcomeSaid({ status: "answered", text: "" }, "")).toEqual([{ from: "claude", text: EMPTY_REPLY }]);
  });

  it("keeps what was on screen of a stopped reply, text from before a tool call included, then says it was stopped", () => {
    expect(outcomeSaid({ status: "stopped", text: "a fif" }, "Two notes, a fif")).toEqual([
      { from: "claude", text: "Two notes, a fif" },
      { from: "notice", text: STOPPED_NOTICE },
    ]);
  });

  it("says only that a reply was stopped when nothing of it was on screen", () => {
    expect(outcomeSaid({ status: "stopped", text: "" }, "")).toEqual([{ from: "notice", text: STOPPED_NOTICE }]);
  });

  it("keeps what arrived of a cut-off reply, then says it was cut off", () => {
    expect(outcomeSaid({ status: "truncated", text: "Bars 1 to" }, "")).toEqual([
      { from: "claude", text: "Bars 1 to" },
      { from: "notice", text: CUT_OFF_NOTICE },
    ]);
    expect(outcomeSaid({ status: "truncated", text: "" }, "")).toEqual([{ from: "notice", text: CUT_OFF_NOTICE }]);
  });

  it("says Claude declined", () => {
    expect(outcomeSaid({ status: "refused" }, "")).toEqual([{ from: "notice", text: REFUSED_NOTICE }]);
  });

  it("says what Claude did before it was stopped at the cap, and offers to carry on", () => {
    const work = { steps: 40, written: [{ track: "Drums", bars: [{ start: 1, end: 40 }] }], empty: ["Bass", "Keys", "Pad"] };

    expect(outcomeSaid({ status: "gaveUp", work }, "")).toEqual([{ from: "notice", text: cutOffNotice(work), offersCarryOn: true }]);
  });
});

describe("the notice at the cap", () => {
  it("names the tracks and bars written and the tracks left empty", () => {
    expect(
      cutOffNotice({ steps: 40, written: [{ track: "Drums", bars: [{ start: 1, end: 40 }] }], empty: ["Bass", "Keys", "Pad"] }),
    ).toBe("Claude stopped after 40 steps. It wrote Drums, bars 1 to 40. Bass, Keys and Pad are still empty.");
  });

  it("lists several tracks written, each with its bars, and one empty track", () => {
    const written = [
      { track: "Drums", bars: [{ start: 1, end: 8 }, { start: 17, end: 24 }] },
      { track: "Bass", bars: [{ start: 3, end: 3 }] },
    ];

    expect(cutOffNotice({ steps: 43, written, empty: ["Pad"] })).toBe(
      "Claude stopped after 43 steps. It wrote Drums, bars 1 to 8 and 17 to 24; Bass, bar 3. Pad is still empty.",
    );
  });

  it("says only that it stopped when it wrote nothing and left nothing empty", () => {
    expect(cutOffNotice({ steps: 40, written: [], empty: [] })).toBe("Claude stopped after 40 steps, before it finished.");
  });
});

describe("what the panel says when asking fails", () => {
  it("gives the model's own words, and asks for another key only when the key was rejected, since asking again cannot fix that", () => {
    expect(failureSaid(new ModelError("network", "Could not reach Anthropic."))).toEqual({
      notice: "Could not reach Anthropic.",
      askForAnotherKey: false,
    });
    expect(failureSaid(new ModelError("auth", "Anthropic rejected the API key."))).toEqual({
      notice: "Anthropic rejected the API key.",
      askForAnotherKey: true,
    });
  });

  it("says something went wrong when it is not the model that failed", () => {
    expect(failureSaid(new Error("the disk is full"))).toEqual({
      notice: "Something went wrong: the disk is full",
      askForAnotherKey: false,
    });
  });
});
