import { describe, expect, it } from "vitest";

import { AUDIO, type ProjectView } from "./bridge";
import { ON_OTHERS_WORDS, OTHERS_HERE_WORDS, OVERRULED_NOTE } from "./notesBehindWords";
import { track } from "./testing/fakeBridge";
import { project } from "./testing/rollFixture";
import { ticksAsTheTrackHasIt, trackMenuAction, trackMenuLook, type TrackMenuChoice } from "./trackMenuBar";

const SYNTH = 1;
const BASS = 2;
const oneTrack: ProjectView = { ...project, tracks: [track(SYNTH, "Synth")], othersShown: true };
const twoTracks: ProjectView = {
  ...oneTrack,
  tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass", shownOnOthers: false, showsOthers: true })],
};

describe("the Track menu's look", () => {
  it("offers New Track's sounds as the add control does, Audio last", () => {
    const look = trackMenuLook(twoTracks, SYNTH);

    expect(look.sounds).toEqual([...twoTracks.sounds.map(({ id, name }) => ({ id, name })), { id: AUDIO, name: "Audio" }]);
  });

  it("greys out everything but New Track with no track selected", () => {
    const look = trackMenuLook(twoTracks, null);

    expect(look.sounds.length).toBeGreaterThan(1);
    expect([look.duplicate, look.delete, look.shownOnOthers.enabled, look.showsOthers.enabled]).toEqual([false, false, false, false]);
  });

  it("greys out everything but New Track before a project is open", () => {
    const look = trackMenuLook(null, null);

    expect(look.sounds).toEqual([{ id: AUDIO, name: "Audio" }]);
    expect([look.duplicate, look.delete, look.shownOnOthers.enabled, look.showsOthers.enabled]).toEqual([false, false, false, false]);
  });

  it("with one track, lets it be duplicated but not deleted, and greys out the note switches, as the right-click menu does", () => {
    const look = trackMenuLook(oneTrack, SYNTH);

    expect([look.duplicate, look.delete, look.shownOnOthers.enabled, look.showsOthers.enabled]).toEqual([true, false, false, false]);
  });

  it("with several tracks, lets the selected one be duplicated, deleted and switched", () => {
    const look = trackMenuLook(twoTracks, BASS);

    expect([look.duplicate, look.delete, look.shownOnOthers.enabled, look.showsOthers.enabled]).toEqual([true, true, true, true]);
  });

  it("ticks the note switches as the selected track has them, in the right-click menu's words", () => {
    expect(trackMenuLook(twoTracks, BASS)).toMatchObject({
      shownOnOthers: { words: ON_OTHERS_WORDS, ticked: false },
      showsOthers: { words: OTHERS_HERE_WORDS, ticked: true },
    });
    expect(trackMenuLook(twoTracks, SYNTH)).toMatchObject({ shownOnOthers: { ticked: true }, showsOthers: { ticked: true } });
  });

  it("says a switch has no effect while other tracks are not shown, still ticked as the track has it", () => {
    const look = trackMenuLook({ ...twoTracks, othersShown: false }, BASS);

    expect(look.shownOnOthers).toEqual({ words: `${ON_OTHERS_WORDS} (${OVERRULED_NOTE})`, ticked: false, enabled: true });
    expect(look.showsOthers).toEqual({ words: `${OTHERS_HERE_WORDS} (${OVERRULED_NOTE})`, ticked: true, enabled: true });
  });
});

describe("what a Track menu choice does", () => {
  it("adds a track of the sound chosen under New Track, whatever is selected", () => {
    expect(trackMenuAction({ type: "newTrack", sound: "bass" }, twoTracks, SYNTH)).toEqual({ type: "addTrack", sound: "bass" });
    expect(trackMenuAction({ type: "newTrack", sound: AUDIO }, twoTracks, null)).toEqual({ type: "addTrack", sound: AUDIO });
  });

  it("duplicates and deletes the selected track", () => {
    expect(trackMenuAction({ type: "duplicate" }, twoTracks, BASS)).toEqual({ type: "duplicateTrack", trackId: BASS });
    expect(trackMenuAction({ type: "delete" }, twoTracks, BASS)).toEqual({ type: "deleteTrack", trackId: BASS });
  });

  it("flips the selected track's note switches from how it has them", () => {
    expect(trackMenuAction({ type: "shownOnOthers" }, twoTracks, BASS)).toEqual({ type: "trackSetting", trackId: BASS, setting: { type: "shownOnOthers", on: true } });
    expect(trackMenuAction({ type: "showsOthers" }, twoTracks, BASS)).toEqual({ type: "trackSetting", trackId: BASS, setting: { type: "showsOthers", on: false } });
  });

  it("does nothing a greyed-out item would have done", () => {
    expect(trackMenuAction({ type: "duplicate" }, twoTracks, null)).toBeNull();
    expect(trackMenuAction({ type: "delete" }, oneTrack, SYNTH)).toBeNull();
    expect(trackMenuAction({ type: "shownOnOthers" }, oneTrack, SYNTH)).toBeNull();
    expect(trackMenuAction({ type: "showsOthers" }, null, null)).toBeNull();
    expect(trackMenuAction({ type: "duplicate" }, twoTracks, 99)).toBeNull();
  });
});

describe("which Track menu choices are ticked again as the track has them", () => {
  it.each<TrackMenuChoice>([{ type: "shownOnOthers" }, { type: "showsOthers" }])("ticks again after %j", (choice) => {
    expect(ticksAsTheTrackHasIt(choice)).toBe(true);
  });

  it.each<TrackMenuChoice>([{ type: "newTrack", sound: "synth" }, { type: "newBus" }, { type: "duplicate" }, { type: "delete" }])("leaves the ticks after %j", (choice) => {
    expect(ticksAsTheTrackHasIt(choice)).toBe(false);
  });
});
