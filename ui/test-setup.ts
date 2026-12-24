import { beforeEach } from "vitest";

import { runOutEverySchedulerSliceAtOnce } from "./testing/busyScheduler";
import { failATestThatLeavesWindowListeners } from "./testing/listenersLeftBehind";

// jsdom has no canvas; return no context so drawing is skipped in tests
// instead of jsdom logging "not implemented" errors. Drawing is checked by eye.
HTMLCanvasElement.prototype.getContext = (() => null) as typeof HTMLCanvasElement.prototype.getContext;

Element.prototype.scrollIntoView = function jsdomScrollsNowhere() {};

beforeEach(runOutEverySchedulerSliceAtOnce);
failATestThatLeavesWindowListeners();
