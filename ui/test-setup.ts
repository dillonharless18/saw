import { configure } from "@testing-library/react";
import { beforeEach, vi } from "vitest";

import { A_BUSY_MACHINE_CATCHES_UP_MS, A_TEST_OUTLASTS_ITS_WAITS_MS } from "./testing/busyMachine";
import { runOutEverySchedulerSliceAtOnce } from "./testing/busyScheduler";
import { failATestThatLeavesWindowListeners } from "./testing/listenersLeftBehind";

// jsdom has no canvas; return no context so drawing is skipped in tests
// instead of jsdom logging "not implemented" errors. Drawing is checked by eye.
HTMLCanvasElement.prototype.getContext = (() => null) as typeof HTMLCanvasElement.prototype.getContext;

Element.prototype.scrollIntoView = function jsdomScrollsNowhere() {};

beforeEach(runOutEverySchedulerSliceAtOnce);
failATestThatLeavesWindowListeners();

configure({ asyncUtilTimeout: A_BUSY_MACHINE_CATCHES_UP_MS });
vi.setConfig({ testTimeout: A_TEST_OUTLASTS_ITS_WAITS_MS });
