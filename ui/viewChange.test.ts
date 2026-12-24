import { describe, expect, it } from "vitest";

import { NOTHING_SELECTED, type NoteRef, type NoteView, type ProjectView, type Selected } from "./bridge";
import { clipOverBars, fakeNotesStartingIn, track } from "./testing/fakeBridge";
import { project } from "./testing/rollFixture";
import {
  NO_VIEW_CHANGE,
  isBars,
  planView,
  whereTheClipIs,
  trackToSelectBarsOn,
  type PitchesInBars,
  type SelectHow,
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
const bassNoteInBar2: NoteView = { clipId: 2, noteId: 1, trackId: BASS, pitch: 40, startTick: BAR, durationTicks: 960, velocity: 100, lyric: "" };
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
  if (!isBars(select)) return { ...change, select, colours: null };
  const trackId = trackToSelectBarsOn(change, whole, showing, select);
  return { ...change, select: { bars: select, notes: fakeNotesStartingIn(whole, trackId, select, select.pitches) }, colours: null };
}

const planOn = (whole: ProjectView, change: Partial<ViewWithTheClipFound>, showing: number | null) =>
  planView(withNotesTheFakeCoreFinds({ ...NO_VIEW_CHANGE, select: null, ...change }, whole, showing), whole, showing, NOTHING_SELECTED, gridLabel);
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

    const byName = planView({ ...NO_VIEW_CHANGE, colours: null, track: "Bass", select: { foundByName: found, how: "replace" } }, fixtureSynthInBars1And2WithABass, SYNTH, NOTHING_SELECTED, gridLabel);

    expect(byName).toMatchObject({ showTrack: BASS, selection: { notes: found } });
    expect(byName.done).toEqual(['The editor shows the track "Bass"', '1 note(s) selected on "Bass"']);
  });

  it("selects the notes that start in the bars, on the track showing or the one it is told to show", () => {
    const onSynth = plan({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: "replace" } });
    expect(onSynth.selection).toEqual({ notes: [{ clipId: project.notes[0].clipId, noteId: project.notes[0].noteId }] });
    expect(onSynth.done).toEqual(['1 note(s) selected in bar 1 of "Synth"']);

    const onBass = plan({ track: "Bass", select: { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: "", how: "replace" } });
    expect(onBass.selection).toEqual({ notes: [{ clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId }] });
    expect(plan({ select: "none" })).toMatchObject({ selection: { notes: [] }, done: ["Nothing is selected"] });
  });

  it("says which pitches it selected in the bars when only some were named", () => {
    const found = { clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId };
    const bars = { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: " E2,G2 , ", how: "replace" } as const;

    const planned = planView({ ...NO_VIEW_CHANGE, colours: null, track: "Bass", select: { bars, notes: [found] } }, fixtureSynthInBars1And2WithABass, SYNTH, NOTHING_SELECTED, gridLabel);

    expect(planned.selection).toEqual({ notes: [found] });
    expect(planned.done).toEqual(['The editor shows the track "Bass"', '1 note(s) of E2, G2 selected in bar 2 of "Bass"']);
  });

  it("says which beats of the bars it selected in, as the meter counts them", () => {
    const found = [{ clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId }];
    const within = (startBar: number, startBeat: number | null, endBar: number, endBeat: number | null) =>
      planView({ ...NO_VIEW_CHANGE, colours: null, select: { bars: { startBar, startBeat, endBar, endBeat, pitches: "", how: "replace" }, notes: found } }, fixtureSynthInBars1And2WithABass, BASS, NOTHING_SELECTED, gridLabel).done;

    expect(within(2, 4, 2, 4)).toEqual(['1 note(s) selected in beat 4 of bar 2 of "Bass"']);
    expect(within(2, 3, 2, null)).toEqual(['1 note(s) selected in beats 3 to 4 of bar 2 of "Bass"']);
    expect(within(1, 3, 2, 4)).toEqual(['1 note(s) selected in beat 3 of bar 1 to beat 4 of bar 2 of "Bass"']);
    expect(within(1, 1, 2, 4)).toEqual(['1 note(s) selected in bars 1 to 2 of "Bass"']);
  });

  it("refuses beats where no note starts, naming the beats", () => {
    expect(() => plan({ track: "Bass", select: { startBar: 2, endBar: 2, startBeat: 2, endBeat: 4, pitches: "", how: "replace" } })).toThrow(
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
    expect(() => plan({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: "replace" } }, BASS)).toThrow('no notes start in bar 1 of the track "Bass"');
    expect(() => plan({ onOthers: true })).toThrow("name the track they are for");
    expect(() => plan({ behindTrack: "Bass" })).toThrow('say what to set for "Bass"');
    expect(() => plan({})).toThrow("nothing was asked for");
  });
});

const noteRef = (noteId: number): NoteRef => ({ clipId: SYNTH_CLIP, noteId });
const THREE_SELECTED: Selected = { notes: [noteRef(1), noteRef(2), noteRef(3)] };

const byNameOn = (how: SelectHow, foundByName: NoteRef[], selected: Selected, change: Partial<ViewToPlan> = {}, showing = SYNTH) =>
  planView({ ...NO_VIEW_CHANGE, ...change, colours: null, select: { foundByName, how } }, fixtureSynthInBars1And2WithABass, showing, selected, gridLabel);

describe("adding notes to the selection, or taking them out, as Claude asks", () => {
  it("adds one note to a selection of three, leaving four selected and telling the whole selection", () => {
    const planned = byNameOn("add", [noteRef(4)], THREE_SELECTED);

    expect(planned.selection).toEqual({ notes: [noteRef(1), noteRef(2), noteRef(3), noteRef(4)] });
    expect(planned.selectionToTell).toEqual([noteRef(1), noteRef(2), noteRef(3), noteRef(4)]);
    expect(planned.done).toEqual(['1 note(s) added to the selection on "Synth"']);
  });

  it("adds only the notes found that are not selected already", () => {
    const planned = byNameOn("add", [noteRef(3), noteRef(4)], THREE_SELECTED);

    expect(planned.selection).toEqual({ notes: [noteRef(1), noteRef(2), noteRef(3), noteRef(4)] });
    expect(planned.done).toEqual(['1 note(s) added to the selection on "Synth"']);
  });

  it("takes a selected note out, leaving the rest", () => {
    const planned = byNameOn("remove", [noteRef(2)], THREE_SELECTED);

    expect(planned.selection).toEqual({ notes: [noteRef(1), noteRef(3)] });
    expect(planned.selectionToTell).toEqual([noteRef(1), noteRef(3)]);
    expect(planned.done).toEqual(['1 note(s) taken out of the selection on "Synth"']);
  });

  it("refuses to take out a note that is not selected, as changing nothing", () => {
    expect(() => byNameOn("remove", [noteRef(9)], THREE_SELECTED)).toThrow(
      'nothing was changed: none of those notes is selected on "Synth", so there is nothing to take out.',
    );
  });

  it("says the notes added were all selected already, leaving the selection as it was, as Shift-box over them does", () => {
    const planned = byNameOn("add", [noteRef(1)], THREE_SELECTED);

    expect(planned.selection).toEqual(THREE_SELECTED);
    expect(planned.done).toEqual(['Every one of those notes was selected already on "Synth", so the selection is as it was']);
  });

  it("lets a selected clip go when adding notes, as a click on a note does, leaving only notes selected", () => {
    const planned = byNameOn("add", [noteRef(4)], { clip: SYNTH_CLIP });

    expect(planned.selection).toEqual({ notes: [noteRef(4)] });
  });

  it("refuses to add notes on a track other than the one showing, since a selection is of one track", () => {
    expect(() => byNameOn("add", [noteRef(4)], THREE_SELECTED, { track: "Bass" })).toThrow(
      'nothing was changed: a selection is of one track, so notes are added to it or taken out of it only on the track showing, "Synth". ' +
        'To select notes on "Bass", select them with select_how "replace".',
    );
    expect(byNameOn("add", [noteRef(4)], THREE_SELECTED, { track: "Synth" }).selection).toEqual({ notes: [...THREE_SELECTED.notes, noteRef(4)] });
  });

  it("adds the notes found in bars, saying how many were added", () => {
    const bars: PitchesInBars = { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: "add" };

    const planned = planView({ ...NO_VIEW_CHANGE, colours: null, select: { bars, notes: [noteRef(4)] } }, fixtureSynthInBars1And2WithABass, SYNTH, THREE_SELECTED, gridLabel);

    expect(planned.selection).toEqual({ notes: [...THREE_SELECTED.notes, noteRef(4)] });
    expect(planned.done).toEqual(['1 note(s) added to the selection on "Synth"']);
  });

  it("makes the notes found the selection when replacing, telling no whole selection", () => {
    expect(byNameOn("replace", [noteRef(4)], THREE_SELECTED)).toMatchObject({ selection: { notes: [noteRef(4)] }, selectionToTell: null });
  });
});

describe("planView, every part at once and at its edges", () => {
  it("plans every part asked for, in the order the parts are listed", () => {
    expect(
      plan({
        track: "Bass",
        gridTicks: 240,
        bars: { startBar: 1, endBar: 2 },
        select: { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: "", how: "replace" },
        behindAll: true,
        behindTrack: "Synth",
        onOthers: true,
        othersHere: false,
        recordInput: "voice",
        keySnap: true,
        metronome: true,
        countIn: false,
        recordSnap: true,
        clipsShown: true,
        soundMenus: true,
        clickVolume: 40,
        clickPitch: null,
        clickLength: 60,
        panKnobs: false,
        behindSwitches: true,
        theme: "dark",
        toolbarHidden: ["tempo"],
        strip: ["lens", "chat"],
        trackListWidth: 360,
        chatWidth: null,
        songMapHeight: 240,
        layout: "Mix",
        layoutAction: null,
      }),
    ).toEqual({
      showTrack: BASS,
      gridTicks: 240,
      range: { startTick: 0, endTick: 2 * BAR },
      selection: { notes: [{ clipId: bassNoteInBar2.clipId, noteId: bassNoteInBar2.noteId }] },
      selectionToTell: null,
      othersShown: true,
      recordInput: "voice",
      keySnap: true,
      metronome: true,
      countIn: false,
      recordSnap: true,
      clipsShown: true,
      soundMenus: true,
      click: { volume: 40, semitones: null, lengthMs: 60 },
      trackHeads: { pan: false, notesBehind: true },
      theme: "dark",
      colours: null,
      toolbarHidden: ["tempo"],
      strip: ["lens", "chat"],
      paneWidths: { trackList: 360, chat: null },
      songMapHeight: 240,
      layout: { name: "Mix", action: "apply" },
      settings: [
        { trackId: SYNTH, setting: { type: "shownOnOthers", on: true } },
        { trackId: SYNTH, setting: { type: "showsOthers", on: false } },
      ],
      done: [
        'The layout "Mix" is applied: the toolbar, the track heads, the song map and its height, the sound menus, the notes behind and the widths of the track list and the chat are as it keeps them, saved with the project and not an undo step',
        'The editor shows the track "Bass"',
        "The Grid is 240 ticks",
        "Bars 1 to 2 in view",
        '1 note(s) selected in bar 2 of "Bass"',
        "Other tracks' notes are drawn behind the track showing",
        '"Synth": its notes are drawn behind the other tracks',
        '"Synth": the other tracks\' notes are not drawn behind it',
        "R records the microphone: a hum on an instrument track, a beatbox on a drum track",
        "A hum's notes snap to the nearest note in the project's key",
        "The metronome is on: it clicks while playing or recording",
        "The count-in is off: R from stopped records at once",
        "Snap is on: each pass recorded lands its notes' starts on the Grid step, keeping their lengths",
        "The song map shows above the piano roll: every track's clips across the whole song, the cycle and the playhead",
        "Each track picks its sound from a menu, with Open plugin under it",
        "The metronome's click is set to volume 40%, length 60 ms, kept for SAW as a whole and not an undo step",
        "Each track head shows its notes-behind switches and hides its pan knob, saved with the project and not an undo step",
        "SAW's brightness is set to Dark, kept for SAW as a whole and not an undo step",
        "The toolbar leaves out: Tempo. Their keys still work",
        "The strip shows Lens and Chat, kept for SAW as a whole and not an undo step; an icon off it still opens by its key",
        "The track list is 360 pixels wide, kept with the project's layout and not an undo step",
        "The song map is at most 240 pixels tall, kept with the project's layout and not an undo step",
      ],
    });
  });

  it("says what R records in words, keys or voice", () => {
    expect(plan({ recordInput: "keys" })).toMatchObject({ recordInput: "keys", done: ["R records the MIDI keyboard on an instrument or drum track"] });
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

  it("says the song map hidden in words", () => {
    expect(plan({ clipsShown: false })).toMatchObject({ clipsShown: false, done: ["The song map is hidden"] });
  });

  it("says the sound menus on and off in words", () => {
    expect(plan({ soundMenus: true })).toMatchObject({ soundMenus: true, done: ["Each track picks its sound from a menu, with Open plugin under it"] });
    expect(plan({ soundMenus: false })).toMatchObject({
      soundMenus: false,
      done: ["Each plugin track shows a button with its plugin's name that opens it, and Change under it"],
    });
  });

  it("says which parts of the track heads are hidden in words", () => {
    expect(plan({ panKnobs: false })).toMatchObject({
      trackHeads: { pan: false, notesBehind: null },
      done: ["Each track head hides its pan knob, saved with the project and not an undo step"],
    });
  });

  it("plans the colours the lookup read, telling Claude what they are now", () => {
    const sunset = { keep: "Sunset", name: "Sunset", theme: null, made: false, turned: [], before: "SAW" };

    expect(planView({ ...NO_VIEW_CHANGE, select: null, colours: sunset }, fixtureSynthInBars1And2WithABass, SYNTH, NOTHING_SELECTED, gridLabel)).toMatchObject({
      colours: sunset,
      done: ['The colours are Sunset now, kept for SAW as a whole and not an undo step; before, they were "SAW". A card under your answer lets the user keep them or put the old ones back'],
    });
  });

  it("says the theme set in words", () => {
    expect(plan({ theme: "light" })).toMatchObject({
      theme: "light",
      done: ["SAW's brightness is set to Light, kept for SAW as a whole and not an undo step"],
    });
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
      selectionToTell: null,
      othersShown: null,
      recordInput: null,
      keySnap: null,
      metronome: null,
      countIn: null,
      recordSnap: null,
      clipsShown: null,
      soundMenus: null,
      click: null,
      trackHeads: null,
      theme: null,
      colours: null,
      toolbarHidden: null,
      strip: null,
      paneWidths: null,
      songMapHeight: null,
      layout: null,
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
    expect(() => plan({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: "replace" } }, 99)).toThrow(
      'nothing was changed: no track is showing to select notes on. The tracks are: "Synth", "Bass".',
    );
  });

  it("refuses bars that are not a run of bars in the project, in full words", () => {
    const words = (from: number, to: number) =>
      `nothing was changed: ${from === to ? `bar ${from}` : `bars ${from} to ${to}`} is not a run of bars in the project, which has bars 1 to 2.`;
    expect(() => plan({ bars: { startBar: 0, endBar: 1 } })).toThrow(words(0, 1));
    expect(() => plan({ bars: { startBar: 2, endBar: 1 } })).toThrow(words(2, 1));
    expect(() => plan({ select: { startBar: 3, endBar: 3, startBeat: null, endBeat: null, pitches: "", how: "replace" } })).toThrow(words(3, 3));
  });

  it("refuses with the first thing wrong, in the order the parts are listed", () => {
    expect(() => plan({ track: "Keys", bars: { startBar: 9, endBar: 9 } })).toThrow('no track named "Keys"');
    expect(() => plan({ bars: { startBar: 9, endBar: 9 }, behindTrack: "Bass" })).toThrow("bar 9 is not a run of bars");
    expect(() => plan({ gridTicks: 480, behindTrack: "Bass" })).toThrow('say what to set for "Bass"');
    expect(() => plan({ behindTrack: "Keys", onOthers: true })).toThrow('no track named "Keys"');
  });

  it("refuses in full words", () => {
    expect(() => plan({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: "replace" } }, BASS)).toThrow(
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
    expectOnlyEscaped(refusal({ select: { startBar: 1, endBar: 1, startBeat: null, endBeat: null, pitches: "", how: "replace" } }, null));
    expectOnlyEscaped(planOdd({ track: ODD }).done.join(" "));
    expectOnlyEscaped(planOdd({ select: { clip: SYNTH_CLIP } }).done.join(" "));
    expectOnlyEscaped(planOdd({ behindTrack: ODD, onOthers: false }).done.join(" "));
    expectOnlyEscaped(refusal({ select: { startBar: 2, endBar: 2, startBeat: null, endBeat: null, pitches: "", how: "replace" } }));
    expectOnlyEscaped(refusal({ behindTrack: ODD }));
  });
});
