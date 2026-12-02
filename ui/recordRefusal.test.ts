import { describe, expect, it } from "vitest";

import { NO_KEYBOARD, PROPOSAL_OPEN, RECORDING_AUDIO, whyRecordingIsRefused, type RecordingAsked } from "./recordRefusal";

const ready: RecordingAsked = { proposalOpen: false, audio: false, drums: false, input: "keys", keyboards: ["Keys"] };

describe("why R does not record", () => {
  it.each<[string, Partial<RecordingAsked>, string | null]>([
    ["an instrument track with a keyboard records", {}, null],
    ["a drum track with a keyboard records", { drums: true }, null],
    ["an open proposal refuses it", { proposalOpen: true }, PROPOSAL_OPEN],
    ["an audio track refuses it", { audio: true }, RECORDING_AUDIO],
    ["no keyboard refuses keys on an instrument track", { keyboards: [] }, NO_KEYBOARD],
    ["no keyboard refuses a drum track", { drums: true, keyboards: [] }, NO_KEYBOARD],
    ["no keyboard refuses a drum track even with Voice picked", { drums: true, input: "voice", keyboards: [] }, NO_KEYBOARD],
    ["with Voice picked, no keyboard is not a refusal", { input: "voice", keyboards: [] }, null],
    ["a keyboard list not yet heard is not a refusal", { keyboards: null }, null],
    ["the proposal is said before the audio track", { proposalOpen: true, audio: true, keyboards: [] }, PROPOSAL_OPEN],
    ["the audio track is said before the keyboard", { audio: true, keyboards: [] }, RECORDING_AUDIO],
  ])("%s", (_, asked, refusal) => {
    expect(whyRecordingIsRefused({ ...ready, ...asked })).toBe(refusal);
  });

  it("says each refusal in the user's words", () => {
    expect([PROPOSAL_OPEN, RECORDING_AUDIO, NO_KEYBOARD]).toEqual([
      "Accept or reject the proposal first",
      "Audio recording isn't built yet: show an instrument or drum track",
      "No MIDI keyboard is connected",
    ]);
  });
});
