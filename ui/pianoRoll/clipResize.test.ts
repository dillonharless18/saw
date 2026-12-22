import { describe, expect, it } from "vitest";

import { clipOverBars } from "../testing/fakeBridge";
import { DRAG_START_PX } from "./pointerDrag";
import { clipsWhileResizing, resizeDrop, resizedEnd, resizedStart } from "./clipResize";

const BAR = 3_840;
const BEAT = BAR / 4;
const LENGTH = 16 * BAR;
const PX_PER_BAR = 50;
const fittedView = { startTick: 0, endTick: LENGTH, width: 16 * PX_PER_BAR };

const verse = clipOverBars(1, "Verse", 1, 4, BAR);
const chorus = clipOverBars(2, "Chorus", 9, 4, BAR);
const pastTheEnd = { ...clipOverBars(4, "Outro", 15, 4, BAR), endTick: LENGTH };
const offTheBarLine = { ...clipOverBars(3, "Pickup", 9, 1, BAR), startTick: 8 * BAR + BEAT, endTick: 9 * BAR + BEAT };

const FRAMES_A_TICK = 25;
const BAR_THE_TAKES_FILE_ENDS_IN = 11;
const takeFile = { fileKey: 1, rate: 48_000, sourceStartFrame: 500, endFrame: 500 + 5.5 * BAR * FRAMES_A_TICK, framesATick: FRAMES_A_TICK };
const take = { ...clipOverBars(5, "Take", 7, 2, BAR), kind: "audio" as const, offsetTicks: BAR, waveform: { ...takeFile, firstFrame: 500 + BAR * FRAMES_A_TICK }, audioReachTick: BAR_THE_TAKES_FILE_ENDS_IN * BAR };

const shortTakeOffTheBarLine = { ...take, startTick: 8 * BAR + BEAT, lengthTicks: 3 * BEAT, endTick: 9 * BAR, offsetTicks: 0 };
const takePastTheEnd = { ...take, startTick: LENGTH + BEAT, lengthTicks: BAR, endTick: LENGTH, offsetTicks: 0 };

const withinTwoBeats = { ...chorus, startTick: 8 * BAR + BEAT, lengthTicks: 2 * BEAT, endTick: 8 * BAR + 3 * BEAT };

const endAfter = (clip: typeof verse, travelPx: number) => resizedEnd(clip, travelPx, fittedView, BAR, LENGTH);
const startAfter = (clip: typeof verse, travelPx: number) => resizedStart(clip, travelPx, fittedView, BAR);

describe("where a dragged clip end lands", () => {
  it("snaps to the nearest bar line, later or earlier", () => {
    expect(endAfter(verse, 1.6 * PX_PER_BAR)).toBe(6 * BAR);
    expect(endAfter(verse, -1.4 * PX_PER_BAR)).toBe(3 * BAR);
    expect(endAfter(verse, 0.3 * PX_PER_BAR)).toBe(4 * BAR);
  });

  it("keeps at least the clip's first bar", () => {
    expect(endAfter(verse, -10 * PX_PER_BAR)).toBe(BAR);
    expect(endAfter(offTheBarLine, -3 * PX_PER_BAR)).toBe(9 * BAR);
  });

  it("stops at the project's end", () => {
    expect(endAfter(chorus, 20 * PX_PER_BAR)).toBe(LENGTH);
  });

  it("starts from the end drawn, cut at the project's end, for a clip that reaches past it", () => {
    expect(endAfter(pastTheEnd, 2 * PX_PER_BAR)).toBe(LENGTH);
    expect(endAfter(pastTheEnd, -PX_PER_BAR)).toBe(15 * BAR);
  });

  it("snaps an off-bar end to a bar line", () => {
    expect(endAfter(offTheBarLine, 0.4 * PX_PER_BAR)).toBe(10 * BAR);
  });

  it("leaves an off-bar end where it is until it is dragged as far as a drag starts", () => {
    expect(endAfter(offTheBarLine, 0)).toBe(offTheBarLine.endTick);
    expect(endAfter({ ...shortTakeOffTheBarLine, endTick: 9 * BAR + BEAT, lengthTicks: 4 * BEAT }, 0)).toBe(9 * BAR + BEAT);
    expect(endAfter(withinTwoBeats, 0)).toBe(withinTwoBeats.endTick);
    expect(endAfter(offTheBarLine, DRAG_START_PX - 1)).toBe(offTheBarLine.endTick);
    expect(endAfter(offTheBarLine, DRAG_START_PX)).toBe(9 * BAR);
  });

  it("stops an audio clip at the bar its file ends in", () => {
    expect(endAfter(take, 10 * PX_PER_BAR)).toBe(BAR_THE_TAKES_FILE_ENDS_IN * BAR);
  });

  it("stops an audio clip whose file is missing at the bar its file ended in, as the core does", () => {
    const lost = { ...clipOverBars(6, "Lost", 7, 2, BAR), kind: "missingAudio" as const, offsetTicks: BAR, audioReachTick: 11 * BAR };
    expect(endAfter(lost, 10 * PX_PER_BAR)).toBe(11 * BAR);
  });

  it("lets a clip of notes, which has no audio to reach, end anywhere up to the project's end", () => {
    expect(endAfter({ ...verse, audioReachTick: null }, 20 * PX_PER_BAR)).toBe(LENGTH);
  });

  it("lets an audio clip already past the end of its file be shortened, and taken back as far as it reached", () => {
    const pastItsFile = { ...take, lengthTicks: 9 * BAR, endTick: 15 * BAR };
    expect(endAfter(pastItsFile, -PX_PER_BAR)).toBe(14 * BAR);
    expect(endAfter(pastItsFile, PX_PER_BAR)).toBe(15 * BAR);
  });
});

describe("where a dragged clip start lands", () => {
  it("snaps to the nearest bar line, later or earlier", () => {
    expect(startAfter(chorus, 1.6 * PX_PER_BAR)).toBe(10 * BAR);
    expect(startAfter(chorus, -1.4 * PX_PER_BAR)).toBe(7 * BAR);
    expect(startAfter(chorus, 0.3 * PX_PER_BAR)).toBe(8 * BAR);
  });

  it("keeps at least the clip's last bar", () => {
    expect(startAfter(chorus, 10 * PX_PER_BAR)).toBe(11 * BAR);
    expect(startAfter(offTheBarLine, 3 * PX_PER_BAR)).toBe(9 * BAR);
  });

  it("stops at the project's start", () => {
    expect(startAfter(chorus, -20 * PX_PER_BAR)).toBe(0);
  });

  it("snaps an off-bar start to a bar line", () => {
    expect(startAfter(offTheBarLine, -0.4 * PX_PER_BAR)).toBe(8 * BAR);
  });

  it("leaves an off-bar start where it is until it is dragged as far as a drag starts", () => {
    expect(startAfter(offTheBarLine, 0)).toBe(offTheBarLine.startTick);
    expect(startAfter({ ...take, startTick: 6 * BAR + BEAT }, 0)).toBe(6 * BAR + BEAT);
    expect(startAfter(withinTwoBeats, 0)).toBe(withinTwoBeats.startTick);
    expect(startAfter(offTheBarLine, 1 - DRAG_START_PX)).toBe(offTheBarLine.startTick);
    expect(startAfter(offTheBarLine, -DRAG_START_PX)).toBe(8 * BAR);
  });

  it("stops an audio clip where its audio starts", () => {
    expect(startAfter(take, -4 * PX_PER_BAR)).toBe(5 * BAR);
  });

  it("stops an audio clip whose file is missing where its audio starts, as the core does", () => {
    const lost = { ...clipOverBars(6, "Lost", 7, 2, BAR), kind: "missingAudio" as const, offsetTicks: 2 * BAR };
    expect(startAfter(lost, -6 * PX_PER_BAR)).toBe(4 * BAR);
  });

  it("stops an audio clip whose audio starts off a bar line exactly where its audio starts", () => {
    const pickup = { ...take, startTick: 6 * BAR + BEAT, offsetTicks: BAR };
    expect(startAfter(pickup, -4 * PX_PER_BAR)).toBe(5 * BAR + BEAT);
  });

  it("keeps the start of a short audio clip off a bar line where it is, as it has no bar line to go to", () => {
    expect(startAfter(shortTakeOffTheBarLine, 0)).toBe(shortTakeOffTheBarLine.startTick);
    expect(startAfter(shortTakeOffTheBarLine, -2 * PX_PER_BAR)).toBe(shortTakeOffTheBarLine.startTick);
    expect(startAfter(shortTakeOffTheBarLine, 2 * PX_PER_BAR)).toBe(shortTakeOffTheBarLine.startTick);
  });

  it("keeps the start of an audio clip past the project's end where it is", () => {
    expect(startAfter(takePastTheEnd, 0)).toBe(takePastTheEnd.startTick);
    expect(startAfter(takePastTheEnd, -PX_PER_BAR)).toBe(takePastTheEnd.startTick);
  });

  it("lets a short clip of notes off a bar line reach back to the bar line before it", () => {
    const blip = { ...chorus, startTick: 8 * BAR + BEAT, lengthTicks: 3 * BEAT, endTick: 9 * BAR };
    expect(startAfter(blip, -0.4 * PX_PER_BAR)).toBe(8 * BAR);
  });

  it("lets a clip of notes trimmed at its start reach back past where it was trimmed", () => {
    expect(startAfter({ ...chorus, offsetTicks: BAR }, -20 * PX_PER_BAR)).toBe(0);
  });
});

describe("what letting go of a clip end sends", () => {
  it("is nothing for an off-bar end that was not dragged", () => {
    expect(resizeDrop(offTheBarLine, { startTick: offTheBarLine.startTick, endTick: endAfter(offTheBarLine, 0) })).toBeNull();
  });

  it("is one resize to the new end", () => {
    expect(resizeDrop(verse, { startTick: 0, endTick: 6 * BAR })).toEqual({ type: "resizeClip", clipId: verse.id, startTick: 0, endTick: 6 * BAR });
  });

  it("is nothing where the clip already ends", () => {
    expect(resizeDrop(verse, { startTick: 0, endTick: 4 * BAR })).toBeNull();
  });

  it("is nothing at the project's end for a clip that reaches past it, so its notes there are not hidden", () => {
    expect(resizeDrop(pastTheEnd, { startTick: 14 * BAR, endTick: LENGTH })).toBeNull();
    expect(resizeDrop(pastTheEnd, { startTick: 14 * BAR, endTick: 15 * BAR })).toEqual({
      type: "resizeClip",
      clipId: pastTheEnd.id,
      startTick: 14 * BAR,
      endTick: 15 * BAR,
    });
  });
});

describe("what letting go of a clip start sends", () => {
  it("is one resize with only the start changed", () => {
    expect(resizeDrop(chorus, { startTick: 10 * BAR, endTick: 12 * BAR })).toEqual({
      type: "resizeClip",
      clipId: chorus.id,
      startTick: 10 * BAR,
      endTick: 12 * BAR,
    });
  });

  it("is nothing where the clip already starts", () => {
    expect(resizeDrop(chorus, { startTick: 8 * BAR, endTick: 12 * BAR })).toBeNull();
  });

  it("is nothing for an off-bar start that was not dragged", () => {
    expect(resizeDrop(offTheBarLine, { startTick: startAfter(offTheBarLine, 0), endTick: offTheBarLine.endTick })).toBeNull();
  });

  it("is nothing for a press on the start of an audio clip that has no bar line to go to", () => {
    for (const clip of [shortTakeOffTheBarLine, takePastTheEnd]) {
      expect(resizeDrop(clip, { startTick: startAfter(clip, 0), endTick: clip.endTick })).toBeNull();
    }
  });

  it("keeps the full end of a clip that reaches past the project's end, so its notes there are not hidden", () => {
    expect(resizeDrop(pastTheEnd, { startTick: 15 * BAR, endTick: LENGTH })).toEqual({
      type: "resizeClip",
      clipId: pastTheEnd.id,
      startTick: 15 * BAR,
      endTick: 18 * BAR,
    });
  });
});

describe("the clips drawn while an edge is dragged", () => {
  it("draws the dragged clip to its new end and the others as they are", () => {
    expect(clipsWhileResizing([verse, chorus], { clipId: verse.id, startTick: 0, endTick: 2 * BAR })).toEqual([
      { ...verse, lengthTicks: 2 * BAR, endTick: 2 * BAR },
      chorus,
    ]);
  });

  it("draws the dragged clip from its new start", () => {
    expect(clipsWhileResizing([verse, chorus], { clipId: chorus.id, startTick: 6 * BAR, endTick: 12 * BAR })).toEqual([
      verse,
      { ...chorus, startTick: 6 * BAR, lengthTicks: 6 * BAR, endTick: 12 * BAR },
    ]);
  });

  it("keeps an audio clip's waveform where its audio plays while its start is dragged", () => {
    const vox = { ...verse, kind: "audio" as const, waveform: { fileKey: 1, rate: 48_000, sourceStartFrame: 500, firstFrame: 1_000, endFrame: 500_000, framesATick: 25 } };

    const [dragged] = clipsWhileResizing([vox], { clipId: vox.id, startTick: vox.startTick + BAR, endTick: vox.endTick });

    expect(dragged.waveform).toEqual({ ...vox.waveform, firstFrame: 1_000 + 25 * BAR });
  });

  it("leaves an audio clip's fades undrawn while an edge is dragged, until the engine says where its sound stops", () => {
    const vox = { ...verse, kind: "audio" as const, fades: { inFrames: 48_000, outFrames: 48_000, rate: 48_000, roomFrames: 96_000, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: 2 * BAR } };
    expect(clipsWhileResizing([vox], { clipId: vox.id, startTick: vox.startTick, endTick: vox.endTick + BAR })[0].fades).toBeNull();
  });

  it("starts an audio clip dragged earlier than its audio begins from the beginning of its audio, as it plays after the drop", () => {
    const vox = { ...chorus, kind: "audio" as const, waveform: { fileKey: 1, rate: 48_000, sourceStartFrame: 500, firstFrame: 1_000, endFrame: 500_000, framesATick: 25 } };

    const [, dragged] = clipsWhileResizing([verse, vox], { clipId: vox.id, startTick: vox.startTick - BAR, endTick: vox.endTick });

    expect(dragged.waveform?.firstFrame).toBe(500);
  });

  it("draws the clips as they are with no drag", () => {
    const clips = [verse, chorus];
    expect(clipsWhileResizing(clips, null)).toBe(clips);
  });
});
