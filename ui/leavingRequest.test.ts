import { describe, expect, it, vi } from "vitest";
import { askedToLeave, askedToQuit, cancelled, leavingRequest } from "./leavingRequest";

describe("what the unsaved prompt is for", () => {
  it("runs the request's own cancel step on Cancel, and does not go ahead", () => {
    const goAhead = vi.fn();
    const callOff = vi.fn();
    expect(cancelled(leavingRequest(goAhead, callOff))).toBeNull();
    expect(callOff).toHaveBeenCalledOnce();
    expect(goAhead).not.toHaveBeenCalled();
  });

  it("calls nothing off for a request with no cancel step, as New, Open and quit have", () => {
    const goAhead = vi.fn();
    expect(cancelled(leavingRequest(goAhead))).toBeNull();
    expect(goAhead).not.toHaveBeenCalled();
  });

  it("has nothing to call off when no prompt is up", () => {
    expect(cancelled(null)).toBeNull();
  });

  it("keeps the prompt already up when asked to leave again", () => {
    const first = leavingRequest(() => {});
    const second = leavingRequest(() => {});
    expect(askedToLeave(first, second)).toBe(first);
    expect(askedToLeave(null, second)).toBe(second);
  });

  it("lets a request to quit take over a prompt already up", () => {
    const first = leavingRequest(() => {});
    const quit = leavingRequest(() => {});
    expect(askedToQuit(first, quit)).toBe(quit);
    expect(askedToQuit(null, quit)).toBe(quit);
  });
});
