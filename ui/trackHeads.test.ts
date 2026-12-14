import { describe, expect, it } from "vitest";

import { TRACK_HEADS_ALL_SHOWN, trackHeadsAfter, trackHeadsAskedInWords } from "./trackHeads";

const NOTHING_ASKED = { pan: null, send: null, notesBehind: null };

describe("track heads", () => {
  it("changes only the parts asked for", () => {
    expect(trackHeadsAfter(TRACK_HEADS_ALL_SHOWN, { ...NOTHING_ASKED, send: false })).toEqual({ pan: true, send: false, notesBehind: true });
    expect(trackHeadsAfter({ pan: false, send: false, notesBehind: false }, { ...NOTHING_ASKED, pan: true })).toEqual({ pan: true, send: false, notesBehind: false });
    expect(trackHeadsAfter(TRACK_HEADS_ALL_SHOWN, NOTHING_ASKED)).toEqual(TRACK_HEADS_ALL_SHOWN);
  });

  it("tells Claude which parts each head shows and hides", () => {
    expect(trackHeadsAskedInWords(NOTHING_ASKED)).toBeNull();
    expect(trackHeadsAskedInWords({ ...NOTHING_ASKED, pan: false })).toBe("Each track head hides its pan knob, kept for SAW as a whole and not an undo step");
    expect(trackHeadsAskedInWords({ pan: false, send: false, notesBehind: true })).toBe(
      "Each track head shows its notes-behind switches and hides its pan knob and reverb send knob, kept for SAW as a whole and not an undo step",
    );
    expect(trackHeadsAskedInWords({ pan: true, send: true, notesBehind: true })).toBe(
      "Each track head shows its pan knob, reverb send knob and notes-behind switches, kept for SAW as a whole and not an undo step",
    );
  });
});
