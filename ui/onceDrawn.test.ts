import { describe, expect, it, vi } from "vitest";
import { onceDrawn, type Frames } from "./onceDrawn";

function handRunFrames() {
  let waiting: (() => void)[] = [];
  const frames: Frames = (then) => {
    waiting.push(then);
    return () => {
      waiting = waiting.filter((one) => one !== then);
    };
  };
  const drawFrame = () => {
    const due = waiting;
    waiting = [];
    due.forEach((then) => then());
  };
  return { frames, drawFrame };
}

describe("once the page has drawn", () => {
  it("waits for a frame to have been painted, not just for the next one to start", () => {
    const { frames, drawFrame } = handRunFrames();
    const then = vi.fn();
    onceDrawn(then, frames);
    expect(then).not.toHaveBeenCalled();
    drawFrame();
    expect(then).not.toHaveBeenCalled();
    drawFrame();
    expect(then).toHaveBeenCalledOnce();
    drawFrame();
    expect(then).toHaveBeenCalledOnce();
  });

  it("never calls back on a page that draws no frame", () => {
    const { frames } = handRunFrames();
    const then = vi.fn();
    onceDrawn(then, frames);
    expect(then).not.toHaveBeenCalled();
  });

  it("calls nothing back once cancelled, before or between the frames", () => {
    const { frames, drawFrame } = handRunFrames();
    const before = vi.fn();
    const between = vi.fn();
    onceDrawn(before, frames)();
    const cancelBetween = onceDrawn(between, frames);
    drawFrame();
    cancelBetween();
    drawFrame();
    drawFrame();
    expect(before).not.toHaveBeenCalled();
    expect(between).not.toHaveBeenCalled();
  });
});
