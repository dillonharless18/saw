import { describe, expect, it, vi } from "vitest";
import { askedToLeave, leavingRequest } from "./leavingRequest";

describe("what the unsaved prompt is for", () => {
  it("keeps its own cancel step apart from going ahead", () => {
    const goAhead = vi.fn();
    const callOff = vi.fn();
    leavingRequest(goAhead, callOff).callOff();
    expect(callOff).toHaveBeenCalledOnce();
    expect(goAhead).not.toHaveBeenCalled();
  });

  it("calls nothing off for a request with no cancel step, as New, Open and quit have", () => {
    const goAhead = vi.fn();
    leavingRequest(goAhead).callOff();
    expect(goAhead).not.toHaveBeenCalled();
  });

  it("keeps the prompt already up when asked to leave again", () => {
    const first = leavingRequest(() => {});
    const second = leavingRequest(() => {});
    expect(askedToLeave(first, second)).toBe(first);
    expect(askedToLeave(null, second)).toBe(second);
  });
});
