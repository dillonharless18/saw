import { describe, expect, it } from "vitest";

import type { TrackMenuChoice } from "../trackMenuBar";
import { ticksAsTheTrackHasIt } from "./useTrackMenus";

describe("which Track menu choices are ticked again as the track has them", () => {
  it.each<TrackMenuChoice>([{ type: "shownOnOthers" }, { type: "showsOthers" }])("ticks again after %j", (choice) => {
    expect(ticksAsTheTrackHasIt(choice)).toBe(true);
  });

  it.each<TrackMenuChoice>([{ type: "newTrack", sound: "synth" }, { type: "newBus" }, { type: "duplicate" }, { type: "delete" }])("leaves the ticks after %j", (choice) => {
    expect(ticksAsTheTrackHasIt(choice)).toBe(false);
  });
});
