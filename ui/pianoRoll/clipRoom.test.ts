import { describe, expect, it } from "vitest";

import type { NoteView, ProjectView } from "../bridge";
import { clipOverBars, emptyProject, track } from "../testing/fakeBridge";
import { edgeCrossed, edgeCrossedWords, HELD_AT_AN_EDGE, heldAtEdgeWords, PAST_THE_PROJECT_END, roomToMove, roomWithin } from "./clipRoom";

const BAR = emptyProject.ticksPerBar;
const SIXTEENTH = 240;
const VERSE = clipOverBars(1, "Verse", 1, 4, BAR);
const CHORUS = clipOverBars(2, "Chorus", 5, 2, BAR);
const eightBars: ProjectView = {
  ...emptyProject,
  lengthBars: 8,
  lengthTicks: 8 * BAR,
  tracks: [track(1, "Synth", { clips: [VERSE, CHORUS] })],
};

const noteAt = (clipId: number, noteId: number, startTick: number): NoteView => ({
  clipId,
  noteId,
  trackId: 1,
  pitch: 60,
  startTick,
  durationTicks: SIXTEENTH,
  velocity: 100, lyric: "",
});

describe("the room a selection has to move", () => {
  it("is the clip each note is in, so no note leaves it", () => {
    const inBar2 = noteAt(VERSE.id, 1, BAR);

    expect(roomToMove([inBar2], eightBars)).toEqual({ back: -BAR, ahead: 4 * BAR - 1 - BAR });
  });

  it("is what every note's own clip leaves it, for notes in two clips", () => {
    const nearTheVerseEnd = noteAt(VERSE.id, 1, 4 * BAR - SIXTEENTH);
    const atTheChorusStart = noteAt(CHORUS.id, 1, 4 * BAR);

    expect(roomToMove([nearTheVerseEnd, atTheChorusStart], eightBars)).toEqual({ back: 0, ahead: SIXTEENTH - 1 });
  });

  it("is the whole project for a note whose clip the project does not list", () => {
    const unlisted = noteAt(99, 1, BAR);

    expect(roomToMove([unlisted], eightBars)).toEqual(roomWithin([unlisted], { startTick: 0, endTick: 8 * BAR }));
  });
});

describe("the clip edge a sideways nudge would cross", () => {
  const lastSixteenthOfTheVerse = noteAt(VERSE.id, 1, 4 * BAR - SIXTEENTH);
  const firstOfTheChorus = noteAt(CHORUS.id, 1, 4 * BAR);

  it("is the end of the clip for a nudge later past it", () => {
    expect(edgeCrossed([lastSixteenthOfTheVerse], SIXTEENTH, eightBars)).toEqual({ clip: VERSE, side: "end" });
  });

  it("is the start of the clip for a nudge earlier past it", () => {
    expect(edgeCrossed([firstOfTheChorus], -SIXTEENTH, eightBars)).toEqual({ clip: CHORUS, side: "start" });
  });

  it("is none for a nudge that keeps every note in its clip, or for notes whose clip is not listed", () => {
    expect(edgeCrossed([lastSixteenthOfTheVerse], -SIXTEENTH, eightBars)).toBeNull();
    expect(edgeCrossed([noteAt(99, 1, 4 * BAR - SIXTEENTH)], SIXTEENTH, eightBars)).toBeNull();
  });

  it("is said with the clip's name and the bar it ends or starts at", () => {
    expect(edgeCrossedWords({ clip: VERSE, side: "end" }, BAR)).toBe(
      "a note would leave the clip \u201cVerse\u201d, which ends at bar 4.",
    );
    expect(edgeCrossedWords({ clip: CHORUS, side: "start" }, BAR)).toBe(
      "a note would leave the clip \u201cChorus\u201d, which starts at bar 5.",
    );
  });

  it("is said without a name for a clip that has none", () => {
    expect(edgeCrossedWords({ clip: { ...VERSE, name: "" }, side: "end" }, BAR)).toBe("a note would leave its clip, which ends at bar 4.");
  });

  it("is said as the project's end for a clip the project's end cuts short, as a paste past it is", () => {
    const runningPastTheEnd = { ...CHORUS, lengthTicks: 8 * BAR, endTick: 8 * BAR };

    expect(edgeCrossedWords({ clip: runningPastTheEnd, side: "end" }, BAR)).toBe(PAST_THE_PROJECT_END);
    expect(edgeCrossedWords({ clip: runningPastTheEnd, side: "start" }, BAR)).toBe(
      "a note would leave the clip \u201cChorus\u201d, which starts at bar 5.",
    );
  });

  it("is the edge of the place a note is heard in, for a clip heard in two places", () => {
    const secondHearing = { ...VERSE, startTick: 4 * BAR, endTick: 8 * BAR };
    const twice: ProjectView = { ...eightBars, tracks: [track(1, "Synth", { clips: [VERSE, secondHearing] })] };
    const atTheSecondStart = noteAt(VERSE.id, 1, 4 * BAR);

    expect(edgeCrossed([atTheSecondStart], -SIXTEENTH, twice)).toEqual({ clip: secondHearing, side: "start" });
    expect(roomToMove([atTheSecondStart], twice)).toEqual({ back: 0, ahead: 4 * BAR - 1 });
  });
});

describe("the words for a drag held at its clip's edge", () => {
  it("name the clip and the bar it ends or starts at, and how to make room", () => {
    expect(heldAtEdgeWords({ clip: VERSE, side: "end" }, BAR)).toBe(
      "Notes stay in the clip \u201cVerse\u201d, which ends at bar 4. Resize the clip to move them further.",
    );
    expect(heldAtEdgeWords({ clip: CHORUS, side: "start" }, BAR)).toBe(
      "Notes stay in the clip \u201cChorus\u201d, which starts at bar 5. Resize the clip to move them further.",
    );
  });

  it("say their clip for a clip with no name", () => {
    expect(heldAtEdgeWords({ clip: { ...VERSE, name: "" }, side: "end" }, BAR)).toBe(
      "Notes stay in their clip, which ends at bar 4. Resize the clip to move them further.",
    );
  });

  it("name the project's end for a clip the project's end cuts short", () => {
    const runningPastTheEnd = { ...CHORUS, lengthTicks: 8 * BAR, endTick: 8 * BAR };

    expect(heldAtEdgeWords({ clip: runningPastTheEnd, side: "end" }, BAR)).toBe(
      "Notes stay in the project, which ends at bar 8. Make the project longer to move them further.",
    );
  });

  it("all open the same way, so the notice can be told apart and cleared", () => {
    const runningPastTheEnd = { ...CHORUS, lengthTicks: 8 * BAR, endTick: 8 * BAR };
    const said = [
      heldAtEdgeWords({ clip: VERSE, side: "end" }, BAR),
      heldAtEdgeWords({ clip: runningPastTheEnd, side: "end" }, BAR),
    ];

    expect(said.every((words) => words.startsWith(HELD_AT_AN_EDGE))).toBe(true);
  });
});
