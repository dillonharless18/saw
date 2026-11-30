import { describe, expect, it } from "vitest";

import { NOTHING_SELECTED, type NoteRef } from "./bridge";
import { afterChange, clipIn, notesIn, selectedOnScreen } from "./selection";
import { clipOverBars } from "./testing/fakeBridge";

const BAR = 3_840;
const INTRO = 11;
const VERSE = 12;
const ON_ANOTHER_TRACK = 21;
const clipsShown = [clipOverBars(INTRO, "Intro", 1, 1, BAR), clipOverBars(VERSE, "Verse", 3, 2, BAR)];
const first: NoteRef = { clipId: INTRO, noteId: 1 };
const second: NoteRef = { clipId: INTRO, noteId: 2 };
const gone: NoteRef = { clipId: INTRO, noteId: 9 };
const notesOnTrack = [first, second];
const unchanged = { made: [], selectedBeforeUndone: undefined, notesNow: notesOnTrack };

describe("what is selected", () => {
  it("is notes or one clip, never both", () => {
    expect(notesIn({ notes: [first] })).toEqual([first]);
    expect(clipIn({ notes: [first] })).toBeNull();
    expect(notesIn({ clip: VERSE })).toEqual([]);
    expect(clipIn({ clip: VERSE })).toBe(VERSE);
  });
});

describe("what is selected on screen", () => {
  it("is the notes picked that are on the track showing", () => {
    expect(selectedOnScreen({ notes: [first, gone] }, notesOnTrack, clipsShown)).toEqual({ notes: [first] });
    expect(selectedOnScreen({ notes: [first] }, null, clipsShown)).toEqual(NOTHING_SELECTED);
  });

  it("is the clip picked while it is one of the clips showing, and nothing otherwise", () => {
    expect(selectedOnScreen({ clip: VERSE }, notesOnTrack, clipsShown)).toEqual({ clip: VERSE });
    expect(selectedOnScreen({ clip: ON_ANOTHER_TRACK }, notesOnTrack, clipsShown)).toEqual(NOTHING_SELECTED);
  });
});

describe("what is selected after a change to the music", () => {
  it("keeps a clip through a change that makes no notes and brings back no selection", () => {
    expect(afterChange({ clip: VERSE }, unchanged)).toEqual({ clip: VERSE });
  });

  it("selects the notes a change makes, letting the clip go", () => {
    expect(afterChange({ clip: VERSE }, { ...unchanged, made: [second] })).toEqual({ notes: [second] });
  });

  it("brings back the notes selected before an undone step, letting the clip go", () => {
    expect(afterChange({ clip: VERSE }, { ...unchanged, selectedBeforeUndone: [first, gone] })).toEqual({ notes: [first] });
  });

  it("keeps the notes still there, as before clips could be selected", () => {
    expect(afterChange({ notes: [first, gone] }, unchanged)).toEqual({ notes: [first] });
  });
});
