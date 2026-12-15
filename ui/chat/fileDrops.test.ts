import { afterEach, describe, expect, it } from "vitest";

import { keepDroppedFilesFromOpening } from "./fileDrops";

let stop = () => {};
afterEach(() => stop());

function dropped(types: string[]) {
  const event = new Event("drop", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "dataTransfer", { value: { types } });
  document.body.dispatchEvent(event);
  return event;
}

describe("a file dropped outside the question box", () => {
  it("does not open in the window in place of the app", () => {
    stop = keepDroppedFilesFromOpening(window);

    expect(dropped(["Files"]).defaultPrevented).toBe(true);
  });

  it("leaves drags that carry no files alone", () => {
    stop = keepDroppedFilesFromOpening(window);

    expect(dropped(["text/plain"]).defaultPrevented).toBe(false);
  });
});
