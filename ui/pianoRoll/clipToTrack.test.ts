import { describe, expect, it } from "vitest";

import { AUDIO } from "../bridge";
import { clipOverBars, track } from "../testing/fakeBridge";
import { copiedToTrack, movedToTrack, noTrackToSendTo, tracksToSendTo } from "./clipToTrack";

const BAR = 3840;

describe("the tracks a clip can be moved or copied to", () => {
  it("are the other tracks that play notes, drum tracks among them, in the order they are listed", () => {
    const tracks = [track(1, "Synth"), track(2, "Vox", { sound: AUDIO }), track(3, "Drums", { sound: "drums" }), track(4, "Lead")];

    expect(tracksToSendTo(tracks, 1)).toEqual([
      { id: 3, name: "Drums" },
      { id: 4, name: "Lead" },
    ]);
  });

  it("are none when no other track plays notes", () => {
    expect(tracksToSendTo([track(1, "Synth"), track(2, "Vox", { sound: AUDIO })], 1)).toEqual([]);
  });

  it("are the other audio tracks alone for an audio track's clip", () => {
    const tracks = [track(1, "Vox", { sound: AUDIO }), track(2, "Synth"), track(3, "Drums", { sound: "drums" }), track(4, "Backing", { sound: AUDIO })];

    expect(tracksToSendTo(tracks, 1)).toEqual([{ id: 4, name: "Backing" }]);
  });

  it("are the tracks that play notes when the track the clip is on is not known", () => {
    expect(tracksToSendTo([track(1, "Synth"), track(2, "Vox", { sound: AUDIO })], null)).toEqual([{ id: 1, name: "Synth" }]);
  });

  it("say why there are none in words for the clip's kind", () => {
    expect(noTrackToSendTo({ kind: "audio" })).toBe("No other audio track.");
    expect(noTrackToSendTo({ kind: "missingAudio" })).toBe("No other audio track.");
    expect(noTrackToSendTo({ kind: "midi" })).toBe("No other track plays notes.");
  });
});

describe("a clip moved to another track", () => {
  it("keeps its start and names the track it moves to", () => {
    expect(movedToTrack(clipOverBars(7, "Fill", 5, 2, BAR), 4)).toEqual({ type: "moveClip", clipId: 7, startTick: 4 * BAR, toTrackId: 4 });
  });
});

describe("a clip copied to another track", () => {
  it("is a duplicate at the clip's own start on the track chosen", () => {
    expect(copiedToTrack(clipOverBars(7, "Fill", 5, 2, BAR), 4)).toEqual({ type: "duplicateClip", clipId: 7, startTick: 4 * BAR, toTrackId: 4 });
  });
});
