import { describe, expect, it } from "vitest";

import { afterSavingToLeave } from "./leavingAfterSave";

const MUSIC_SAVED = false;
const MUSIC_EDITED_SINCE = true;

describe("whether the unsaved prompt goes ahead after its save", () => {
  it("goes ahead when the music stayed saved and the conversation has nothing waiting on it", () => {
    for (const conversation of ["written", "waitingForFirstSave", "onceLoaded", "notNow"] as const) {
      expect(afterSavingToLeave(MUSIC_SAVED, conversation)).toBe("goAhead");
    }
  });

  it("finds something changed when the conversation waits for music edited since", () => {
    expect(afterSavingToLeave(MUSIC_SAVED, "waitingForMusicSave")).toBe("somethingChanged");
  });

  it("finds something changed when the music was edited while it was being saved", () => {
    expect(afterSavingToLeave(MUSIC_EDITED_SINCE, "written")).toBe("somethingChanged");
  });

  it("says why when the conversation could not be written", () => {
    expect(afterSavingToLeave(MUSIC_EDITED_SINCE, { failed: "the disk is full" })).toEqual({ failed: "the disk is full" });
  });
});
