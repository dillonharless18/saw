import { describe, expect, it } from "vitest";

import { clipOverBars, track } from "../testing/fakeBridge";
import { COPIED_IS_GONE, copyMade, duplicateAfter, PASTED_ON_ITSELF, pasteOf } from "./clipDuplicate";

const BAR = 3_840;
const verse = clipOverBars(1, "Verse", 1, 4, BAR);
const chorus = clipOverBars(2, "Chorus", 9, 4, BAR);

describe("a clip duplicated by hand", () => {
  it("is copied to start where the clip ends", () => {
    expect(duplicateAfter(verse)).toEqual({ type: "duplicateClip", clipId: 1, startTick: 4 * BAR });
  });

  it("is copied to start where the clip ends even when the clip reaches past the project, where it is drawn cut short", () => {
    const pastTheEnd = { ...chorus, endTick: 10 * BAR };

    expect(duplicateAfter(pastTheEnd).startTick).toBe(12 * BAR);
  });

  it("is copied to start where a looped clip's repeats end, so the copy loops too and the clip keeps its loop", () => {
    const looped = { ...verse, loopEndTick: 8 * BAR };

    expect(duplicateAfter(looped).startTick).toBe(8 * BAR);
  });
});

describe("the copy a duplicate made", () => {
  it("is the clip that was not there before, starting where the copy was put", () => {
    const copy = clipOverBars(7, "Verse", 5, 4, BAR);

    expect(copyMade([verse, chorus], [verse, copy, chorus], 4 * BAR)).toBe(copy);
  });

  it("is not a part a cut made elsewhere, nor a clip that was there before", () => {
    const partAfter = clipOverBars(8, "Chorus", 11, 2, BAR);

    expect(copyMade([verse, chorus], [verse, chorus, partAfter], 4 * BAR)).toBeUndefined();
    expect(copyMade([verse, chorus], [verse, chorus], 0)).toBeUndefined();
  });
});

describe("a clip pasted by hand", () => {
  const project = { ticksPerBar: BAR, tracks: [track(1, "Synth", { clips: [verse, chorus] }), track(5, "Lead", { clips: [] })] };

  it("is copied onto the track named, to start at the start of the playhead's bar", () => {
    expect(pasteOf(project, 2, 4 * BAR + BAR / 2, 5)).toEqual({ type: "duplicateClip", clipId: 2, startTick: 4 * BAR, toTrackId: 5 });
    expect(pasteOf(project, 2, 0, 5)).toEqual({ type: "duplicateClip", clipId: 2, startTick: 0, toTrackId: 5 });
  });

  it("is copied onto its own track at another bar, and onto its own first bar of another track", () => {
    expect(pasteOf(project, 2, 2 * BAR, 1)).toEqual({ type: "duplicateClip", clipId: 2, startTick: 2 * BAR, toTrackId: 1 });
    expect(pasteOf(project, 2, 8 * BAR, 5)).toEqual({ type: "duplicateClip", clipId: 2, startTick: 8 * BAR, toTrackId: 5 });
  });

  it("is refused where it would land on itself, which would only swap the clip for its copy", () => {
    expect(pasteOf(project, 2, 8 * BAR + 1, 1)).toEqual({ type: "refused", why: PASTED_ON_ITSELF });
  });

  it("is refused once the clip copied is gone", () => {
    expect(pasteOf(project, 9, 0, 1)).toEqual({ type: "refused", why: COPIED_IS_GONE });
  });
});
