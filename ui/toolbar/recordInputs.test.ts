import { describe, expect, it } from "vitest";

import { AUDIO, type ProjectView } from "../bridge";
import { emptyProject, track } from "../testing/fakeBridge";
import { inputZoneHasControls, recordsVoice, snapsAHumToTheKey, takesARecordInput } from "./recordInputs";
import type { ToolbarItem } from "./toolbarItems";

const song = (recordInput: ProjectView["recordInput"]): ProjectView => ({
  ...emptyProject,
  recordInput,
  tracks: [track(1, "Lead"), track(2, "Loop", { sound: AUDIO })],
});

const onToolbarOnly =
  (...items: ToolbarItem[]) =>
  (item: ToolbarItem) =>
    items.includes(item);

describe("which record-input controls a track offers", () => {
  it("takes a record input on a track that plays notes, not on an audio track or with none showing", () => {
    expect(takesARecordInput(song("keys"), 1)).toBe(true);
    expect(takesARecordInput(song("keys"), 2)).toBe(false);
    expect(takesARecordInput(song("keys"), null)).toBe(false);
    expect(takesARecordInput(song("keys"), 9)).toBe(false);
  });

  it("records voice only when the input is voice and the track takes an input", () => {
    expect(recordsVoice(song("voice"), 1)).toBe(true);
    expect(recordsVoice(song("voice"), 2)).toBe(false);
    expect(recordsVoice(song("keys"), 1)).toBe(false);
  });

  it("snaps a hum to the key when recording voice off a drum track", () => {
    expect(snapsAHumToTheKey(song("voice"), false)).toBe(true);
    expect(snapsAHumToTheKey(song("voice"), true)).toBe(false);
    expect(snapsAHumToTheKey(song("keys"), false)).toBe(false);
  });

  it("shows the Input zone for Snap on any track", () => {
    expect(inputZoneHasControls(song("keys"), 2, false, onToolbarOnly("record_snap"))).toBe(true);
    expect(inputZoneHasControls(song("keys"), null, false, onToolbarOnly("record_snap"))).toBe(true);
  });

  it("shows the Input zone for the record input only on a track that takes one", () => {
    expect(inputZoneHasControls(song("keys"), 1, false, onToolbarOnly("record_input"))).toBe(true);
    expect(inputZoneHasControls(song("keys"), 2, false, onToolbarOnly("record_input"))).toBe(false);
  });

  it("shows the Input zone for key snap only while a hum would snap", () => {
    expect(inputZoneHasControls(song("voice"), 1, false, onToolbarOnly("key_snap"))).toBe(true);
    expect(inputZoneHasControls(song("voice"), 1, true, onToolbarOnly("key_snap"))).toBe(false);
    expect(inputZoneHasControls(song("keys"), 1, false, onToolbarOnly("key_snap"))).toBe(false);
  });

  it("hides the Input zone when none of its controls is on the toolbar", () => {
    expect(inputZoneHasControls(song("voice"), 1, false, onToolbarOnly())).toBe(false);
  });
});
