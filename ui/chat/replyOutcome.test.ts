import { describe, expect, it } from "vitest";

import { ModelError } from "../model/provider";
import {
  CUT_OFF_NOTICE,
  EMPTY_REPLY,
  failureSaid,
  GAVE_UP_NOTICE,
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

  it("says Claude declined, or kept reading without answering", () => {
    expect(outcomeSaid({ status: "refused" }, "")).toEqual([{ from: "notice", text: REFUSED_NOTICE }]);
    expect(outcomeSaid({ status: "gaveUp" }, "")).toEqual([{ from: "notice", text: GAVE_UP_NOTICE }]);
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
