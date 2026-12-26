import { describe, expect, it } from "vitest";

import type { PluginNotRunning, PluginsTold } from "../bridge";
import { answered, askFailed, asking, NOTHING_HELD_YET, ofTheProjectShown, shownOf, told, type PluginsHeld } from "./pluginsOfTheProject";

const MISSING: PluginNotRunning = { of: { strip: "track", track: 2 }, effect: 0, slot: 12, state: "missing" };
const STARTING: PluginNotRunning = { of: { strip: "track", track: 2 }, effect: 1, state: "starting" };
const FOUND = [{ id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" }];

const viewOf = (project: number, notRunning: PluginNotRunning[] = []): PluginsTold => ({ scanning: false, found: FOUND, effects: [], notRunning, project });

const knownFor = (opened: number, view: PluginsTold): PluginsHeld => answered(asking(NOTHING_HELD_YET, 1, opened), 1, view);

describe("which plugins view the page shows", () => {
  it("greys nothing before the first view is in, while the found plugins are still being looked for", () => {
    expect(shownOf(NOTHING_HELD_YET, 0).notRunning).toEqual([]);
    expect(shownOf(asking(NOTHING_HELD_YET, 1, 0), 0).notRunning).toEqual([]);
  });

  it("shows the answer to its ask, then each view told of the same project", () => {
    const held = knownFor(0, viewOf(3, [MISSING]));
    expect(shownOf(held, 0).notRunning).toEqual([MISSING]);

    expect(shownOf(told(held, viewOf(3, [STARTING])), 0).notRunning).toEqual([STARTING]);
  });

  it("greys nothing of the project left in the very render that shows another project", () => {
    const held = knownFor(0, viewOf(3, [MISSING]));

    expect(shownOf(held, 1).notRunning).toEqual([]);
  });

  it("keeps the found plugins shown while it asks after another project", () => {
    const held = asking(knownFor(0, viewOf(3, [MISSING])), 2, 1);

    expect(shownOf(held, 1)).toEqual({ ...viewOf(3), notRunning: [] });
  });

  it("drops a view of the project left that arrives after the ask was answered", () => {
    const held = answered(asking(knownFor(0, viewOf(3, [MISSING])), 2, 1), 2, viewOf(4));

    expect(shownOf(told(held, viewOf(3, [MISSING])), 1).notRunning).toEqual([]);
  });

  it("drops a view of the project left that arrives while it asks", () => {
    const meanwhile = told(asking(knownFor(0, viewOf(3)), 2, 1), viewOf(3, [MISSING]));

    expect(shownOf(answered(meanwhile, 2, viewOf(4)), 1).notRunning).toEqual([]);
  });

  it("lets a view of the new project told while it asks win over the answer, as at launch", () => {
    const meanwhile = told(asking(knownFor(0, viewOf(3)), 2, 1), viewOf(4, [STARTING]));

    expect(shownOf(answered(meanwhile, 2, viewOf(4, [MISSING])), 1).notRunning).toEqual([STARTING]);
  });

  it("drops a view of a project the page has not opened yet, so the next one greys nothing on this one", () => {
    const held = told(knownFor(0, viewOf(3)), viewOf(4, [MISSING]));

    expect(shownOf(held, 0).notRunning).toEqual([]);
  });

  it("greys a plugin missing in the new project as soon as the answer names it", () => {
    const held = answered(asking(knownFor(0, viewOf(3)), 2, 1), 2, viewOf(4, [MISSING]));

    expect(shownOf(held, 1).notRunning).toEqual([MISSING]);
  });

  it("drops the answer to an ask overtaken by another", () => {
    const twice = asking(asking(knownFor(0, viewOf(3)), 2, 1), 3, 2);
    const late = answered(twice, 2, viewOf(4, [MISSING]));

    expect(shownOf(late, 2).notRunning).toEqual([]);
    expect(shownOf(answered(late, 3, viewOf(5, [STARTING])), 2).notRunning).toEqual([STARTING]);
  });

  it("when the ask fails, shows what was told meanwhile, or else the next view told", () => {
    const failing = asking(knownFor(0, viewOf(3)), 2, 1);

    expect(shownOf(askFailed(told(failing, viewOf(4, [MISSING])), 2), 1).notRunning).toEqual([MISSING]);
    const takingTheNext = askFailed(failing, 2);
    expect(shownOf(takingTheNext, 1).notRunning).toEqual([]);
    expect(shownOf(told(takingTheNext, viewOf(4, [STARTING])), 1).notRunning).toEqual([STARTING]);
  });
});

describe("which plugin-stopped notice the page shows", () => {
  const stoppedIn = (project: number) => ({ strip: "track" as const, track: 2, notice: "The plugin stopped.", project });

  it("shows one of the project it knows it shows", () => {
    const stopped = stoppedIn(3);

    expect(ofTheProjectShown(stopped, knownFor(0, viewOf(3)), 0)).toBe(stopped);
  });

  it("shows none of another project, earlier or later", () => {
    const held = knownFor(0, viewOf(3));

    expect(ofTheProjectShown(stoppedIn(2), held, 0)).toBeNull();
    expect(ofTheProjectShown(stoppedIn(4), held, 0)).toBeNull();
  });

  it("shows none in the very render that shows another project, nor while the page asks which it is", () => {
    const held = knownFor(0, viewOf(3));

    expect(ofTheProjectShown(stoppedIn(3), held, 1)).toBeNull();
    expect(ofTheProjectShown(stoppedIn(4), asking(held, 2, 1), 1)).toBeNull();
  });

  it("shows one told while the page asked once the answer names its project", () => {
    const held = answered(asking(knownFor(0, viewOf(3)), 2, 1), 2, viewOf(4));

    expect(ofTheProjectShown(stoppedIn(4), held, 1)).toEqual(stoppedIn(4));
  });

  it("shows nothing when none was told", () => {
    expect(ofTheProjectShown(null, knownFor(0, viewOf(3)), 0)).toBeNull();
  });
});
