import { describe, expect, it } from "vitest";

import {
  aWriteEnds,
  aWriteIsAnswered,
  aWriteStarts,
  NO_WRITES_IN_FLIGHT,
  whatWaitedIsDue,
  type WritesInFlight,
} from "./writesInFlight";

function twoStarted(): WritesInFlight {
  const [oneStarted] = aWriteStarts(NO_WRITES_IN_FLIGHT);
  return aWriteStarts(oneStarted)[0];
}

const waitsForTheOpenWrites = (writes: WritesInFlight) => whatWaitedIsDue(writes, "onceAnswered")[0];

describe("a write starting", () => {
  it("is numbered after every write started before it, and is still open", () => {
    const [writes, thisWrite] = aWriteStarts(twoStarted());
    expect(thisWrite).toBe(3);
    expect(writes.stillOpen).toBe(3);
  });
});

describe("a write being answered", () => {
  it("is the latest answer when no write started after it has been answered", () => {
    const [writes, latest] = aWriteIsAnswered(twoStarted(), 1);
    expect(latest).toBe(true);
    expect(writes.latestAnswered).toBe(1);
  });

  it("is not the latest answer once a write started after it has been answered", () => {
    const [newerAnswered] = aWriteIsAnswered(twoStarted(), 2);
    const [writes, latest] = aWriteIsAnswered(newerAnswered, 1);
    expect(latest).toBe(false);
    expect(writes.latestAnswered).toBe(2);
  });

  it("leaves the answered write open until it ends, which a failed write does too", () => {
    const [writes] = aWriteIsAnswered(twoStarted(), 2);
    expect(writes.stillOpen).toBe(2);
    expect(aWriteEnds(writes)[0].stillOpen).toBe(1);
  });
});

describe("a write ending", () => {
  it("makes what waited for the music due once no write is left open", () => {
    const waiting = waitsForTheOpenWrites(twoStarted());
    const [oneLeft, dueAfterFirst] = aWriteEnds(waiting);
    expect(dueAfterFirst).toBe(false);
    const [noneLeft, dueAfterLast] = aWriteEnds(oneLeft);
    expect(dueAfterLast).toBe(true);
    expect(noneLeft.writeWhatWaitedOnceNoneOpen).toBe(false);
  });

  it("makes nothing due when nothing waited for the answers", () => {
    const [writes] = aWriteStarts(NO_WRITES_IN_FLIGHT);
    const [ended, due] = aWriteEnds(writes);
    expect(due).toBe(false);
    expect(ended.stillOpen).toBe(0);
  });

  it("makes what waited due once, not again at the next write's end", () => {
    const [started] = aWriteStarts(NO_WRITES_IN_FLIGHT);
    const [ended] = aWriteEnds(waitsForTheOpenWrites(started));
    const [startedAgain] = aWriteStarts(ended);
    expect(aWriteEnds(startedAgain)[1]).toBe(false);
  });
});

describe("what waited for the music", () => {
  it("is due now, and nothing is left to wait, when no write is open", () => {
    const [writes, due] = whatWaitedIsDue(NO_WRITES_IN_FLIGHT, "now");
    expect(due).toBe(true);
    expect(writes.writeWhatWaitedOnceNoneOpen).toBe(false);
  });

  it("is not due yet while writes are open, and waits for them to end", () => {
    const [writes, due] = whatWaitedIsDue(twoStarted(), "onceAnswered");
    expect(due).toBe(false);
    expect(writes.writeWhatWaitedOnceNoneOpen).toBe(true);
  });

  it("is not due, and does not wait, when it is not to be written", () => {
    const [writes, due] = whatWaitedIsDue(twoStarted(), "notNow");
    expect(due).toBe(false);
    expect(writes.writeWhatWaitedOnceNoneOpen).toBe(false);
  });
});
