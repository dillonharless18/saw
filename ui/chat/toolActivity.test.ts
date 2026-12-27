import { describe, expect, it } from "vitest";

import type { ToolCall } from "../model/provider";
import { describeToolCall, isListedAsAStep, stepWorded } from "./toolActivity";

const call = (name: string, input: unknown): ToolCall => ({ id: "t1", name, input });

describe("what the panel says Claude is doing while a tool runs", () => {
  it("names the bars Claude reads", () => {
    expect(describeToolCall(call("read_region", { start_bar: 1, end_bar: 4 }))).toBe("Reading bars 1 to 4…");
  });

  it("names the track and the bars Claude writes", () => {
    expect(describeToolCall(call("write_notes", { track: "Drums", start_bar: 9, end_bar: 16, notes: "" }))).toBe(
      "Writing Drums, bars 9 to 16…",
    );
  });

  it("names the track or the master whose plugins Claude restarts", () => {
    expect(describeToolCall(call("restart_plugin", { track: "Vocal Guide" }))).toBe("Restarting the plugins on Vocal Guide…");
    expect(stepWorded(call("restart_plugin", { track: "" }), "done")).toBe("Restarted the plugins on Master");
    expect(stepWorded(call("restart_plugin", { track: "Keys" }), "refused")).toBe("Couldn't restart the plugins on Keys");
    expect(describeToolCall(call("check_lyric_stress", { track: "Vocals" }))).toBe("Checking the stress of the words on Vocals…");
    expect(describeToolCall(call("voice_chords", { track: "Keys" }))).toBe("Voicing the chords on Keys…");
    expect(stepWorded(call("suggest_substitutions", { track: "Keys" }), "done")).toBe("Found chords to stand in on Keys");
    expect(stepWorded(call("rewrite_chords", { track: "Keys" }), "done")).toBe("Rewrote the chords on Keys");
    expect(stepWorded(call("chart_in_numbers", { track: "Keys" }), "done")).toBe("Read the chords on Keys as numbers");
    expect(describeToolCall(call("write_from_numbers", { track: "Keys" }))).toBe("Writing chords from numbers on Keys…");
    expect(describeToolCall(call("check_mix", { start_bar: 0, end_bar: 0, target: "streaming" }))).toBe("Checking the mix…");
    expect(stepWorded(call("find_schemata", { melody_track: "Lead", bass_track: "Bass" }), "done")).toBe("Looked for galant schemata on Lead over Bass");
    expect(describeToolCall(call("insert_schema", { schema: "prinner", melody_track: "Piano", bass_track: "Piano" }))).toBe("Writing a Prinner on Piano…");
    expect(describeToolCall(call("insert_schema", { schema: "romanesca_pachelbel", melody_track: "Lead", bass_track: "Bass" }))).toBe("Writing a Romanesca (the Pachelbel kind) on Lead over Bass…");
    expect(stepWorded(call("check_mix", { start_bar: 5, end_bar: 8, target: "k14" }), "done")).toBe("Checked the mix, bars 5 to 8");
  });

  it("says what Claude asked, not an outcome, for a step the user can still refuse", () => {
    expect(describeToolCall(call("save_lens", { operation: "delete", name: "Jazz-metal" }))).toBe(`Asking to delete your saved lens "Jazz-metal"…`);
    expect(stepWorded(call("save_lens", { operation: "delete", name: "Jazz-metal" }), "done")).toBe(`Asked to delete your saved lens "Jazz-metal"`);
    expect(stepWorded(call("export_track", { track: "Vocal Guide" }), "done")).toBe("Asked where to save Vocal Guide as MIDI");
    expect(stepWorded(call("export_track", { track: "Vocal Guide" }), "refused")).toBe("Couldn't ask where to save Vocal Guide as MIDI");
    expect(stepWorded(call("set_the_tone", { operation: "start" }), "done")).toBe("Asked you to pick example songs for The tone");
    expect(describeToolCall(call("change_clip", { operation: "import", track: "", bar: 3 }))).toBe("Asking you to pick audio to import at bar 3…");
    expect(stepWorded(call("change_clip", { operation: "import", track: "Vox", bar: 5 }), "done")).toBe("Asked you to pick audio to import at bar 5 onto Vox");
  });

  it("names the plugin whose controls Claude reads by its place and track", () => {
    expect(describeToolCall(call("plugin_controls", { track: "Keys", place: 0, words: "" }))).toBe("Reading the controls of the instrument on Keys…");
    expect(stepWorded(call("plugin_controls", { track: "Keys", place: 2, words: "filter" }), "done")).toBe("Read the controls of effect 2 on Keys");
    expect(describeToolCall(call("change_track", { operation: "set_plugin_controls", track: "Keys", amount: 0, controls: "Cutoff 800" }))).toBe("Setting the controls of the instrument on Keys…");
    expect(stepWorded(call("change_track", { operation: "set_plugin_controls", track: "Keys", amount: 2, controls: "Mix 40" }), "done")).toBe("Set the controls of effect 2 on Keys");
  });

  it("names Master for an effect operation on the master's effects, and the track otherwise", () => {
    expect(describeToolCall(call("change_track", { operation: "add_effect", track: "", plugin: "au:aufx:Echo:ACME" }))).toBe("Adding an effect to Master…");
    expect(stepWorded(call("change_track", { operation: "effect_off", track: "", amount: 2 }), "done")).toBe("Switched off effect 2 on Master");
    expect(stepWorded(call("change_track", { operation: "remove_effect", track: "", amount: 1 }), "done")).toBe("Removed effect 1 from Master");
    expect(describeToolCall(call("change_track", { operation: "move_effect", track: "", amount: 1, name: "" }))).toBe("Moving effect 1 from Master to Master…");
    expect(describeToolCall(call("change_track", { operation: "effect_on", track: "Keys", amount: 1 }))).toBe("Switching on effect 1 on Keys…");
  });

  it("says Claude is asking the user, and how many questions", () => {
    expect(describeToolCall(call("ask_user", { questions: [{}] }))).toBe("Asking you a question…");
    expect(stepWorded(call("ask_user", { questions: [{}, {}] }), "done")).toBe("Asked you 2 questions");
    expect(stepWorded(call("ask_user", { questions: "none" }), "refused")).toBe("Couldn't ask you a question");
  });

  it("says Claude is updating its checklist, and keeps that out of the step list, since the checklist shows it", () => {
    expect(describeToolCall(call("update_checklist", { title: "Verse", steps: [] }))).toBe("Updating the checklist…");
    expect(isListedAsAStep(call("update_checklist", {}))).toBe(false);
    expect(isListedAsAStep(call("ask_user", {}))).toBe(true);
  });

  it("names one bar as one bar", () => {
    expect(describeToolCall(call("write_notes", { track: "Bass", start_bar: 3, end_bar: 3, notes: "" }))).toBe("Writing Bass, bar 3…");
    expect(describeToolCall(call("read_region", { start_bar: 2, end_bar: 2 }))).toBe("Reading bar 2…");
  });

  it("says a transform of the selection changes the selected notes", () => {
    expect(describeToolCall(call("transform_notes", { target: "selection", start_bar: null }))).toBe("Changing the selected notes…");
  });

  it("names the track and bars of a transform of bars", () => {
    expect(describeToolCall(call("transform_notes", { target: "bars", track: "Keys", start_bar: 2, end_bar: 3 }))).toBe(
      "Changing Keys, bars 2 to 3…",
    );
  });

  it("names a transform saved in a chat before it took a list of operations as it names one now", () => {
    const savedBefore = { target: "bars", track: "Keys", start_bar: 2, end_bar: 3, operation: "transpose", semitones: 7 };
    const now = { target: "bars", track: "Keys", start_bar: 2, end_bar: 3, operations: [{ operation: "transpose", semitones: 7 }], extend: false };

    expect(describeToolCall(call("transform_notes", savedBefore))).toBe(describeToolCall(call("transform_notes", now)));
  });

  const copies = (input: Record<string, unknown>) =>
    describeToolCall(call("copy_bars", { track: "", every_track: true, from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 1, ...input }));

  it("names one bar copied once on every track", () => {
    expect(copies({ from_end_bar: 1, to_start_bar: 2 })).toBe("Copying bar 1 to bar 2…");
  });

  it("names a range of bars copied, and how many times when it is more than once", () => {
    expect(copies({ times: 3 })).toBe("Copying bars 1 to 4 to bar 5, 3 times…");
  });

  it("names the track copied on, as one track unless every track is asked for outright", () => {
    expect(copies({ track: "Bass", every_track: false })).toBe("Copying bars 1 to 4 of Bass to bar 5…");
    expect(copies({ track: "Bass", every_track: undefined })).toBe("Copying bars 1 to 4 of Bass to bar 5…");
  });

  const tracks = (input: Record<string, unknown>) =>
    describeToolCall(call("change_track", { operation: "add", track: "", name: "", sound: "none", amount: 0, ...input }));

  it("names the track added, by its name or else by its sound", () => {
    expect(tracks({ sound: "bass" })).toBe("Adding a bass track…");
    expect(tracks({ sound: "audio" })).toBe("Adding an audio track…");
    expect(tracks({ name: "Keys", sound: "synth" })).toBe("Adding a track called Keys…");
  });

  it("names the track changed by every other change of a track", () => {
    expect(tracks({ operation: "duplicate", track: "Bass" })).toBe("Duplicating Bass…");
    expect(tracks({ operation: "rename", track: "Bass", name: "Low end" })).toBe("Renaming Bass to Low end…");
    expect(tracks({ operation: "delete", track: "Bass" })).toBe("Deleting Bass…");
    expect(tracks({ operation: "set_sound", track: "Bass", sound: "synth" })).toBe("Changing the sound of Bass to synth…");
    expect(tracks({ operation: "set_glide", track: "Bass", amount: 40 })).toBe("Setting the glide on Bass…");
    expect(tracks({ operation: "sing" })).toBe("Changing the tracks…");
  });

  const clips = (input: Record<string, unknown>) =>
    describeToolCall(
      call("change_clip", { track: "Bass", bar: 5, name: "", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "", ...input }),
    );

  it("names the track and bar of the clip each change of a clip picks", () => {
    expect(clips({ operation: "split" })).toBe("Splitting the Bass clip at bar 5…");
    expect(clips({ operation: "rename", name: "Verse" })).toBe("Renaming the Bass clip in bar 5 to Verse…");
    expect(clips({ operation: "delete" })).toBe("Deleting the Bass clip in bar 5…");
    expect(clips({ operation: "move", to_bar: 9 })).toBe("Moving the Bass clip in bar 5 to bar 9…");
    expect(clips({ operation: "move", to_bar: 5, to_track: "Synth" })).toBe("Moving the Bass clip in bar 5 to bar 5 on Synth…");
    expect(clips({ operation: "duplicate", to_bar: 9 })).toBe("Copying the Bass clip in bar 5 to bar 9…");
    expect(clips({ operation: "duplicate" })).toBe("Copying the Bass clip in bar 5 to just after it…");
    expect(clips({ operation: "sing" })).toBe("Changing the clips…");
  });

  const point = { at: "1", value: 0, bend: 0 };

  it("names the curve written or removed, by its setting and track", () => {
    expect(tracks({ operation: "set_curve", track: "Bass", setting: "volume", points: [point] })).toBe("Writing points on the volume curve of Bass…");
    expect(tracks({ operation: "set_curve", track: "Bass", setting: "pan", points: [point] })).toBe("Writing points on the pan curve of Bass…");
    expect(tracks({ operation: "set_curve", track: "Bass", name: "Reverb", setting: "send", points: [point] })).toBe(
      "Writing points on the curve of the send from Bass to the bus Reverb…",
    );
    expect(tracks({ operation: "set_curve", setting: "master_volume", points: [point] })).toBe("Writing points on the Master volume curve…");
    expect(tracks({ operation: "set_curve", track: "Bass", setting: "volume", points: [] })).toBe("Removing the volume curve of Bass…");
    expect(tracks({ operation: "set_curve", track: "Bass", setting: "none", points: [point] })).toBe("Writing points on the curve of Bass…");
    expect(stepWorded(call("change_track", { operation: "set_curve", track: "Bass", setting: "volume", points: [point] }), "done")).toBe(
      "Wrote points on the volume curve of Bass",
    );
  });

  it("names the curve whose point changes or goes", () => {
    const moved = { at: "2", value: 50, bend: 0 };
    expect(tracks({ operation: "change_point", track: "Bass", setting: "pan", points: [point, moved] })).toBe("Changing a point on the pan curve of Bass…");
    expect(tracks({ operation: "change_point", track: "Bass", setting: "pan", points: [point] })).toBe("Deleting a point on the pan curve of Bass…");
    expect(stepWorded(call("change_track", { operation: "change_point", setting: "master_volume", points: [point] }), "refused")).toBe(
      "Couldn't delete a point on the Master volume curve",
    );
  });

  it("names the clip looped, and how far, or unlooped", () => {
    expect(clips({ operation: "loop", end_bar: 12 })).toBe("Looping the Bass clip in bar 5 up to bar 12…");
    expect(clips({ operation: "unloop" })).toBe("Stopping the repeats of the Bass clip in bar 5…");
    expect(stepWorded(call("change_clip", { operation: "loop", track: "Bass", bar: 5, end_bar: 12 }), "done")).toBe(
      "Looped the Bass clip in bar 5 up to bar 12",
    );
  });

  it("names the bars a clip is resized to, or made over", () => {
    expect(clips({ operation: "resize", start_bar: 3, end_bar: 8 })).toBe("Resizing the Bass clip in bar 5 to bars 3 to 8…");
    expect(clips({ operation: "resize", start_bar: 3 })).toBe("Resizing the Bass clip in bar 5 to start at bar 3…");
    expect(clips({ operation: "resize", end_bar: 8 })).toBe("Resizing the Bass clip in bar 5 to end at bar 8…");
    expect(clips({ operation: "create", bar: 0, start_bar: 1, end_bar: 8 })).toBe("Making a Bass clip over bars 1 to 8…");
  });

  it("names the variation picked, and its track", () => {
    expect(describeToolCall(call("pick_variation", { track: "Bass", variation: "B" }))).toBe("Picking variation B for Bass…");
    expect(describeToolCall(call("pick_variation", { track: "", variation: "B" }))).toBe("Picking variation B…");
  });

  it("names the proposal brought back", () => {
    expect(describeToolCall(call("set_aside_proposals", { operation: "list", proposal: 0 }))).toBe("Looking at the proposals set aside…");
    expect(describeToolCall(call("set_aside_proposals", { operation: "bring_back", proposal: 3 }))).toBe("Bringing back a proposal set aside…");
  });

  it("says the project or the view is changing", () => {
    expect(describeToolCall(call("set_project", {}))).toBe("Changing the project…");
    expect(describeToolCall(call("set_view", {}))).toBe("Changing the view…");
    expect(describeToolCall(call("set_notes_behind", {}))).toBe("Changing the view…");
  });

  it("names the track whose mix is set", () => {
    expect(describeToolCall(call("mix_track", { track: "Bass" }))).toBe("Setting how Bass is heard…");
  });

  it("names a tool it does not know", () => {
    expect(describeToolCall(call("play", {}))).toBe("Using play…");
    expect(describeToolCall(call("toString", {}))).toBe("Using toString…");
  });

  const lyricsList = (input: Record<string, unknown>) => call("lyrics_list", { operation: "list", card: -1, version: -1, ...input });

  it("says Claude reads the Lyrics list", () => {
    expect(describeToolCall(lyricsList({}))).toBe("Reading the Lyrics list…");
    expect(stepWorded(lyricsList({}), "done")).toBe("Read the Lyrics list");
  });

  it("says whether Claude reads the current lyrics or a version of them by its number", () => {
    expect(describeToolCall(lyricsList({ operation: "read", card: 2 }))).toBe("Reading the current lyrics…");
    expect(describeToolCall(lyricsList({ operation: "read", card: 2, version: 0 }))).toBe("Reading a version of the lyrics…");
    expect(describeToolCall(lyricsList({ operation: "read", card: 2, version: 3 }))).toBe("Reading a version of the lyrics…");
    expect(stepWorded(lyricsList({ operation: "read", card: 2 }), "done")).toBe("Read the current lyrics");
    expect(stepWorded(lyricsList({ operation: "read", card: 2, version: 3 }), "refused")).toBe("Couldn't read a version of the lyrics");
  });

  it("says Claude makes an earlier version of the lyrics current, and when it couldn't", () => {
    const makeCurrent = lyricsList({ operation: "make_current", card: 2, version: 1 });
    expect(describeToolCall(makeCurrent)).toBe("Making an earlier version of the lyrics current…");
    expect(stepWorded(makeCurrent, "done")).toBe("Made an earlier version of the lyrics current");
    expect(stepWorded(makeCurrent, "refused")).toBe("Couldn't make an earlier version of the lyrics current");
  });

  it("says Claude reads the Lyrics list for an operation it does not know", () => {
    expect(describeToolCall(lyricsList({ operation: "sing" }))).toBe("Reading the Lyrics list…");
  });

  it("describes a call that came with no input", () => {
    expect(describeToolCall(call("set_project", null))).toBe("Changing the project…");
  });
});

describe("what the step list says Claude did", () => {
  it.each([
    [call("read_region", { start_bar: 1, end_bar: 4 }), "Read bars 1 to 4"],
    [call("write_notes", { track: "Drums", start_bar: 1, end_bar: 16, notes: "" }), "Wrote Drums, bars 1 to 16"],
    [call("write_notes", { track: "Drums", start_bar: 1, end_bar: 16, notes: "", variation: "" }), "Wrote Drums, bars 1 to 16"],
    [call("write_notes", { track: "Pluck", start_bar: 89, end_bar: 96, notes: "", variation: "background" }), "Wrote Pluck, bars 89 to 96 (background)"],
    [call("copy_bars", { track: "Bass", every_track: false, from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 1, variation: "sparse" }), "Copied bars 1 to 4 of Bass to bar 5 (sparse)"],
    [call("transform_notes", { target: "selection" }), "Changed the selected notes"],
    [call("copy_bars", { track: "Bass", every_track: false, from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 1 }), "Copied bars 1 to 4 of Bass to bar 5"],
    [call("copy_bars", { track: "Bass", to_track: "Synth", every_track: false, from_start_bar: 1, from_end_bar: 4, to_start_bar: 1, times: 1 }), "Copied bars 1 to 4 of Bass to Synth at bar 1"],
    [call("copy_bars", { source: "selection", track: "", to_track: "", to_start_bar: 6, times: 2 }), "Copied the selected notes at bar 6, 2 times"],
    [call("copy_bars", { source: "selection", track: "", to_track: "Toms", to_start_bar: 0, times: 1 }), "Copied the selected notes to Toms straight after them"],
    [call("set_project", {}), "Changed the project"],
    [call("change_track", { operation: "add", sound: "bass", name: "" }), "Added a bass track"],
    [call("change_track", { operation: "duplicate", track: "Keys" }), "Duplicated Keys"],
    [call("change_track", { operation: "rename", track: "Keys", name: "Piano" }), "Renamed Keys to Piano"],
    [call("change_track", { operation: "delete", track: "Keys" }), "Deleted Keys"],
    [call("change_track", { operation: "set_glide", track: "Bass" }), "Set the glide on Bass"],
    [call("change_clip", { operation: "split", track: "Bass", bar: 5 }), "Split the Bass clip at bar 5"],
    [call("change_clip", { operation: "move", track: "Bass", bar: 5, to_bar: 9, to_track: "" }), "Moved the Bass clip in bar 5 to bar 9"],
    [call("change_clip", { operation: "resize", track: "Bass", bar: 5, start_bar: 5, end_bar: 8 }), "Resized the Bass clip in bar 5 to bars 5 to 8"],
    [call("change_clip", { operation: "create", track: "Bass", start_bar: 1, end_bar: 4 }), "Made a Bass clip over bars 1 to 4"],
    [call("mix_track", { track: "Bass" }), "Set how Bass is heard"],
    [call("set_view", {}), "Changed the view"],
    [call("pick_variation", { variation: 2, track: "" }), "Picked variation 2"],
    [call("set_aside_proposals", { operation: "bring_back" }), "Brought back a proposal set aside"],
    [call("set_aside_proposals", { operation: "list" }), "Looked at the proposals set aside"],
    [call("hum", {}), "Used hum"],
  ])("says %j was done", (done, words) => {
    expect(stepWorded(done, "done")).toBe(words);
  });

  it.each([
    [call("read_region", { start_bar: 1, end_bar: 4 }), "Couldn't read bars 1 to 4"],
    [call("write_notes", { track: "Drums", start_bar: 1, end_bar: 4, notes: "" }), "Couldn't write Drums, bars 1 to 4"],
    [call("transform_notes", { target: "selection" }), "Couldn't change the selected notes"],
    [call("copy_bars", { track: "Bass", every_track: false, from_start_bar: 1, from_end_bar: 4, to_start_bar: 5, times: 1 }), "Couldn't copy bars 1 to 4 of Bass to bar 5"],
    [call("change_track", { operation: "add", sound: "bass", name: "" }), "Couldn't add a bass track"],
    [call("change_track", { operation: "duplicate", track: "Keys" }), "Couldn't duplicate Keys"],
    [call("change_track", { operation: "rename", track: "Keys", name: "Piano" }), "Couldn't rename Keys to Piano"],
    [call("change_track", { operation: "delete", track: "Keys" }), "Couldn't delete Keys"],
    [call("change_track", { operation: "set_glide", track: "Bass" }), "Couldn't set the glide on Bass"],
    [call("change_clip", { operation: "split", track: "Bass", bar: 5 }), "Couldn't split the Bass clip at bar 5"],
    [call("change_clip", { operation: "move", track: "Bass", bar: 5, to_bar: 9, to_track: "" }), "Couldn't move the Bass clip in bar 5 to bar 9"],
    [call("change_clip", { operation: "resize", track: "Bass", bar: 5, start_bar: 5, end_bar: 8 }), "Couldn't resize the Bass clip in bar 5 to bars 5 to 8"],
    [call("change_clip", { operation: "create", track: "Bass", start_bar: 1, end_bar: 4 }), "Couldn't make a Bass clip over bars 1 to 4"],
    [call("pick_variation", { variation: 2, track: "" }), "Couldn't pick variation 2"],
    [call("set_aside_proposals", { operation: "bring_back" }), "Couldn't bring back a proposal set aside"],
    [call("set_aside_proposals", { operation: "list" }), "Couldn't look at the proposals set aside"],
    [call("hum", {}), "Couldn't use hum"],
  ])("says %j was refused", (refused, words) => {
    expect(stepWorded(refused, "refused")).toBe(words);
  });
});
