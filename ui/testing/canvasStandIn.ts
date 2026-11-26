// The test setup gives canvases no drawing context, so nothing is drawn in
// tests. Where a test needs to know that something was drawn, this stands in
// for the context and tells the test of every call made on it.

import { afterEach, beforeEach } from "vitest";

/**
 * In this `describe`, give every canvas a stand-in drawing context that
 * calls `onCall` with the name of each method the roll calls on it
 * ("fillRect", "clearRect", ...) and the arguments it was called with.
 * Call at the top of the `describe`.
 */
export function useCanvasStandIn(onCall: (method: string, args: unknown[]) => void) {
  let original: typeof HTMLCanvasElement.prototype.getContext;
  beforeEach(() => {
    original = HTMLCanvasElement.prototype.getContext;
    const context = new Proxy(
      {},
      {
        get: (_target, name) => (...args: unknown[]) => onCall(String(name), args),
        set: () => true,
      },
    );
    HTMLCanvasElement.prototype.getContext = (() => context) as unknown as typeof original;
  });
  afterEach(() => {
    HTMLCanvasElement.prototype.getContext = original;
  });
}
