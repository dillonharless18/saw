import { describe, expect, it } from "vitest";

import type { BarsAndBeats, NoteRef, ProjectView } from "./bridge";
import { clipOverBars, track } from "./testing/fakeBridge";
import { project } from "./testing/rollFixture";
import { galleryColourTheme } from "./themes/gallery";
import { NO_VIEW_CHANGE, REPLACE } from "./viewChange";
import { viewToPlan } from "./viewLookup";

const SYNTH = 1;
const BASS = 2;
const BAR = project.ticksPerBar;
const INTRO = 21;
const NO_CLIP_IN_THE_CORE = '"Bass" has no clip at bar 2. Its clip is bar 1.';
const NO_TRACK_IN_THE_CORE = "there is no track 2";
const NO_BEAT_9_IN_THE_CORE = "a bar of 4/4 has 4 beats, each a quarter note, so a beat of the selection is 1 to 4, or 0 for the whole bar (got beat 9), so nothing is selected";
const WHOLE_BAR_1 = { startBar: 1, startBeat: null, endBar: 1, endBeat: null };
const BASS_NOTES_IN_BAR_1: NoteRef[] = [
  { clipId: INTRO, noteId: 1 },
  { clipId: INTRO, noteId: 2 },
];
const THE_FIRST_BASS_NOTE = "1.1.000 E2";
const NOTHING_THERE_IN_THE_CORE = "1 of the lines found no note, so nothing is selected.";
const withABassIntro: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass", clips: [clipOverBars(INTRO, "Intro", 1, 1, BAR)] })],
};

function coreAnswering() {
  const asked: { trackId: number; tick: number }[] = [];
  const askedForNotes: { trackId: number; span: BarsAndBeats; pitches: string }[] = [];
  const clipAt = async (trackId: number, tick: number) => {
    asked.push({ trackId, tick });
    if (trackId === BASS && tick < BAR) return INTRO;
    throw NO_CLIP_IN_THE_CORE;
  };
  const notesStartingIn = async (trackId: number, span: BarsAndBeats, pitches: string) => {
    askedForNotes.push({ trackId, span, pitches });
    if (trackId !== BASS) throw NO_TRACK_IN_THE_CORE;
    if (span.startBeat === 9) throw NO_BEAT_9_IN_THE_CORE;
    return span.startBar === 1 ? BASS_NOTES_IN_BAR_1 : [];
  };
  const askedByName: { trackId: number; lines: string }[] = [];
  const notesNamed = async (trackId: number, lines: string) => {
    askedByName.push({ trackId, lines });
    if (lines !== THE_FIRST_BASS_NOTE) throw NOTHING_THERE_IN_THE_CORE;
    return BASS_NOTES_IN_BAR_1.slice(0, 1);
  };
  const colourTheme = async () => "Ocean";
  const yourColourThemes = async () => [{ name: "Night shift", line: "saw-theme:1:240:30:-60:200:100:150:n" }];
  return { asked, askedForNotes, askedByName, core: { clipAt, notesStartingIn, notesNamed, colourTheme, yourColourThemes } };
}

describe("the view to plan from what Claude asks", () => {
  it("is what was asked, without asking the core, when neither a clip nor notes are to be selected", async () => {
    const { asked, askedForNotes, core } = coreAnswering();
    const change = { ...NO_VIEW_CHANGE, track: "Bass", select: "none" as const };

    await expect(viewToPlan(change, withABassIntro, SYNTH, core)).resolves.toEqual(change);
    expect(asked).toEqual([]);
    expect(askedForNotes).toEqual([]);
  });

  it("selects the notes the core finds starting in the bars asked for, on the track named", async () => {
    const { askedForNotes, core } = coreAnswering();
    const bar1 = { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: REPLACE };

    const toPlan = await viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: bar1 }, withABassIntro, SYNTH, core);

    expect(toPlan).toEqual({ ...NO_VIEW_CHANGE, track: "Bass", select: { bars: bar1, notes: BASS_NOTES_IN_BAR_1 } });
    expect(askedForNotes).toEqual([{ trackId: BASS, span: WHOLE_BAR_1, pitches: "" }]);
  });

  it("asks the core for the beats asked for, in bars and beats, for the core to read against the meter", async () => {
    const { askedForNotes, core } = coreAnswering();
    const theLastBeatOfBar1 = { startBar: 1, endBar: 1, startBeat: 4, endBeat: 4, pitches: "", how: REPLACE };

    const toPlan = await viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: theLastBeatOfBar1 }, withABassIntro, SYNTH, core);

    expect(toPlan).toEqual({ ...NO_VIEW_CHANGE, track: "Bass", select: { bars: theLastBeatOfBar1, notes: BASS_NOTES_IN_BAR_1 } });
    expect(askedForNotes).toEqual([{ trackId: BASS, span: { startBar: 1, startBeat: 4, endBar: 1, endBeat: 4 }, pitches: "" }]);
  });

  it("says nothing was changed, in the core's own words, when a beat is past the meter", async () => {
    const { core } = coreAnswering();
    const beat9 = { startBar: 1, endBar: 1, startBeat: 9, endBeat: null, pitches: "", how: REPLACE };

    await expect(viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: beat9 }, withABassIntro, SYNTH, core)).rejects.toThrow(
      `nothing was changed: ${NO_BEAT_9_IN_THE_CORE}`,
    );
  });

  it("asks the core for only the pitches named in those bars, as Claude named them", async () => {
    const { askedForNotes, core } = coreAnswering();
    const theE2sOfBar1 = { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "E2", how: REPLACE };

    const toPlan = await viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: theE2sOfBar1 }, withABassIntro, SYNTH, core);

    expect(toPlan).toEqual({ ...NO_VIEW_CHANGE, track: "Bass", select: { bars: theE2sOfBar1, notes: BASS_NOTES_IN_BAR_1 } });
    expect(askedForNotes).toEqual([{ trackId: BASS, span: WHOLE_BAR_1, pitches: "E2" }]);
  });

  it("checks the bars before asking the core for their notes", async () => {
    const { askedForNotes, core } = coreAnswering();

    await expect(viewToPlan({ ...NO_VIEW_CHANGE, select: { startBar: 1, endBar: 9, startBeat: null, endBeat: null, pitches: "", how: REPLACE } }, withABassIntro, SYNTH, core)).rejects.toThrow(
      "nothing was changed: bars 1 to 9 is not a run of bars in the project",
    );
    expect(askedForNotes).toEqual([]);
  });

  it("refuses bars to show outside the project before what is to be selected, as the plan did", async () => {
    const { askedForNotes, core } = coreAnswering();
    const showingNoTrack = null;
    const outside = { startBar: 3, endBar: 3, startBeat: null, endBeat: null, pitches: "", how: REPLACE };
    const showsOutside = { ...NO_VIEW_CHANGE, bars: { startBar: 2, endBar: 9 } };
    const showOutside = "nothing was changed: bars 2 to 9 is not a run of bars in the project";

    await expect(viewToPlan({ ...showsOutside, select: outside }, withABassIntro, SYNTH, core)).rejects.toThrow(showOutside);
    await expect(viewToPlan({ ...showsOutside, select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: REPLACE } }, withABassIntro, showingNoTrack, core)).rejects.toThrow(
      showOutside,
    );
    expect(askedForNotes).toEqual([]);
  });

  it("says nothing was changed, in the core's own words, when the core refuses to find notes", async () => {
    const { core } = coreAnswering();

    await expect(viewToPlan({ ...NO_VIEW_CHANGE, select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: REPLACE } }, withABassIntro, SYNTH, core)).rejects.toThrow(
      `nothing was changed: ${NO_TRACK_IN_THE_CORE}`,
    );
  });

  it("selects the clip the core finds playing at the start of the bar asked for", async () => {
    const { asked, core } = coreAnswering();

    const toPlan = await viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: { clipAtBar: 1 } }, withABassIntro, SYNTH, core);

    expect(toPlan).toEqual({ ...NO_VIEW_CHANGE, track: "Bass", select: { clip: INTRO } });
    expect(asked).toEqual([{ trackId: BASS, tick: 0 }]);
  });

  it("says nothing was changed, in the core's own words, when the core has no clip there", async () => {
    const { core } = coreAnswering();

    await expect(viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: { clipAtBar: 2 } }, withABassIntro, SYNTH, core)).rejects.toThrow(
      `nothing was changed: ${NO_CLIP_IN_THE_CORE}`,
    );
  });

  it("selects the notes the core finds by name, on the track named, with the lines as Claude gave them", async () => {
    const { askedByName, core } = coreAnswering();

    const toPlan = await viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: { namedNotes: THE_FIRST_BASS_NOTE, how: REPLACE } }, withABassIntro, SYNTH, core);

    expect(toPlan).toEqual({ ...NO_VIEW_CHANGE, track: "Bass", select: { foundByName: BASS_NOTES_IN_BAR_1.slice(0, 1), how: REPLACE } });
    expect(askedByName).toEqual([{ trackId: BASS, lines: THE_FIRST_BASS_NOTE }]);
  });

  it("says nothing was changed, in the core's own words, when a named note is not there, and asks nothing with no track showing", async () => {
    const { askedByName, core } = coreAnswering();
    const showingNoTrack = null;

    await expect(viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: { namedNotes: "2.1.000 C4", how: REPLACE } }, withABassIntro, SYNTH, core)).rejects.toThrow(
      `nothing was changed: ${NOTHING_THERE_IN_THE_CORE}`,
    );
    await expect(viewToPlan({ ...NO_VIEW_CHANGE, select: { namedNotes: THE_FIRST_BASS_NOTE, how: REPLACE } }, withABassIntro, showingNoTrack, core)).rejects.toThrow(
      "nothing was changed: no track is showing to select notes on",
    );
    expect(askedByName).toHaveLength(1);
  });
});

describe("the colours Claude asks for, read before anything changes", () => {
  it("are read by name among SAW's themes and yours, with the colours kept before", async () => {
    const { core } = coreAnswering();

    await expect(viewToPlan({ ...NO_VIEW_CHANGE, colours: "night SHIFT" }, withABassIntro, SYNTH, core)).resolves.toMatchObject({
      colours: { keep: "Night shift", name: "Night shift", made: false, before: "Ocean" },
    });
    await expect(viewToPlan({ ...NO_VIEW_CHANGE, colours: "Sunset" }, withABassIntro, SYNTH, core)).resolves.toMatchObject({
      colours: { keep: "Sunset", theme: galleryColourTheme("Sunset")!.theme },
    });
  });

  it("refuse a name there is no theme for, so nothing in the call changes", async () => {
    const { core } = coreAnswering();

    await expect(viewToPlan({ ...NO_VIEW_CHANGE, colours: "Sunrise", track: "Bass" }, withABassIntro, SYNTH, core)).rejects.toThrow('nothing was changed: There is no colour theme called "Sunrise"');
  });
});
