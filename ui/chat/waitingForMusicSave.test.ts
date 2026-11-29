import { describe, expect, it } from "vitest";

import { whenToWriteWhatWaited } from "./waitingForMusicSave";

const MUSIC_SAVED = false;
const MUSIC_UNSAVED = true;

describe("when a conversation that waited for the music to be saved is written", () => {
  it("is now, once the music is saved and no write is under way", () => {
    expect(whenToWriteWhatWaited(MUSIC_SAVED, "waitingForMusicSave", 0)).toBe("now");
  });

  it("is once the write under way is answered, since its answer may say it still waits", () => {
    expect(whenToWriteWhatWaited(MUSIC_SAVED, "waitingForMusicSave", 1)).toBe("onceAnswered");
  });

  it("is not while the music is still unsaved", () => {
    expect(whenToWriteWhatWaited(MUSIC_UNSAVED, "waitingForMusicSave", 0)).toBe("notNow");
  });

  it("is not when the last answer was not waiting for the music", () => {
    for (const outcome of ["written", "waitingForFirstSave", null] as const) {
      expect(whenToWriteWhatWaited(MUSIC_SAVED, outcome, 0)).toBe("notNow");
    }
  });
});
