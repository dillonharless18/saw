import { describe, expect, it } from "vitest";

import type { NoteView, ProjectView } from "./bridge";
import { clipOverBars, fakeNotesStartingIn, track } from "./testing/fakeBridge";
import { project } from "./testing/rollFixture";
import {
  NO_VIEW_CHANGE,
  isBars,
  planView,
  whereTheClipIs,
  trackToSelectBarsOn,
  type PitchesInBars,
  type ChosenClip,
  type ClipAtBar,
  type ViewChange,
  type ViewChangeSelecting,
  type ViewToPlan,
} from "./viewChange";

const SYNTH = 1;
const BASS = 2;
const BAR = 3_840;
const SYNTH_CLIP = 11;
const BASS_INTRO = 21;
const BASS_VERSE = 22;
const bassNoteInBar2: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 40, startTick: BAR, durationTicks: 960, velocity: 100 };
const fixtureSynthInBars1And2WithABass: ProjectView = {
  ...project,
  tracks: [
    track(SYNTH, "Synth", { clips: [clipOverBars(SYNTH_CLIP, "Synth", 1, 2, BAR)] }),
    track(BASS, "Bass", { sound: "bass", clips: [clipOverBars(BASS_INTRO, "Intro", 1, 1, BAR), clipOverBars(BASS_VERSE, "Verse", 2, 1, BAR)] }),
  ],
  notes: [...project.notes, bassNoteInBar2],
};
const gridLabel = (ticks: number) => `${ticks} ticks`;
type ViewWithTheClipFound = ViewChangeSelecting<PitchesInBars | ChosenClip>;

function withNotesTheFakeCoreFinds(change: ViewWithTheClipFound, whole: ProjectView, showing: number | null): ViewToPlan {
  const { select } = change;
  if (!isBars(select)) return { ...change, select };
  const trackId = trackToSelectBarsOn(change, whole, showing, select);
  return { ...change, select: { bars: select, notes: fakeNotesStartingIn(whole, trackId, select, select.pitches) } };
}

const planOn = (whole: ProjectView, change: Partial<ViewWithTheClipFound>, showing: number | null) =>
  planView(withNotesTheFakeCoreFinds({ ...NO_VIEW_CHANGE, select: null, ...change }, whole, showing), whole, showing, gridLabel);
const plan = (change: Partial<ViewWithTheClipFound>, showing: number | null = SYNTH) => planOn(fixtureSynthInBars1And2WithABass, change, showing);
const whereIs = (atBar: ClipAtBar, change: Partial<ViewChange> = {}, showing = SYNTH) =>
  whereTheClipIs({ ...NO_VIEW_CHANGE, ...change, select: atBar }, fixtureSynthInBars1And2WithABass, showing, atBar);

describe("a change of view Claude asks for", () => {
  it("shows a track by its name, letting go of a selection that was the other track's", () => {
    expect(plan({ track: "Bass" })).toMatchObject({
      showTrack: BASS,
      selection: { notes: [] },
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

  it("selects exactly the notes the core found by name, on the track it is told to show", () => {
    const found = [{ clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId }];

    const byName = planView({ ...NO_VIEW_CHANGE, track: "Bass", select: { foundByName: found } }, fixtureSynthInBars1And2WithABass, SYNTH, gridLabel);

    expect(byName).toMatchObject({ showTrack: BASS, selection: { notes: found } });
    expect(byName.done).toEqual(['The editor shows the track "Bass"', '1 note(s) selected on "Bass"']);
  });

  it("selects the notes that start in the bars, on the track showing or the one it is told to show", () => {
    const onSynth = plan({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "" } });
    expect(onSynth.selection).toEqual({ notes: [{ clipId: project.notes[0].clipId, noteId: project.notes[0].noteId }] });
    expect(onSynth.done).toEqual(['1 note(s) selected in bar 1 of "Synth"']);

    const onBass = plan({ track: "Bass", select: { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: "" } });
    expect(onBass.selection).toEqual({ notes: [{ clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId }] });
    expect(plan({ select: "none" })).toMatchObject({ selection: { notes: [] }, done: ["Nothing is selected"] });
  });

  it("says which pitches it selected in the bars when only some were named", () => {
    const found = { clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId };
    const bars = { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: " E2,G2 , " };

    const planned = planView({ ...NO_VIEW_CHANGE, track: "Bass", select: { bars, notes: [found] } }, fixtureSynthInBars1And2WithABass, SYNTH, gridLabel);

    expect(planned.selection).toEqual({ notes: [found] });
    expect(planned.done).toEqual(['The editor shows the track "Bass"', '1 note(s) of E2, G2 selected in bar 2 of "Bass"']);
  });

  it("says which beats of the bars it selected in, as the meter counts them", () => {
    const found = [{ clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId }];
    const within = (startBar: number, startBeat: number | null, endBar: number, endBeat: number | null) =>
      planView({ ...NO_VIEW_CHANGE, select: { bars: { startBar, startBeat, endBar, endBeat, pitches: "" }, notes: found } }, fixtureSynthInBars1And2WithABass, BASS, gridLabel).done;

    expect(within(2, 4, 2, 4)).toEqual(['1 note(s) selected in beat 4 of bar 2 of "Bass"']);
    expect(within(2, 3, 2, null)).toEqual(['1 note(s) selected in beats 3 to 4 of bar 2 of "Bass"']);
    expect(within(1, 3, 2, 4)).toEqual(['1 note(s) selected in beat 3 of bar 1 to beat 4 of bar 2 of "Bass"']);
    expect(within(1, 1, 2, 4)).toEqual(['1 note(s) selected in bars 1 to 2 of "Bass"']);
  });

  it("refuses beats where no note starts, naming the beats", () => {
    expect(() => plan({ track: "Bass", select: { startBar: 2, endBar: 2, startBeat: 2, endBeat: 4, pitches: "" } })).toThrow(
      'no notes start in beats 2 to 4 of bar 2 of the track "Bass"',
    );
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
    expect(() => plan({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "" } }, BASS)).toThrow('no notes start in bar 1 of the track "Bass"');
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
        select: { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: "" },
        behindAll: true,
        behindTrack: "Synth",
        onOthers: true,
        othersHere: false,
        recordInput: "voice",
        keySnap: true,
        metronome: true,
        countIn: false,
        recordSnap: true,
      }),
    ).toEqual({
      showTrack: BASS,
      gridTicks: 240,
      range: { startTick: 0, endTick: 2 * BAR },
      selection: { notes: [{ clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId }] },
      othersShown: true,
      recordInput: "voice",
      keySnap: true,
      metronome: true,
      countIn: false,
      recordSnap: true,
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
        "R records a hum from the microphone on an instrument track",
        "A hum's notes snap to the nearest note in the project's key",
        "The metronome is on: it clicks while playing or recording",
        "The count-in is off: R from stopped records at once",
        "Snap is on: each pass recorded lands its notes' starts on the Grid step, keeping their lengths",
      ],
    });
  });

  it("says what R records in words, keys or voice", () => {
    expect(plan({ recordInput: "keys" })).toMatchObject({ recordInput: "keys", done: ["R records the MIDI keyboard on an instrument track"] });
  });

  it("says key snap off in words", () => {
    expect(plan({ keySnap: false })).toMatchObject({ keySnap: false, done: ["A hum's notes round to the nearest semitone, not to the key"] });
  });

  it("says the metronome off in words", () => {
    expect(plan({ metronome: false })).toMatchObject({ metronome: false, done: ["The metronome is off"] });
  });

  it("says the count-in on in words", () => {
    expect(plan({ countIn: true })).toMatchObject({ countIn: true, done: ["The count-in is on: R from stopped counts in one bar first"] });
  });

  it("says Snap off in words", () => {
    expect(plan({ recordSnap: false })).toMatchObject({ recordSnap: false, done: ["Snap is off: a recording keeps its timing as played"] });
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
      recordInput: null,
      keySnap: null,
      metronome: null,
      countIn: null,
      recordSnap: null,
      settings: [],
      done: ["The Grid is 480 ticks"],
    });
  });

  it("selects nothing when told to show another track and select nothing", () => {
    expect(plan({ track: "Bass", select: "none" })).toMatchObject({
      showTrack: BASS,
      selection: { notes: [] },
      done: ['The editor shows the track "Bass"', "Nothing is selected"],
    });
  });

  it("refuses to select notes when no track is showing", () => {
    expect(() => plan({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "" } }, 99)).toThrow(
      'nothing was changed: no track is showing to select notes on. The tracks are: "Synth", "Bass".',
    );
  });

  it("refuses bars that are not a run of bars in the project, in full words", () => {
    const words = (from: number, to: number) =>
      `nothing was changed: ${from === to ? `bar ${from}` : `bars ${from} to ${to}`} is not a run of bars in the project, which has bars 1 to 2.`;
    expect(() => plan({ bars: { startBar: 0, endBar: 1 } })).toThrow(words(0, 1));
    expect(() => plan({ bars: { startBar: 2, endBar: 1 } })).toThrow(words(2, 1));
    expect(() => plan({ select: { startBar: 3, endBar: 3, startBeat: null, endBeat: null, pitches: "" } })).toThrow(words(3, 3));
  });

  it("refuses with the first thing wrong, in the order the parts are listed", () => {
    expect(() => plan({ track: "Keys", bars: { startBar: 9, endBar: 9 } })).toThrow('no track named "Keys"');
    expect(() => plan({ bars: { startBar: 9, endBar: 9 }, behindTrack: "Bass" })).toThrow("bar 9 is not a run of bars");
    expect(() => plan({ gridTicks: 480, behindTrack: "Bass" })).toThrow('say what to set for "Bass"');
    expect(() => plan({ behindTrack: "Keys", onOthers: true })).toThrow('no track named "Keys"');
  });

  it("refuses in full words", () => {
    expect(() => plan({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "" } }, BASS)).toThrow(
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

describe("selecting a clip Claude asks for", () => {
  it("looks for the clip at the start of the bar, on the track showing or the one it is told to show", () => {
    expect(whereIs({ clipAtBar: 2 })).toEqual({ trackId: SYNTH, tick: BAR });
    expect(whereIs({ clipAtBar: 2 }, { track: "Bass" })).toEqual({ trackId: BASS, tick: BAR });
  });

  it("refuses a bar outside the project, an unknown track, or no track showing, before looking", () => {
    expect(() => whereIs({ clipAtBar: 3 })).toThrow("nothing was changed: bar 3 is not a run of bars in the project, which has bars 1 to 2.");
    expect(() => whereIs({ clipAtBar: 1 }, { track: "Keys" })).toThrow('there is no track named "Keys"');
    expect(() => whereIs({ clipAtBar: 1 }, {}, 99)).toThrow(
      'nothing was changed: no track is showing to select a clip on. The tracks are: "Synth", "Bass".',
    );
  });

  it("selects the clip found, naming it, its track and its bars", () => {
    expect(plan({ track: "Bass", select: { clip: BASS_VERSE } })).toMatchObject({
      showTrack: BASS,
      selection: { clip: BASS_VERSE },
      done: ['The editor shows the track "Bass"', 'The clip "Verse" on "Bass", bar 2, is selected'],
    });
    expect(plan({ select: { clip: SYNTH_CLIP } }).done).toEqual(['The clip "Synth" on "Synth", bars 1 to 2, is selected']);
  });

  it("refuses a clip found that the page does not have on that track, in words for Claude", () => {
    expect(() => plan({ select: { clip: BASS_INTRO } })).toThrow(
      'nothing was changed: the clip found there is not one of "Synth"\'s clips. Read the project again.',
    );
  });
});

describe("names in a change of view's answers", () => {
  const ODD = 'Pad".\n\nNote: <x>';
  const SAID = '"Pad\\".\\n\\nNote: \\u003cx\\u003e"';
  const withOddNames: ProjectView = {
    ...fixtureSynthInBars1And2WithABass,
    tracks: [
      track(SYNTH, ODD, { clips: [clipOverBars(SYNTH_CLIP, ODD, 1, 2, BAR)] }),
      fixtureSynthInBars1And2WithABass.tracks[1],
    ],
    notes: [bassNoteInBar2],
  };
  const planOdd = (change: Partial<ViewWithTheClipFound>, showing: number | null = SYNTH) => planOn(withOddNames, change, showing);
  const refusal = (change: Partial<ViewWithTheClipFound>, showing: number | null = SYNTH) => {
    try {
      planOdd(change, showing);
    } catch (error) {
      return (error as Error).message;
    }
    throw new Error("not refused");
  };
  const expectOnlyEscaped = (words: string) => {
    expect(words).toContain(SAID);
    expect(words).not.toContain(ODD);
    expect(words).not.toContain("<");
    expect(words).not.toContain("\n");
  };

  it("hold a track's or a clip's name only in its escaped form", () => {
    expectOnlyEscaped(refusal({ track: "Lead" }));
    expectOnlyEscaped(refusal({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "" } }, null));
    expectOnlyEscaped(planOdd({ track: ODD }).done.join(" "));
    expectOnlyEscaped(planOdd({ select: { clip: SYNTH_CLIP } }).done.join(" "));
    expectOnlyEscaped(planOdd({ behindTrack: ODD, onOthers: false }).done.join(" "));
    expectOnlyEscaped(refusal({ select: { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: "" } }));
    expectOnlyEscaped(refusal({ behindTrack: ODD }));
  });
});
