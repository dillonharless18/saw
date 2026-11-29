// Seam: `planView`, which works out what a change of view Claude asks for
// comes to in a given project, or refuses it in words for Claude.

import { describe, expect, it } from "vitest";

import type { NoteView, ProjectView } from "./bridge";
import { track } from "./testing/fakeBridge";
import { project } from "./testing/rollFixture";
import { NO_VIEW_CHANGE, planView, type ViewChange } from "./viewChange";

const SYNTH = 1;
const BASS = 2;
const BAR = 3_840;
const bassNote: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 40, startTick: BAR, durationTicks: 960, velocity: 100 };
/** The fixture's two synth notes (bars 1 and 2), and a bass with one note in bar 2. */
const twoTracks: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" })],
  notes: [...project.notes, bassNote],
};
const gridLabel = (ticks: number) => `${ticks} ticks`;
const plan = (change: Partial<ViewChange>, showing = SYNTH) => planView({ ...NO_VIEW_CHANGE, ...change }, twoTracks, showing, gridLabel);

describe("a change of view Claude asks for", () => {
  it("shows a track by its name, letting go of a selection that was the other track's", () => {
    expect(plan({ track: "Bass" })).toMatchObject({
      showTrack: BASS,
      selection: [],
      done: ['The editor shows the track "Bass"', "Nothing is selected now (what was selected was the other track's)"],
    });
  });

  it("leaves the editor and the selection alone when the track asked for is the one showing", () => {
    expect(plan({ track: "Synth" })).toMatchObject({ showTrack: null, selection: null, done: ['The editor shows the track "Synth"'] });
  });

  it("sets the Grid, and brings bars into view as ticks", () => {
    expect(plan({ gridTicks: 480 })).toMatchObject({ gridTicks: 480, done: ["The Grid is 480 ticks"] });
    expect(plan({ bars: { startBar: 2, endBar: 2 } })).toMatchObject({
      range: { startTick: BAR, endTick: 2 * BAR },
      done: ["Bar 2 in view"],
    });
  });

  it("selects the notes that start in the bars, on the track showing or the one it is told to show", () => {
    const onSynth = plan({ select: { startBar: 1, endBar: 1 } });
    expect(onSynth.selection).toEqual([{ clipId: project.notes[0].clipId, noteId: project.notes[0].noteId }]);
    expect(onSynth.done).toEqual(['1 note(s) selected in bar 1 of "Synth"']);

    const onBass = plan({ track: "Bass", select: { startBar: 2, endBar: 2 } });
    expect(onBass.selection).toEqual([{ clipId: bassNote.clipId, noteId: bassNote.noteId }]);
    expect(plan({ select: "none" })).toMatchObject({ selection: [], done: ["Nothing is selected"] });
  });

  it("sets the switch for all tracks, and a track's own two", () => {
    expect(plan({ behindAll: false })).toMatchObject({ othersShown: false });
    expect(plan({ behindTrack: "Bass", onOthers: false, othersHere: true }).settings).toEqual([
      { trackId: BASS, setting: { type: "shownOnOthers", on: false } },
      { trackId: BASS, setting: { type: "showsOthers", on: true } },
    ]);
  });

  it("refuses what cannot be done, saying what there is", () => {
    expect(() => plan({ track: "Keys" })).toThrow('there is no track named "Keys". The tracks are: "Synth", "Bass".');
    expect(() => plan({ bars: { startBar: 2, endBar: 9 } })).toThrow("the project, which has bars 1 to 2");
    expect(() => plan({ select: { startBar: 1, endBar: 1 } }, BASS)).toThrow('no notes start in bar 1 of the track "Bass"');
    expect(() => plan({ onOthers: true })).toThrow("name the track they are for");
    expect(() => plan({ behindTrack: "Bass" })).toThrow('say what to set for "Bass"');
    expect(() => plan({})).toThrow("nothing was asked for");
  });
});

describe("planView, every part at once and at its edges", () => {
  it("plans every part asked for, in the order the parts are listed", () => {
    expect(
      plan({
        track: "Bass",
        gridTicks: 240,
        bars: { startBar: 1, endBar: 2 },
        select: { startBar: 2, endBar: 2 },
        behindAll: true,
        behindTrack: "Synth",
        onOthers: true,
        othersHere: false,
      }),
    ).toEqual({
      showTrack: BASS,
      gridTicks: 240,
      range: { startTick: 0, endTick: 2 * BAR },
      selection: [{ clipId: bassNote.clipId, noteId: bassNote.noteId }],
      othersShown: true,
      settings: [
        { trackId: SYNTH, setting: { type: "shownOnOthers", on: true } },
        { trackId: SYNTH, setting: { type: "showsOthers", on: false } },
      ],
      done: [
        'The editor shows the track "Bass"',
        "The Grid is 240 ticks",
        "Bars 1 to 2 in view",
        '1 note(s) selected in bar 2 of "Bass"',
        "Other tracks' notes are drawn behind the track showing",
        '"Synth": its notes are drawn behind the other tracks',
        '"Synth": the other tracks\' notes are not drawn behind it',
      ],
    });
  });

  it("says each switch's other setting in words", () => {
    expect(plan({ behindAll: false }).done).toEqual(["No track's notes are drawn behind another's"]);
    expect(plan({ behindTrack: "Bass", onOthers: false, othersHere: true }).done).toEqual([
      '"Bass": its notes are not drawn behind the other tracks',
      '"Bass": the other tracks\' notes are drawn behind it',
    ]);
  });

  it("sets only the switch of a track's two that is asked for", () => {
    expect(plan({ behindTrack: "Bass", onOthers: true }).settings).toEqual([
      { trackId: BASS, setting: { type: "shownOnOthers", on: true } },
    ]);
    expect(plan({ behindTrack: "Bass", othersHere: false }).settings).toEqual([
      { trackId: BASS, setting: { type: "showsOthers", on: false } },
    ]);
  });

  it("leaves every other part null and the settings empty", () => {
    expect(plan({ gridTicks: 480 })).toEqual({
      showTrack: null,
      gridTicks: 480,
      range: null,
      selection: null,
      othersShown: null,
      settings: [],
      done: ["The Grid is 480 ticks"],
    });
  });

  it("selects nothing when told to show another track and select nothing", () => {
    expect(plan({ track: "Bass", select: "none" })).toMatchObject({
      showTrack: BASS,
      selection: [],
      done: ['The editor shows the track "Bass"', "Nothing is selected"],
    });
  });

  it("refuses to select notes when no track is showing", () => {
    expect(() => plan({ select: { startBar: 1, endBar: 1 } }, 99)).toThrow(
      'nothing was changed: no track is showing to select notes on. The tracks are: "Synth", "Bass".',
    );
  });

  it("refuses bars that are not a run of bars in the project, in full words", () => {
    const words = (from: number, to: number) =>
      `nothing was changed: ${from === to ? `bar ${from}` : `bars ${from} to ${to}`} is not a run of bars in the project, which has bars 1 to 2.`;
    expect(() => plan({ bars: { startBar: 0, endBar: 1 } })).toThrow(words(0, 1));
    expect(() => plan({ bars: { startBar: 2, endBar: 1 } })).toThrow(words(2, 1));
    expect(() => plan({ select: { startBar: 3, endBar: 3 } })).toThrow(words(3, 3));
  });

  it("refuses with the first thing wrong, in the order the parts are listed", () => {
    expect(() => plan({ track: "Keys", bars: { startBar: 9, endBar: 9 } })).toThrow('no track named "Keys"');
    expect(() => plan({ bars: { startBar: 9, endBar: 9 }, behindTrack: "Bass" })).toThrow("bar 9 is not a run of bars");
    expect(() => plan({ gridTicks: 480, behindTrack: "Bass" })).toThrow('say what to set for "Bass"');
    expect(() => plan({ behindTrack: "Keys", onOthers: true })).toThrow('no track named "Keys"');
  });

  it("refuses in full words", () => {
    expect(() => plan({ select: { startBar: 1, endBar: 1 } }, BASS)).toThrow(
      'nothing was changed: no notes start in bar 1 of the track "Bass", so there is nothing to select there.',
    );
    expect(() => plan({ onOthers: true })).toThrow(
      "nothing was changed: on_others and others_here are a track's switches: name the track they are for.",
    );
    expect(() => plan({ behindTrack: "Bass" })).toThrow(
      'nothing was changed: say what to set for "Bass": on_others, others_here, or both.',
    );
    expect(() => plan({})).toThrow("nothing was changed: nothing was asked for.");
  });
});
