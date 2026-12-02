import { describe, expect, it } from "vitest";

import { NO_VIEW_CHANGE } from "../viewChange";
import { changeClipRequest, changeTrackRequest, copyBarsRequest, idsWithNames, mixTrackRequest, readRegionRequest, setAsideProposalsRequest, setNotesBehindRequest, setProjectRequest, setViewRequest, transformNotesRequest, writeNotesRequest } from "./toolRequests";

const refusalOf = (checked: object) => ("refusal" in checked ? checked.refusal : null);

describe("what read_region's input asks for", () => {
  it("is the range of bars it names", () => {
    expect(readRegionRequest({ start_bar: 2, end_bar: 5 })).toEqual({ request: { startBar: 2, endBar: 5 } });
  });

  it("is refused, quoting the input, unless both ends are bar numbers the core's bar count holds", () => {
    expect(refusalOf(readRegionRequest({ start_bar: 0, end_bar: 2 }))).toBe(
      'INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got {"start_bar":0,"end_bar":2}',
    );
    expect(refusalOf(readRegionRequest({ start_bar: 1, end_bar: 0x1_0000_0000 }))).not.toBeNull();
    expect(refusalOf(readRegionRequest({ start_bar: 1, end_bar: 0xffff_ffff }))).toBeNull();
    expect(refusalOf(readRegionRequest(undefined))).toBe("INVALID_INPUT: start_bar and end_bar must be whole numbers from 1, got undefined");
  });
});

describe("what write_notes' input asks for", () => {
  const WRITE = { track: "Synth", start_bar: 1, end_bar: 2, notes: "1.1.000 C4 1/4 v100", variation: "", extend: false };

  it("is the write it names, with no label for an empty or blank one, and whether to extend", () => {
    expect(writeNotesRequest(WRITE)).toEqual({
      request: { track: "Synth", startBar: 1, endBar: 2, notes: "1.1.000 C4 1/4 v100", variation: null, extend: false },
    });
    expect(writeNotesRequest({ ...WRITE, variation: "  " })).toMatchObject({ request: { variation: null } });
    expect(writeNotesRequest({ ...WRITE, variation: null, extend: undefined })).toMatchObject({ request: { variation: null, extend: false } });
  });

  it("trims a label, and keeps the extend it is given", () => {
    expect(writeNotesRequest({ ...WRITE, variation: " sparser ", extend: true })).toMatchObject({
      request: { variation: "sparser", extend: true },
    });
  });

  it("is refused when a field is not what it takes", () => {
    for (const wrong of [{ track: 3 }, { notes: null }, { start_bar: 0 }, { end_bar: 1.5 }, { variation: 2 }, { extend: "yes" }]) {
      expect(refusalOf(writeNotesRequest({ ...WRITE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: write_notes needs track \(text\)/);
    }
  });

  it("takes a field left out, or null, as one not in use", () => {
    expect(writeNotesRequest({ track: "Synth", start_bar: 1, end_bar: 2, notes: "1.1.000 C4 1/4 v100" })).toEqual({
      request: { track: "Synth", startBar: 1, endBar: 2, notes: "1.1.000 C4 1/4 v100", variation: null, extend: false },
    });
    expect(writeNotesRequest({ ...WRITE, variation: null })).toMatchObject({ request: { variation: null } });
  });
});

describe("what copy_bars' input asks for", () => {
  const COPY = { track: "Synth", every_track: false, from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 3, variation: "", extend: false };

  it("is the copy it names, on one track, with no label for an empty one", () => {
    expect(copyBarsRequest(COPY)).toEqual({
      request: { track: "Synth", fromStartBar: 1, fromEndBar: 4, toStartBar: 5, times: 3, variation: null, extend: false },
    });
  });

  it("is on no one track when every track is said outright, with a trimmed label and whether to extend", () => {
    expect(copyBarsRequest({ ...COPY, track: "", every_track: true, variation: " 2 ", extend: true })).toMatchObject({
      request: { track: null, variation: "2", extend: true },
    });
  });

  it("takes a field left out, or null, as one not in use", () => {
    expect(copyBarsRequest({ track: "Synth", from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 3 })).toEqual({
      request: { track: "Synth", fromStartBar: 1, fromEndBar: 4, toStartBar: 5, times: 3, variation: null, extend: false },
    });
    expect(copyBarsRequest({ every_track: true, from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 3 })).toMatchObject({
      request: { track: null, variation: null },
    });
    expect(copyBarsRequest({ ...COPY, track: null, every_track: true, variation: null })).toMatchObject({ request: { track: null, variation: null } });
  });

  it("is refused for a track left out without every track said, or a track named with it", () => {
    expect(refusalOf(copyBarsRequest({ ...COPY, track: "" }))).toMatch(/^INVALID_INPUT: copy_bars needs track \(its name\)/);
    expect(refusalOf(copyBarsRequest({ ...COPY, every_track: true }))).not.toBeNull();
    expect(refusalOf(copyBarsRequest({ ...COPY, every_track: "yes" }))).not.toBeNull();
  });

  it("is refused for no copies or more than a project has bars", () => {
    expect(refusalOf(copyBarsRequest({ ...COPY, times: 0 }))).not.toBeNull();
    expect(refusalOf(copyBarsRequest({ ...COPY, times: 999 }))).toBeNull();
    expect(refusalOf(copyBarsRequest({ ...COPY, times: 1000 }))).not.toBeNull();
  });
});

describe("what transform_notes' input asks for", () => {
  const UNUSED = { track: "", start_bar: 0, end_bar: 0, semitones: 0, step: "none", count: 0, velocity: 0, percent: 0 };
  const SELECTED = [{ clipId: 1, noteId: 2 }];

  it("is the operation over the bars of a track it names", () => {
    expect(transformNotesRequest({ ...UNUSED, target: "bars", track: "Synth", start_bar: 2, end_bar: 3, operation: "transpose", semitones: 7 }, [])).toEqual({
      request: { notes: null, track: "Synth", startBar: 2, endBar: 3, transform: { type: "transpose", semitones: 7 } },
    });
  });

  it("is the operation over a copy of the notes selected, whatever bars it also names", () => {
    const checked = transformNotesRequest({ ...UNUSED, target: "selection", track: "Synth", start_bar: 1, end_bar: 2, operation: "set_velocity", velocity: 90 }, SELECTED);
    expect(checked).toEqual({
      request: { notes: SELECTED, track: null, startBar: null, endBar: null, transform: { type: "setVelocity", velocity: 90 } },
    });
    expect("request" in checked && checked.request.notes).not.toBe(SELECTED);
  });

  it("takes a field left out, or null, as one not in use", () => {
    expect(transformNotesRequest({ target: "bars", track: "Synth", start_bar: 2, end_bar: 3, operation: "transpose", semitones: 7 }, [])).toEqual({
      request: { notes: null, track: "Synth", startBar: 2, endBar: 3, transform: { type: "transpose", semitones: 7 } },
    });
    expect(transformNotesRequest({ target: "selection", track: null, start_bar: null, operation: "shift_pad", count: -2, step: null }, SELECTED)).toEqual({
      request: { notes: SELECTED, track: null, startBar: null, endBar: null, transform: { type: "shiftPad", pads: -2 } },
    });
  });

  it("is refused, saying to name bars, when it is to act on the selection and nothing is selected", () => {
    expect(refusalOf(transformNotesRequest({ ...UNUSED, target: "selection", operation: "transpose", semitones: 1 }, []))).toBe(
      'INVALID_INPUT: nothing is selected, so there is no selection to transform. Use target "bars" with a track and a range of bars.',
    );
  });

  it("is refused, saying every operation, for a target or an operation it cannot make sense of", () => {
    for (const wrong of [{ target: "bars" }, { target: "everything" }, { operation: "transpose", semitones: 0 }, { operation: "tidy" }]) {
      expect(refusalOf(transformNotesRequest({ ...UNUSED, target: "selection", operation: "transpose", semitones: 1, ...wrong }, SELECTED)), JSON.stringify(wrong)).toMatch(
        /^INVALID_INPUT: transform_notes needs target .* operation with its own value: transpose with semitones/,
      );
    }
  });
});

describe("what set_project's input asks for", () => {
  const LEAVE = {
    length_bars: 0,
    cycle_start_bar: 0,
    cycle_end_bar: 0,
    cycle_start_beat: 0,
    cycle_end_beat: 0,
    tempo_bpm: 0,
    key_root: "unchanged",
    key_scale: "unchanged",
  };
  const LEFT = { lengthBars: null, cycleStartBar: null, cycleEndBar: null, cycleStartBeat: null, cycleEndBeat: null, tempoBpm: null, key: null, clearKey: false };
  const SCALES = [{ id: "major", name: "Major" }, { id: "minor", name: "Minor" }];

  it("is the settings it names, the rest left as they are", () => {
    expect(setProjectRequest({ ...LEAVE, length_bars: 8, tempo_bpm: 92.5 }, SCALES)).toEqual({ request: { ...LEFT, lengthBars: 8, tempoBpm: 92.5 } });
    expect(setProjectRequest({ ...LEAVE, cycle_start_bar: 3, cycle_end_bar: 3 }, SCALES)).toEqual({ request: { ...LEFT, cycleStartBar: 3, cycleEndBar: 3 } });
  });

  it("is a cycle in beats of its bars, a beat of 0 being the bar line or the whole bar", () => {
    expect(setProjectRequest({ ...LEAVE, cycle_start_bar: 4, cycle_end_bar: 4, cycle_start_beat: 3, cycle_end_beat: 4 }, SCALES)).toEqual({
      request: { ...LEFT, cycleStartBar: 4, cycleEndBar: 4, cycleStartBeat: 3, cycleEndBeat: 4 },
    });
    expect(setProjectRequest({ ...LEAVE, cycle_start_bar: 5, cycle_end_bar: 6, cycle_start_beat: 3 }, SCALES)).toEqual({
      request: { ...LEFT, cycleStartBar: 5, cycleEndBar: 6, cycleStartBeat: 3 },
    });
  });

  it("is refused for a cycle beat without the cycle bars, or one that is not a whole number from 1", () => {
    for (const wrong of [
      { cycle_start_beat: 3 },
      { cycle_end_beat: 2 },
      { cycle_start_bar: 4, cycle_end_bar: 4, cycle_start_beat: -2 },
      { cycle_start_bar: 4, cycle_end_bar: 4, cycle_end_beat: "4" },
    ]) {
      expect(refusalOf(setProjectRequest({ ...LEAVE, tempo_bpm: 90, ...wrong }, SCALES)), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_project needs/);
    }
  });

  it("is a key with its root counted from C, the project taken out of its key, or the key left", () => {
    expect(setProjectRequest({ ...LEAVE, key_root: "D#", key_scale: "minor" }, SCALES)).toEqual({ request: { ...LEFT, key: { root: 3, scale: "minor" } } });
    expect(setProjectRequest({ ...LEAVE, key_root: "none" }, SCALES)).toEqual({ request: { ...LEFT, clearKey: true } });
    expect(setProjectRequest({ length_bars: 2, key_root: null }, SCALES)).toEqual({ request: { ...LEFT, lengthBars: 2 } });
  });

  it("takes a field left out, or null, as one not in use", () => {
    expect(setProjectRequest({ tempo_bpm: 120 }, SCALES)).toEqual({ request: { ...LEFT, tempoBpm: 120 } });
    expect(setProjectRequest({ key_root: "none" }, SCALES)).toEqual({ request: { ...LEFT, clearKey: true } });
    expect(
      setProjectRequest({ length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: 120, key_root: null, key_scale: null }, SCALES),
    ).toEqual({ request: { ...LEFT, tempoBpm: 120 } });
  });

  it("is refused when it asks for nothing, or for one end of a cycle", () => {
    expect(refusalOf(setProjectRequest(LEAVE, SCALES))).toMatch(/^INVALID_INPUT: set_project needs at least one of length_bars/);
    expect(refusalOf(setProjectRequest({ ...LEAVE, cycle_start_bar: 2 }, SCALES))).toMatch(/^INVALID_INPUT: set_project needs/);
  });

  it("is refused in words that name the cycle's fields, never a loop", () => {
    const refusal = refusalOf(setProjectRequest(LEAVE, SCALES));
    expect(refusal).toContain("cycle_start_bar with cycle_end_bar");
    expect(refusal).not.toMatch(/loop/i);
  });

  it("is refused for a key it cannot make sense of", () => {
    for (const key of [{ key_root: "H", key_scale: "major" }, { key_root: "C" }, { key_root: "none", key_scale: "major" }, { key_scale: "major" }]) {
      expect(refusalOf(setProjectRequest({ ...LEAVE, ...key }, SCALES)), JSON.stringify(key)).toMatch(/^INVALID_INPUT: set_project needs/);
    }
  });

  it("is refused for a scale there is not, naming the ones there are, and takes any before they are known", () => {
    expect(refusalOf(setProjectRequest({ ...LEAVE, key_root: "C", key_scale: "lydian" }, SCALES))).toBe(
      'INVALID_INPUT: there is no scale "lydian". The scales are major, minor.',
    );
    expect(setProjectRequest({ ...LEAVE, key_root: "C", key_scale: "lydian" }, [])).toEqual({ request: { ...LEFT, key: { root: 0, scale: "lydian" } } });
  });
});

describe("what change_track's input asks for", () => {
  const UNUSED = { track: "", name: "", sound: "none" };
  const SOUNDS = [{ id: "synth", name: "Synth" }, { id: "drums", name: "Drum kit" }];

  it("is the change to the tracks it names, a name trimmed and an empty one left to be made", () => {
    expect(changeTrackRequest({ ...UNUSED, operation: "add", sound: "drums" }, SOUNDS)).toEqual({ request: { type: "add", name: null, sound: "drums" } });
    expect(changeTrackRequest({ ...UNUSED, operation: "rename", track: "Synth", name: " Lead " }, SOUNDS)).toEqual({ request: { type: "rename", track: "Synth", name: "Lead" } });
    expect(changeTrackRequest({ ...UNUSED, operation: "delete", track: "Synth" }, SOUNDS)).toEqual({ request: { type: "delete", track: "Synth" } });
  });

  it("takes a field left out, or null, as one not in use", () => {
    expect(changeTrackRequest({ operation: "add", sound: "drums" }, SOUNDS)).toEqual({ request: { type: "add", name: null, sound: "drums" } });
    expect(changeTrackRequest({ operation: "duplicate", track: "Synth", name: null, sound: null }, SOUNDS)).toEqual({
      request: { type: "duplicate", track: "Synth", name: null },
    });
  });

  it("is refused for an operation without what it acts on", () => {
    expect(refusalOf(changeTrackRequest({ ...UNUSED, operation: "rename", track: "Synth" }, SOUNDS))).toMatch(/^INVALID_INPUT: change_track needs operation/);
    expect(refusalOf(changeTrackRequest({ ...UNUSED, operation: "tidy" }, SOUNDS))).toMatch(/^INVALID_INPUT: change_track needs operation/);
  });

  it("is refused for a sound there is not, naming the ones there are, and takes any before they are known", () => {
    expect(refusalOf(changeTrackRequest({ ...UNUSED, operation: "set_sound", track: "Synth", sound: "harp" }, SOUNDS))).toBe(
      'INVALID_INPUT: there is no sound "harp". The sounds are synth (Synth), drums (Drum kit).',
    );
    expect(changeTrackRequest({ ...UNUSED, operation: "set_sound", track: "Synth", sound: "harp" }, [])).toEqual({
      request: { type: "setSound", track: "Synth", sound: "harp" },
    });
  });
});

describe("what change_clip's input asks for", () => {
  it("is a split of the clip a track plays in a bar, at that bar", () => {
    expect(changeClipRequest({ operation: "split", track: "Bass", bar: 9 })).toEqual({ request: { type: "split", track: "Bass", bar: 9 } });
    expect(changeClipRequest({ operation: "split", track: "Bass", bar: 9, name: "" })).toEqual({ request: { type: "split", track: "Bass", bar: 9 } });
  });

  it("is a rename of the clip a track plays in a bar, with the name trimmed", () => {
    expect(changeClipRequest({ operation: "rename", track: "Bass", bar: 5, name: "  Fill " })).toEqual({
      request: { type: "rename", track: "Bass", bar: 5, name: "Fill" },
    });
  });

  it("is a delete of the clip a track plays in a bar, its unused name left out", () => {
    expect(changeClipRequest({ operation: "delete", track: "Drums", bar: 9, name: "" })).toEqual({ request: { type: "delete", track: "Drums", bar: 9 } });
  });

  it("is a move of the clip a track plays in a bar to start at to_bar, its unused name left out", () => {
    expect(changeClipRequest({ operation: "move", track: "Bass", bar: 2, name: "", to_bar: 9 })).toEqual({
      request: { type: "move", track: "Bass", bar: 2, toBar: 9, toTrack: null },
    });
  });

  it("is a move to another track when to_track names one, and along its own track when to_track is empty", () => {
    expect(changeClipRequest({ operation: "move", track: "Bass", bar: 5, name: "", to_bar: 5, to_track: "Lead" })).toEqual({
      request: { type: "move", track: "Bass", bar: 5, toBar: 5, toTrack: "Lead" },
    });
    expect(changeClipRequest({ operation: "move", track: "Bass", bar: 5, name: "", to_bar: 9, to_track: "  " })).toEqual({
      request: { type: "move", track: "Bass", bar: 5, toBar: 9, toTrack: null },
    });
  });

  it("is a duplicate of the clip a track plays in a bar, straight after it when to_bar is 0 or to start at to_bar", () => {
    expect(changeClipRequest({ operation: "duplicate", track: "Bass", bar: 2, name: "", to_bar: 0 })).toEqual({
      request: { type: "duplicate", track: "Bass", bar: 2, toBar: null },
    });
    expect(changeClipRequest({ operation: "duplicate", track: "Bass", bar: 2, name: "", to_bar: 9 })).toEqual({
      request: { type: "duplicate", track: "Bass", bar: 2, toBar: 9 },
    });
  });

  it("is a split, rename or delete with to_bar left out when it is not in use", () => {
    expect(changeClipRequest({ operation: "split", track: "Bass", bar: 9, name: "", to_bar: 0 })).toEqual({ request: { type: "split", track: "Bass", bar: 9 } });
  });

  it("is refused for an operation without what it acts on, or a bar that is not a whole number from 1", () => {
    const malformed = [
      null,
      { operation: "delete", track: "", bar: 9, name: "" },
      { operation: "delete", track: "Drums", bar: 0, name: "" },
      { operation: "delete", track: "Drums", name: "" },
      { operation: "split", track: "", bar: 9 },
      { operation: "split", track: "Bass", bar: 0 },
      { operation: "split", track: "Bass", bar: 2.5 },
      { operation: "split", track: "Bass" },
      { operation: "move", track: "Bass", bar: 2, name: "", to_bar: 0 },
      { operation: "move", track: "Bass", bar: 0, name: "", to_bar: 9 },
      { operation: "move", track: "Bass", bar: 2, name: "", to_bar: 1.5 },
      { operation: "move", track: "", bar: 2, name: "", to_bar: 9 },
      { operation: "duplicate", track: "Bass", bar: 0, name: "", to_bar: 0 },
      { operation: "duplicate", track: "Bass", bar: 2, name: "", to_bar: -1 },
      { operation: "merge", track: "Bass", bar: 9 },
      { operation: "rename", track: "Bass", bar: 5, name: "" },
      { operation: "rename", track: "Bass", bar: 5, name: "   " },
      { operation: "rename", track: "Bass", bar: 0, name: "Fill" },
      { operation: "rename", track: "", bar: 5, name: "Fill" },
    ];
    for (const input of malformed) expect(refusalOf(changeClipRequest(input)), JSON.stringify(input)).toMatch(/^INVALID_INPUT: change_clip needs operation/);
  });
});

describe("a list of what the core has, for the model", () => {
  it("says each one's word with its name", () => {
    expect(idsWithNames([{ id: "major", name: "Major" }, { id: "dorian", name: "Dorian" }])).toBe("major (Major), dorian (Dorian)");
  });
});

describe("what mix_track's input asks for", () => {
  const LEAVE = { track: "Synth", muted: "unchanged", soloed: "unchanged", volume: -1 };

  it("is the switches and the volume it names, the rest left as they are", () => {
    expect(mixTrackRequest({ ...LEAVE, muted: "on", soloed: "off" })).toEqual({ request: { track: "Synth", muted: true, soloed: false, volumePercent: null } });
    expect(mixTrackRequest({ ...LEAVE, volume: 0 })).toEqual({ request: { track: "Synth", muted: null, soloed: null, volumePercent: 0 } });
  });

  it("takes a field left out, or null, as one not in use", () => {
    expect(mixTrackRequest({ track: "Synth", volume: 50 })).toEqual({ request: { track: "Synth", muted: null, soloed: null, volumePercent: 50 } });
    expect(mixTrackRequest({ track: "Synth", muted: "on" })).toEqual({ request: { track: "Synth", muted: true, soloed: null, volumePercent: null } });
    expect(mixTrackRequest({ track: "Synth", muted: null, soloed: "off", volume: null })).toEqual({
      request: { track: "Synth", muted: null, soloed: false, volumePercent: null },
    });
  });

  it("leaves a volume past the top of the fader to the core, up to what its field can carry", () => {
    expect(mixTrackRequest({ ...LEAVE, volume: 255 })).toMatchObject({ request: { volumePercent: 255 } });
    expect(refusalOf(mixTrackRequest({ ...LEAVE, volume: 256 }))).toMatch(/^INVALID_INPUT: mix_track needs track/);
  });

  it("is refused when it asks for nothing, names no track, or a switch says some other word", () => {
    for (const wrong of [{}, { track: " ", muted: "on" }, { muted: "maybe" }, { volume: -2 }, { volume: 1.5 }]) {
      expect(refusalOf(mixTrackRequest({ ...LEAVE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: mix_track needs track/);
    }
  });
});

describe("what set_view's input asks for", () => {
  const LEAVE = { track: "", grid: "unchanged", show_start_bar: 0, show_end_bar: 0, select: "unchanged", select_start_bar: 0, select_end_bar: 0 };

  it("is the view it names, the rest left as it is", () => {
    expect(setViewRequest({ ...LEAVE, track: "Bass", grid: "1/8" })).toEqual({ request: { ...NO_VIEW_CHANGE, track: "Bass", gridTicks: 480 } });
    expect(setViewRequest({ ...LEAVE, show_start_bar: 5, show_end_bar: 8 })).toEqual({ request: { ...NO_VIEW_CHANGE, bars: { startBar: 5, endBar: 8 } } });
  });

  it("takes a field left out, or null, as one not in use", () => {
    expect(setViewRequest({ track: "Bass" })).toEqual({ request: { ...NO_VIEW_CHANGE, track: "Bass" } });
    expect(setViewRequest({ track: "Bass", grid: null, select: null, show_start_bar: null })).toEqual({ request: { ...NO_VIEW_CHANGE, track: "Bass" } });
  });

  it("selects nothing, or the notes in bars only with select \"bars\"", () => {
    expect(setViewRequest({ ...LEAVE, select: "none" })).toEqual({ request: { ...NO_VIEW_CHANGE, select: "none" } });
    expect(setViewRequest({ ...LEAVE, select: "bars", select_start_bar: 2, select_end_bar: 2 })).toEqual({
      request: { ...NO_VIEW_CHANGE, select: { startBar: 2, endBar: 2, pitches: "" } },
    });
  });

  it("selects the clip playing in a bar with select \"clip\", the bar in select_start_bar alone", () => {
    expect(setViewRequest({ ...LEAVE, track: "Bass", select: "clip", select_start_bar: 3 })).toEqual({
      request: { ...NO_VIEW_CHANGE, track: "Bass", select: { clipAtBar: 3 } },
    });
  });

  it("selects the notes named in select_notes with select \"notes\", the lines as given so the core counts them as Claude did", () => {
    expect(setViewRequest({ ...LEAVE, select: "notes", select_notes: "\n 3.2.240 C5\n5.1.000 snare \n" })).toEqual({
      request: { ...NO_VIEW_CHANGE, select: { namedNotes: "\n 3.2.240 C5\n5.1.000 snare \n" } },
    });
  });

  it("is refused for select \"notes\" naming none or with bars, and for select_notes with any other select", () => {
    for (const wrong of [
      { select: "notes" },
      { select: "notes", select_notes: "  " },
      { select: "notes", select_notes: "3.2.240 C5", select_start_bar: 3, select_end_bar: 3 },
      { select: "notes", select_notes: 3 },
      { select_notes: "3.2.240 C5" },
      { select: "none", select_notes: "3.2.240 C5" },
      { select: "bars", select_start_bar: 3, select_end_bar: 3, select_notes: "3.2.240 C5" },
      { select: "clip", select_start_bar: 3, select_notes: "3.2.240 C5" },
    ]) {
      expect(refusalOf(setViewRequest({ ...LEAVE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_view takes at least one of track/);
    }
  });

  it("selects only the pitches or pads named in select_pitches with select \"bars\", passing them to the core as given", () => {
    expect(setViewRequest({ ...LEAVE, select: "bars", select_start_bar: 1, select_end_bar: 4, select_pitches: "closed-hat, open-hat" })).toEqual({
      request: { ...NO_VIEW_CHANGE, select: { startBar: 1, endBar: 4, pitches: "closed-hat, open-hat" } },
    });
  });

  it("is refused for select_pitches with any select but \"bars\", or not given as text", () => {
    for (const wrong of [
      { select_pitches: "closed-hat" },
      { select: "none", select_pitches: "closed-hat" },
      { select: "clip", select_start_bar: 3, select_pitches: "closed-hat" },
      { select: "notes", select_notes: "3.2.240 C5", select_pitches: "C5" },
      { select: "bars", select_start_bar: 3, select_end_bar: 3, select_pitches: 3 },
    ]) {
      const refusal = refusalOf(setViewRequest({ ...LEAVE, ...wrong }));
      expect(refusal, JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_view takes at least one of track/);
      expect(refusal, JSON.stringify(wrong)).toContain('select_pitches is "" unless select is "bars"');
    }
  });

  it("is refused for a clip with no bar, with an end bar, or a bar that is not a whole number from 1", () => {
    for (const wrong of [
      { select: "clip" },
      { select: "clip", select_start_bar: 3, select_end_bar: 4 },
      { select: "clip", select_start_bar: -1 },
      { select: "clip", select_start_bar: 2.5 },
    ]) {
      expect(refusalOf(setViewRequest({ ...LEAVE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_view takes at least one of track/);
    }
  });

  it("is refused for bars to select with select left as it is, or with a choice it has not got", () => {
    for (const wrong of [
      { select_start_bar: 1, select_end_bar: 2 },
      { select: null, select_start_bar: 2 },
      { select: "none", select_end_bar: 2 },
      { select: "all", select_start_bar: 1, select_end_bar: 1 },
    ]) {
      expect(refusalOf(setViewRequest({ ...LEAVE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_view takes at least one of track/);
    }
  });

  it("is refused for bars to select out of order or with one end", () => {
    for (const wrong of [
      { select: "bars", select_start_bar: 3, select_end_bar: 2 },
      { select: "bars", select_start_bar: 2 },
      { select: "bars", select_end_bar: 2 },
    ]) {
      expect(refusalOf(setViewRequest({ ...LEAVE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_view takes at least one of track/);
    }
  });

  it("is refused when it asks for nothing, for bars out of order or with one end, or bars to select without \"bars\"", () => {
    for (const wrong of [
      {},
      { track: null, grid: null, select: null },
      { show_start_bar: 3, show_end_bar: 2 },
      { show_start_bar: 3 },
      { select: "none", select_start_bar: 1, select_end_bar: 2 },
      { select: "bars" },
      { grid: "1/3" },
      { select: "all" },
    ]) {
      expect(refusalOf(setViewRequest({ ...LEAVE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_view takes at least one of track/);
    }
  });
});

describe("what set_notes_behind's input asks for", () => {
  const LEAVE = { all: "unchanged", track: "", on_others: "unchanged", others_here: "unchanged" };

  it("is the switch for all tracks, or a track's own two, the rest left as they are", () => {
    expect(setNotesBehindRequest({ ...LEAVE, all: "off" })).toEqual({ request: { ...NO_VIEW_CHANGE, behindAll: false } });
    expect(setNotesBehindRequest({ ...LEAVE, track: "Bass", others_here: "on" })).toEqual({
      request: { ...NO_VIEW_CHANGE, behindTrack: "Bass", othersHere: true },
    });
  });

  it("takes a field left out, or null, as one not in use", () => {
    expect(setNotesBehindRequest({ all: "on" })).toEqual({ request: { ...NO_VIEW_CHANGE, behindAll: true } });
    expect(setNotesBehindRequest({ track: "Bass", on_others: "off" })).toEqual({ request: { ...NO_VIEW_CHANGE, behindTrack: "Bass", onOthers: false } });
    expect(setNotesBehindRequest({ all: null, track: "Bass", on_others: "on", others_here: null })).toEqual({
      request: { ...NO_VIEW_CHANGE, behindTrack: "Bass", onOthers: true },
    });
  });

  it("is refused when it asks for nothing, when a track's switch has no track, or a track is named with no switch", () => {
    for (const wrong of [{}, { on_others: "on" }, { all: "on", track: "Bass" }, { all: "maybe" }]) {
      expect(refusalOf(setNotesBehindRequest({ ...LEAVE, ...wrong })), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_notes_behind needs at least one of all/);
    }
  });
});

describe("what set_aside_proposals' input asks for", () => {
  it("is the list, or the proposal it names to bring back", () => {
    expect(setAsideProposalsRequest({ operation: "list", proposal: 0 })).toEqual({ request: { operation: "list" } });
    expect(setAsideProposalsRequest({ operation: "bring_back", proposal: 7 })).toEqual({ request: { operation: "bring_back", proposal: 7 } });
  });

  it("takes a proposal left out, or null, as one not in use", () => {
    expect(setAsideProposalsRequest({ operation: "list" })).toEqual({ request: { operation: "list" } });
    expect(setAsideProposalsRequest({ operation: "list", proposal: null })).toEqual({ request: { operation: "list" } });
  });

  it("brings back only a proposal number its field can carry", () => {
    expect(setAsideProposalsRequest({ operation: "bring_back", proposal: 0xffff_ffff })).toMatchObject({ request: { proposal: 0xffff_ffff } });
    expect(refusalOf(setAsideProposalsRequest({ operation: "bring_back", proposal: 0x1_0000_0000 }))).not.toBeNull();
  });

  it("is refused for no operation, one it does not know, a proposal that is not a number from 1, or a proposal named with the list", () => {
    for (const wrong of [
      {},
      { proposal: 7 },
      { operation: "forget", proposal: 7 },
      { operation: "bring_back" },
      { operation: "bring_back", proposal: 0 },
      { operation: "bring_back", proposal: -3 },
      { operation: "bring_back", proposal: 2.5 },
      { operation: "bring_back", proposal: "7" },
      { operation: "list", proposal: 7 },
    ]) {
      expect(refusalOf(setAsideProposalsRequest(wrong)), JSON.stringify(wrong)).toMatch(/^INVALID_INPUT: set_aside_proposals needs operation/);
    }
    expect(refusalOf(setAsideProposalsRequest(undefined))).toMatch(/^INVALID_INPUT: set_aside_proposals needs operation/);
  });
});
