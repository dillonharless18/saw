import { describe, expect, it } from "vitest";

import type { SectionView } from "../bridge";
import { kindOf } from "../testing/fakeSections";
import {
  draggedRange,
  isLooped,
  loopRange,
  nameShown,
  namesOffered,
  newSectionRange,
  rangeAtTheEnd,
  sectionBlocks,
  sectionName,
  shortName,
  showsItsLoop,
  steppedRange,
} from "./sectionPlaces";

const BAR = 1920;
const BEAT = 480;
const SONG = 48 * BAR;

const section = (id: number, name: string, firstBar: number, lastBar: number): SectionView => ({
  id,
  name,
  kind: kindOf(name),
  startTick: (firstBar - 1) * BAR,
  endTick: lastBar * BAR,
});

const INTRO = section(1, "Intro", 1, 4);
const VERSE = section(2, "Verse 1", 5, 12);
const CHORUS = section(3, "Chorus 1", 13, 20);
const OUTRO = section(4, "Outro", 25, 32);
const SONG_SECTIONS = [INTRO, VERSE, CHORUS, OUTRO];
const bounds = { sections: SONG_SECTIONS, lengthTicks: SONG };
const bars = (first: number, last: number) => ({ startTick: (first - 1) * BAR, endTick: last * BAR });

describe("the names the + offers", () => {
  it("in a new song: Intro, Verse 1, Pre-chorus, Chorus 1, Bridge, Break and Outro", () => {
    expect(namesOffered([]).map(({ name }) => name)).toEqual(["Intro", "Verse 1", "Pre-chorus", "Chorus 1", "Bridge", "Break", "Outro"]);
  });

  it("numbers verses and choruses on from the ones in the song, and the others once there would be a second", () => {
    const named = namesOffered([...SONG_SECTIONS, section(9, "Verse 2", 21, 24)]).map(({ name }) => name);
    expect(named).toEqual(["Intro 2", "Verse 3", "Pre-chorus", "Chorus 2", "Bridge", "Break", "Outro 2"]);
  });

  it("skips a number already taken, whatever its case", () => {
    expect(namesOffered([section(1, "chorus 2", 1, 4)]).find(({ kind }) => kind === "chorus")?.name).toBe("Chorus 3");
  });

  it("gives each name its kind, for its colour", () => {
    expect(namesOffered([]).map(({ kind }) => kind)).toEqual(["intro", "verse", "preChorus", "chorus", "bridge", "break", "outro"]);
  });
});

describe("where a new section goes", () => {
  it("with nothing pointed at: 8 bars after the last section", () => {
    expect(newSectionRange(SONG_SECTIONS, SONG, BAR, null)).toEqual(bars(33, 40));
  });

  it("in a new song: bars 1 to 8", () => {
    expect(newSectionRange([], SONG, BAR, null)).toEqual(bars(1, 8));
  });

  it("fills the gap pointed at, between two sections", () => {
    expect(newSectionRange(SONG_SECTIONS, SONG, BAR, 22 * BAR)).toEqual(bars(21, 24));
  });

  it("fills a gap before the first section", () => {
    expect(newSectionRange([CHORUS], SONG, BAR, 2 * BAR)).toEqual(bars(1, 12));
  });

  it("pointed after the last section, goes at the end as the + does", () => {
    expect(newSectionRange(SONG_SECTIONS, SONG, BAR, 44 * BAR)).toEqual(bars(33, 40));
  });

  it("pointed at a section, is none", () => {
    expect(newSectionRange(SONG_SECTIONS, SONG, BAR, 14 * BAR)).toBeNull();
  });

  it("stops at the song's end, and there is no room once the last section reaches it", () => {
    expect(rangeAtTheEnd([section(1, "Verse 1", 1, 44)], SONG, BAR)).toEqual(bars(45, 48));
    expect(rangeAtTheEnd([section(1, "Verse 1", 1, 48)], SONG, BAR)).toBeNull();
  });
});

describe("dragging an edge", () => {
  it("snaps the end to a bar and stops where the next section starts", () => {
    expect(draggedRange(CHORUS, "end", 22.4 * BAR, BAR, bounds)).toEqual(bars(13, 22));
    expect(draggedRange(CHORUS, "end", 30 * BAR, BAR, bounds)).toEqual(bars(13, 24));
  });

  it("stops the start where the section before ends", () => {
    expect(draggedRange(CHORUS, "start", 2 * BAR, BAR, bounds)).toEqual(bars(13, 20));
    expect(draggedRange(OUTRO, "start", 18 * BAR, BAR, bounds)).toEqual(bars(21, 32));
  });

  it("keeps a section at least a bar long, or a beat with Option", () => {
    expect(draggedRange(CHORUS, "end", 0, BAR, bounds)).toEqual(bars(13, 13));
    expect(draggedRange(CHORUS, "end", 0, BEAT, bounds)).toEqual({ startTick: 12 * BAR, endTick: 12 * BAR + BEAT });
  });

  it("stops the last section's end at the song's end", () => {
    expect(draggedRange(OUTRO, "end", 60 * BAR, BAR, bounds)).toEqual(bars(25, 48));
  });
});

describe("moving an edge by a bar from the keyboard", () => {
  it("moves the end a bar either way, up to the next section", () => {
    expect(steppedRange(CHORUS, "end", 1, BAR, bounds)).toEqual(bars(13, 21));
    expect(steppedRange(CHORUS, "end", -1, BAR, bounds)).toEqual(bars(13, 19));
    expect(steppedRange(VERSE, "end", 1, BAR, bounds)).toEqual(bars(5, 12));
  });

  it("moves the start, and goes to the next bar line from an edge inside a bar", () => {
    expect(steppedRange(OUTRO, "start", -1, BAR, bounds)).toEqual(bars(24, 32));
    const inside = { ...OUTRO, startTick: 24 * BAR + BEAT };
    expect(steppedRange(inside, "start", -1, BAR, { ...bounds, sections: [inside] })).toEqual(bars(25, 32));
  });
});

describe("looping a section", () => {
  it("sets the cycle to the section, within the song", () => {
    expect(loopRange(CHORUS, SONG)).toEqual(bars(13, 20));
    expect(loopRange(section(5, "Tag", 45, 52), SONG)).toEqual(bars(45, 48));
    expect(loopRange(section(5, "Tag", 49, 52), SONG)).toBeNull();
  });

  it("is looped while the cycle is on over exactly it", () => {
    expect(isLooped(CHORUS, { cycleOn: true, cycleRange: bars(13, 20), lengthTicks: SONG })).toBe(true);
    expect(isLooped(CHORUS, { cycleOn: false, cycleRange: bars(13, 20), lengthTicks: SONG })).toBe(false);
    expect(isLooped(CHORUS, { cycleOn: true, cycleRange: bars(13, 21), lengthTicks: SONG })).toBe(false);
  });
});

describe("a block in the lane", () => {
  it("is placed on the axis, and a section past the song's end is not drawn", () => {
    const axis = { startTick: 0, endTick: SONG, width: 480 };
    const blocks = sectionBlocks([CHORUS, section(5, "Tag", 49, 52)], axis, SONG, BAR);
    expect(blocks).toEqual([{ ...CHORUS, left: 120, width: 80, firstBar: 13, lastBar: 20 }]);
  });

  it("is said with its bars, and whether it is looped", () => {
    expect(sectionName({ name: "Chorus 1", firstBar: 13, lastBar: 20 }, true)).toBe("Chorus 1, bars 13 to 20, looped");
    expect(sectionName({ name: "Break", firstBar: 9, lastBar: 9 }, false)).toBe("Break, bar 9");
  });

  it("shows a short form when the name does not fit, counting the loop button", () => {
    expect(nameShown({ name: "Chorus 1", kind: "chorus" }, 120, true)).toBe("Chorus 1");
    expect(nameShown({ name: "Chorus 1", kind: "chorus" }, 66, true)).toBe("C1");
    expect(nameShown({ name: "Chorus 1", kind: "chorus" }, 72, false)).toBe("Chorus 1");
  });

  it("has a short form for every kind, and the first letters of any other name", () => {
    expect(["Intro", "Verse 2", "Pre-chorus 1", "Chorus 3", "Bridge", "Break", "Tag", "Outro", "Solo 2"].map((name) => shortName(name, kindOf(name)))).toEqual([
      "In",
      "V2",
      "P1",
      "C3",
      "Br",
      "Bk",
      "Tg",
      "Ou",
      "So2",
    ]);
  });

  it("shows its loop button when it is wide enough or looped", () => {
    expect([showsItsLoop(64, false), showsItsLoop(40, false), showsItsLoop(40, true)]).toEqual([true, false, true]);
  });
});
