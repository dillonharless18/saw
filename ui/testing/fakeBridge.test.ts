import { describe, expect, it } from "vitest";

import type { EditResult, NoteView, NotesWrite, ProjectView, ProposalPart, ProposedNote, SavedChatEntry, TrackChange } from "../bridge";
import { bus, createFakeBridge, emptyProject, settingsAsked, track } from "./fakeBridge";

const note = (pitch: number): ProposedNote => ({ pitch, startTick: 0, durationTicks: 240, velocity: 100, lyric: "" });
const onTrack = (trackId: number, noteId: number, clipId = trackId): NoteView => ({
  clipId,
  noteId,
  trackId,
  pitch: 60,
  startTick: 0,
  durationTicks: 240,
  velocity: 100, lyric: "",
});
const twoTracks = {
  ...emptyProject,
  tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })],
  notes: [onTrack(1, 1), onTrack(1, 2), onTrack(2, 3)],
};
const write = (asked: Partial<NotesWrite> = {}): NotesWrite => ({ track: "Synth", startBar: 1, endBar: 1, notes: "", summary: "", ...asked });

type Fake = ReturnType<typeof createFakeBridge>;

const sumOf = (parts: readonly ProposalPart[], count: (part: ProposalPart) => number) => parts.reduce((sum, part) => sum + count(part), 0);

const counts = (fake: Fake) =>
  fake.openProposal?.variations.map(({ label }) => {
    const parts = fake.partsOf.get(label) ?? [];
    return { label, added: sumOf(parts, (part) => part.added.length), removed: sumOf(parts, (part) => part.removed.length) };
  });

function refusalOf(call: () => unknown): unknown {
  try {
    call();
  } catch (refusal) {
    return refusal;
  }
  return "no refusal";
}

function proposing(added: number, removed = 0) {
  const fake = createFakeBridge(twoTracks);
  fake.nextProposal = {
    range: { startTick: 0, endTick: 3_840 },
    added: Array.from({ length: added }, (_, i) => note(60 + i)),
    removed: Array.from({ length: removed }, (_, i) => ({ clipId: 1, noteId: i + 1 })),
    clips: [],
  };
  return fake;
}

describe("the fake bridge's writeNotes", () => {
  it("opens a plain proposal, heard at once, for the track the write names", async () => {
    const fake = proposing(2, 1);

    const result = await fake.writeNotes(write({ track: "Bass" }));

    expect(result.summary).toBe("Proposed 2 notes.");
    expect(result.project).toEqual({ ...twoTracks, proposal: fake.openProposal });
    expect(fake.openProposal).toEqual({
      id: 1,
      variations: [{ label: "" }],
      pickedForAll: 0,
      tracks: [{ trackId: 2, picked: 0, leftOut: false, keptOut: false, name: "Bass", notes: 3, kinds: [{ kind: "new", notes: 2 }, { kind: "removed", notes: 1 }], summary: "" }],
      parts: [{ ...fake.nextProposal, trackId: 2 }],
      hearing: "proposal",
      notApplied: null,
    });
    expect(fake.writeCalls).toEqual([write({ track: "Bass" })]);
  });

  it("proposes no clips unless a test gives the ones the core would make", async () => {
    const fake = createFakeBridge(twoTracks);
    await fake.writeNotes(write());
    expect(fake.openProposal?.parts[0]?.clips).toEqual([]);

    fake.nextProposal = { ...fake.nextProposal, clips: [{ startTick: 0, endTick: 3_840 }] };
    await fake.writeNotes(write({ into: 1 }));

    expect(fake.openProposal?.parts[0]?.clips).toEqual([{ startTick: 0, endTick: 3_840 }]);
  });

  it("puts a write for a track the project has not got on the track a test set", async () => {
    const fake = proposing(1);
    fake.proposalTrack = 7;

    await fake.writeNotes(write({ track: "Nowhere" }));

    expect(fake.openProposal?.parts.map((part) => part.trackId)).toEqual([7]);
  });

  it("opens a new proposal in place of the open one when the write does not join it", async () => {
    const fake = proposing(1);
    await fake.writeNotes(write());

    await fake.writeNotes(write({ into: 99 }));

    expect(fake.openProposal?.id).toBe(2);
    expect(fake.proposalsOpened).toBe(2);
  });

  it("adds a plain write's part for another track to the plain proposal it joins, counting both", async () => {
    const fake = proposing(2, 1);
    await fake.writeNotes(write());

    await fake.writeNotes(write({ track: "Bass", into: 1 }));

    expect(counts(fake)).toEqual([{ label: "", added: 4, removed: 2 }]);
    expect(fake.openProposal?.parts.map((part) => part.trackId)).toEqual([1, 2]);
  });

  it("puts a joining write's part for a track in place of the one already there for it", async () => {
    const fake = proposing(2);
    await fake.writeNotes(write());
    fake.nextProposal = { ...fake.nextProposal, added: [note(70)] };

    await fake.writeNotes(write({ into: 1 }));

    expect(counts(fake)).toEqual([{ label: "", added: 1, removed: 0 }]);
    expect(fake.openProposal?.parts).toEqual([{ ...fake.nextProposal, trackId: 1 }]);
  });

  it("adds a new label as a variation, and keeps showing the selected one's parts", async () => {
    const fake = proposing(1);
    await fake.writeNotes(write({ variation: "A" }));
    fake.nextProposal = { ...fake.nextProposal, added: [note(70), note(71)] };

    await fake.writeNotes(write({ variation: "B", into: 1 }));

    expect(counts(fake)).toEqual([
      { label: "A", added: 1, removed: 0 },
      { label: "B", added: 2, removed: 0 },
    ]);
    expect(fake.openProposal?.parts[0].added).toEqual([note(60)]);
    expect(fake.partsOf.get("B")?.[0].added).toEqual([note(70), note(71)]);
  });

  it("puts a label written again in place of its variation, where it stood", async () => {
    const fake = proposing(1);
    await fake.writeNotes(write({ variation: "A" }));
    await fake.writeNotes(write({ variation: "B", into: 1 }));
    fake.nextProposal = { ...fake.nextProposal, added: [note(70), note(71), note(72)] };

    await fake.writeNotes(write({ variation: "A", into: 1 }));

    expect(counts(fake)).toEqual([
      { label: "A", added: 3, removed: 0 },
      { label: "B", added: 1, removed: 0 },
    ]);
    expect(fake.openProposal?.parts[0].added).toHaveLength(3);
  });

  it("refuses a labelled write that joins a plain proposal, and leaves it open", async () => {
    const fake = proposing(1);
    await fake.writeNotes(write());
    const open = fake.openProposal;

    await expect(fake.writeNotes(write({ variation: "A", into: 1 }))).rejects.toBe(
      "nothing was written: the open proposal is a single change with no variations, and this write has a variation label.",
    );
    expect(fake.openProposal).toBe(open);
    expect(fake.writeCalls).toHaveLength(2);
  });

  it("refuses a plain write that joins a set of variations", async () => {
    const fake = proposing(1);
    await fake.writeNotes(write({ variation: "A" }));

    await expect(fake.writeNotes(write({ into: 1 }))).rejects.toBe(
      "nothing was written: the open proposal offers variations, and this write has no variation label.",
    );
  });

  it("refuses with refuseWrite, after recording the call", async () => {
    const fake = proposing(1);
    fake.refuseWrite = "no";

    await expect(fake.writeNotes(write())).rejects.toBe("no");
    expect(fake.writeCalls).toEqual([write()]);
    expect(fake.openProposal).toBeNull();
  });
});

describe("the fake bridge's pickVariation", () => {
  async function busyAndSparseOnBothTracks() {
    const fake = proposing(1);
    for (const [variation, track, added] of [
      ["Busy", "Synth", [note(60), note(62)]],
      ["Busy", "Bass", [note(40)]],
      ["Sparse", "Synth", [note(64)]],
      ["Sparse", "Bass", []],
    ] as const) {
      fake.nextProposal = { ...fake.nextProposal, added: [...added] };
      await fake.writeNotes(write({ track, variation, into: fake.openProposal?.id ?? null }));
    }
    return fake;
  }

  it("takes a track's part from the variation picked for it and leaves the other tracks' parts", async () => {
    const fake = await busyAndSparseOnBothTracks();

    await fake.pickVariation(1, 2, 1);

    expect(fake.openProposal?.parts.map((part) => [part.trackId, part.added.length])).toEqual([
      [1, 2],
      [2, 0],
    ]);
    expect(fake.openProposal?.tracks.map(({ trackId, picked, notes }) => [trackId, picked, notes])).toEqual([
      [1, 0, 2],
      [2, 1, 0],
    ]);
    expect(fake.openProposal?.pickedForAll).toBeNull();
    expect(fake.pickCalls).toEqual([{ trackId: 2, index: 1 }]);
  });

  it("picks for every track with no track, and by names through pickVariationNamed", async () => {
    const fake = await busyAndSparseOnBothTracks();
    await fake.pickVariation(1, 2, 1);

    await fake.pickVariation(1, null, 1);
    expect(fake.openProposal?.pickedForAll).toBe(1);

    const picked = await fake.pickVariationNamed("Bass", "Busy");
    expect(picked.project.proposal?.tracks.map((row) => row.picked)).toEqual([1, 0]);
    await expect(fake.pickVariationNamed("Bass", "Loud")).rejects.toMatch(/no variation "Loud"/);
    await expect(fake.pickVariationNamed("Drums", "Busy")).rejects.toMatch(/does not change a track named "Drums"/);
  });

  it("leaves the picks as they are for a track with no row", async () => {
    const fake = await busyAndSparseOnBothTracks();

    await fake.pickVariation(1, 9, 1);

    expect(fake.openProposal?.pickedForAll).toBe(0);
  });
});

describe("the fake bridge's acceptProposal", () => {
  it("keeps a proposal it refuses open, saying why, as the core does", async () => {
    const fake = proposing(2, 1);
    await fake.writeNotes(write({ track: "Bass" }));
    const open = fake.openProposal;
    fake.refuseAccept = "no note 4 in clip 2";

    await expect(fake.acceptProposal(1)).rejects.toBe("no note 4 in clip 2");

    expect(fake.openProposal).toEqual({ ...open, notApplied: "no note 4 in clip 2" });
  });
});

describe("the fake bridge's transformNotes", () => {
  it("opens a plain proposal on the test's track that a plain write can join", async () => {
    const fake = proposing(1);

    await fake.transformNotes({ notes: null, track: "Synth", startBar: 1, endBar: 1, pitches: "", transforms: [{ type: "transpose", semitones: 1 }], into: null, summary: "" });
    await fake.writeNotes(write({ track: "Bass", into: 1 }));

    expect(counts(fake)).toEqual([{ label: "", added: 2, removed: 0 }]);
    expect(fake.openProposal?.parts.map((part) => part.trackId)).toEqual([1, 2]);
  });
});

describe("the fake bridge's respondTrackChange", () => {
  it("adds a track with the next id, numbered by its place unless named, as the next step", () => {
    const fake = createFakeBridge(twoTracks);

    const named = fake.respondTrackChange({ type: "add", name: "Lead line", sound: "lead" });
    const unnamed = fake.respondTrackChange({ type: "add", name: null, sound: "sub-bass" });
    const unknown = fake.respondTrackChange({ type: "add", name: "kazoo", sound: "kazoo" });
    const fourth = fake.respondTrackChange({ type: "add", name: null, sound: "drums" });

    expect(named.changes).toEqual(['Added the track "Lead line" (Lead)']);
    expect(named.summary).toBe('Done: Added the track "Lead line" (Lead).');
    expect(unnamed.changes).toEqual(['Added the track "Track 4" (Sub bass)']);
    expect(unknown.changes).toEqual(['Added the track "kazoo" (kazoo)']);
    expect(unknown.project.tracks.slice(2)).toEqual([
      track(3, "Lead line", { sound: "lead" }),
      track(4, "Track 4", { sound: "sub-bass" }),
      track(5, "kazoo", { sound: "kazoo" }),
    ]);
    expect(fourth.changes).toEqual(['Added the track "Track 6" (Drums)']);
    expect([named.step, unnamed.step, unknown.step]).toEqual([1, 2, 3]);
    expect(unknown.project.doneSteps).toEqual([1, 2, 3]);
    expect(unknown.project.redoStep).toBeNull();
  });

  it("duplicates a track straight after it, with copies of its notes in a clip of their own", () => {
    const fake = createFakeBridge(twoTracks);

    const result = fake.respondTrackChange({ type: "duplicate", track: "Synth", name: null });

    expect(result.changes).toEqual(['Duplicated the track "Synth" as "Synth copy" (with its 2 notes)']);
    expect(result.project.tracks.map(({ id, name, sound }) => ({ id, name, sound }))).toEqual([
      { id: 1, name: "Synth", sound: "synth" },
      { id: 3, name: "Synth copy", sound: "synth" },
      { id: 2, name: "Bass", sound: "bass" },
    ]);
    expect(result.project.notes).toEqual([...twoTracks.notes, onTrack(3, 1, 3), onTrack(3, 2, 3)]);
  });

  it("gives a duplicate's clips ids of their own and their originals' names, its notes in the first of them", () => {
    const whole = { id: 7, name: "Synth", startTick: 0, lengthTicks: 7_680, endTick: 7_680, offsetTicks: 0, loopEndTick: 7_680, kind: "midi" as const, waveform: null, audioReachTick: null, fades: null, crossfade: null };
    const fake = createFakeBridge({ ...twoTracks, tracks: [track(1, "Synth", { clips: [whole] }), twoTracks.tracks[1]] });

    const result = fake.respondTrackChange({ type: "duplicate", track: "Synth", name: null });

    expect(result.project.tracks[1].clips).toEqual([{ ...whole, id: 8 }]);
    expect(result.project.notes.filter((n) => n.trackId === 3).map((n) => n.clipId)).toEqual([8, 8]);
  });

  it("words a duplicate's notes as one note or none", () => {
    const fake = createFakeBridge({ ...twoTracks, tracks: [...twoTracks.tracks, track(3, "Empty")] });

    const one = fake.respondTrackChange({ type: "duplicate", track: "Bass", name: "Bass 2" });
    const none = fake.respondTrackChange({ type: "duplicate", track: "Empty", name: null });

    expect(one.changes).toEqual(['Duplicated the track "Bass" as "Bass 2" (with its 1 note)']);
    expect(none.changes).toEqual(['Duplicated the track "Empty" as "Empty copy" (it has no notes)']);
  });

  it("refuses to duplicate a track that is not there, and makes no step", () => {
    const fake = createFakeBridge(twoTracks);

    expect(refusalOf(() => fake.respondTrackChange({ type: "duplicate", track: "Drums", name: null }))).toBe(
      'nothing was changed: there is no track named "Drums".',
    );
    expect(fake.respondTrackChange({ type: "rename", track: "Bass", name: "Low" }).step).toBe(1);
  });

  it("renames a track", () => {
    const fake = createFakeBridge(twoTracks);

    const result = fake.respondTrackChange({ type: "rename", track: "Bass", name: "Low" });

    expect(result.changes).toEqual(['Renamed the track "Bass" to "Low"']);
    expect(result.project.tracks.map((t) => t.name)).toEqual(["Synth", "Low"]);
  });

  it("deletes a track, naming how many notes went with it, and takes those notes out of the project, as the core does", () => {
    const fake = createFakeBridge({ ...twoTracks, tracks: [...twoTracks.tracks, track(3, "Empty")] });

    const many = fake.respondTrackChange({ type: "delete", track: "Synth" });
    const one = fake.respondTrackChange({ type: "delete", track: "Bass" });
    const none = fake.respondTrackChange({ type: "delete", track: "Empty" });

    expect(many.changes).toEqual(['Deleted the track "Synth" and its 2 notes']);
    expect(one.changes).toEqual(['Deleted the track "Bass" and its 1 note']);
    expect(none.changes).toEqual(['Deleted the track "Empty", which had no notes']);
    expect(many.project.notes.map((note) => note.trackId)).toEqual([2]);
    expect(none.project.tracks).toEqual([]);
    expect(none.project.notes).toEqual([]);
  });

  it("words a delete of a track that is not there as one with no notes, and changes no track", () => {
    const fake = createFakeBridge(twoTracks);

    const result = fake.respondTrackChange({ type: "delete", track: "Drums" });

    expect(result.changes).toEqual(['Deleted the track "Drums", which had no notes']);
    expect(result.project.tracks).toEqual(twoTracks.tracks);
  });

  it("gives a track a sound, by its name", () => {
    const fake = createFakeBridge(twoTracks);

    const result = fake.respondTrackChange({ type: "setSound", track: "Synth", sound: "organ" });

    expect(result.changes).toEqual(['The track "Synth" plays Organ']);
    expect(result.project.tracks[0].sound).toBe("organ");
  });

  it("makes each change on top of the settings and earlier changes, counting steps with them", async () => {
    const fake = createFakeBridge(twoTracks);
    await fake.setProject(settingsAsked({ lengthBars: 8 }));

    const result = fake.respondTrackChange({ type: "rename", track: "Synth", name: "Keys" });

    expect(result.step).toBe(2);
    expect(result.project.lengthBars).toBe(8);
    expect(result.project.doneSteps).toEqual([1, 2]);
  });
});

describe("the fake bridge's effects, each kept with its On switch and slot, as SAW's core keeps them", () => {
  const chained = {
    ...emptyProject,
    tracks: [track(1, "Synth", { effects: ["a", "b"], effectsOn: [true, true], effectSlots: [11, 12] }), track(2, "Bass", { sound: "bass" })],
    buses: [bus(7, "Drums", { effects: ["d", "e"], effectsOn: [true, true], effectSlots: [21, 22] })],
  };
  const chainOf = ({ tracks, buses }: ProjectView, name: string) => {
    const strip = [...tracks, ...buses].find((each) => each.name === name)!;
    return { effects: strip.effects, effectsOn: strip.effectsOn, effectSlots: strip.effectSlots };
  };
  const changed = (fake: Fake, ...changes: TrackChange[]) => changes.map((change) => fake.respondTrackChange(change)).at(-1)!;

  it("takes the switch and slot away with an effect removed, so the one that moves up keeps its own", () => {
    const { project } = changed(createFakeBridge(chained), { type: "switchEffect", track: "Synth", place: 0, on: false }, { type: "removeEffect", track: "Synth", place: 0 });

    expect(chainOf(project, "Synth")).toEqual({ effects: ["b"], effectsOn: [true], effectSlots: [12] });
  });

  it("moves the switch and slot with an effect, onto another track or to its own track's end", () => {
    const fake = createFakeBridge(chained);
    const toItsEnd = changed(fake, { type: "switchEffect", track: "Synth", place: 0, on: false }, { type: "moveEffect", track: "Synth", place: 0, to: "Synth" });

    expect(chainOf(toItsEnd.project, "Synth")).toEqual({ effects: ["b", "a"], effectsOn: [true, false], effectSlots: [12, 11] });

    const { project } = changed(fake, { type: "moveEffect", track: "Synth", place: 1, to: "Bass" });

    expect(chainOf(project, "Synth")).toEqual({ effects: ["b"], effectsOn: [true], effectSlots: [12] });
    expect(chainOf(project, "Bass")).toEqual({ effects: ["a"], effectsOn: [false], effectSlots: [11] });
  });

  it("adds an effect switched on, with a slot of its own, on a track or a bus", () => {
    const { project } = changed(createFakeBridge(chained), { type: "addEffect", track: "Bass", plugin: "c" }, { type: "addEffect", track: "Drums", plugin: "f" });

    expect(chainOf(project, "Bass")).toEqual({ effects: ["c"], effectsOn: [true], effectSlots: [23] });
    expect(chainOf(project, "Drums")).toEqual({ effects: ["d", "e", "f"], effectsOn: [true, true, true], effectSlots: [21, 22, 24] });
  });

  it("never gives a new effect a slot taken before, by an effect since removed or by the master's", () => {
    const fake = createFakeBridge({ ...chained, masterEffectSlots: [30] });
    const { project } = changed(fake, { type: "removeEffect", track: "Synth", place: 1 }, { type: "addEffect", track: "Synth", plugin: "c" });
    expect(chainOf(project, "Synth").effectSlots).toEqual([11, 31]);

    const again = changed(fake, { type: "removeEffect", track: "Synth", place: 1 }, { type: "addEffect", track: "Synth", plugin: "c" });

    expect(chainOf(again.project, "Synth").effectSlots).toEqual([11, 32]);
  });

  it("switches, removes and moves a bus's effects as a track's, between a bus and a track", () => {
    const moved = changed(
      createFakeBridge(chained),
      { type: "switchEffect", track: "Drums", place: 1, on: false },
      { type: "removeEffect", track: "Drums", place: 0 },
      { type: "moveEffect", track: "Drums", place: 0, to: "Synth" },
    );

    expect(moved.changes).toEqual(['Moved the effect "e" from place 1 on the bus "Drums" to place 3 on the track "Synth"']);
    expect(chainOf(moved.project, "Drums")).toEqual({ effects: [], effectsOn: [], effectSlots: [] });
    expect(chainOf(moved.project, "Synth")).toEqual({ effects: ["a", "b", "e"], effectsOn: [true, true, false], effectSlots: [11, 12, 22] });
  });

  it("fills out a strip's switches and slots when it was given fewer than its effects", () => {
    const { project } = changed(createFakeBridge({ ...emptyProject, tracks: [track(1, "Synth", { effects: ["a", "b"] })] }), { type: "removeEffect", track: "Synth", place: 0 });

    expect(chainOf(project, "Synth")).toEqual({ effects: ["b"], effectsOn: [true], effectSlots: [2] });
  });
});

describe("the fake bridge's respondSettings", () => {
  it("words each setting asked, length, cycle, tempo, key, then no key, and makes them all as one step", () => {
    const result = createFakeBridge(emptyProject).respondSettings(
      settingsAsked({ lengthBars: 4, cycleStartBar: 1, cycleEndBar: 1, tempoBpm: 90, key: { root: 2, scale: "minor" }, clearKey: true }),
    );

    const changes = ["Length 2 → 4 bars", "Cycle → bars 1 to 1", "Tempo 120 → 90 bpm", "Key → root 2, minor", "Key → none"];
    expect(result.changes).toEqual(changes);
    expect(result.summary).toBe(`Done: ${changes.join("; ")}.`);
    expect(result.step).toBe(1);
    expect(result.project).toMatchObject({
      lengthBars: 4,
      lengthTicks: 15_360,
      cycleRange: { startTick: 0, endTick: 3_840 },
      tempoBpm: 90,
      key: null,
      doneSteps: [1],
      redoStep: null,
    });
  });

  it("sets a key asked for with no pitch classes of its own", () => {
    const result = createFakeBridge(emptyProject).respondSettings(settingsAsked({ key: { root: 9, scale: "major" } }));

    expect(result.changes).toEqual(["Key → root 9, major"]);
    expect(result.project.key).toEqual({ root: 9, scale: "major", pitchClasses: [] });
  });

  it("still makes a step when nothing is asked, saying nothing was done", () => {
    const fake = createFakeBridge(emptyProject);
    fake.respondSettings(settingsAsked({ tempoBpm: 100 }));

    const result = fake.respondSettings(settingsAsked({}));

    expect(result).toMatchObject({ summary: "Done: .", changes: [], step: 2 });
    expect(result.project).toMatchObject({ tempoBpm: 100, doneSteps: [1, 2] });
  });
});

describe("the fake bridge's respondSettings for a cycle", () => {
  const cycle = (cycleStartBar: number, cycleEndBar: number, cycleStartBeat: number | null, cycleEndBeat: number | null) =>
    createFakeBridge(emptyProject).respondSettings(settingsAsked({ cycleStartBar, cycleEndBar, cycleStartBeat, cycleEndBeat }));

  it("words a cycle of whole bars by its bars alone, from the first bar's line to past the last bar", () => {
    const result = cycle(1, 2, null, null);

    expect(result.changes).toEqual(["Cycle → bars 1 to 2"]);
    expect(result.project.cycleRange).toEqual({ startTick: 0, endTick: 7_680 });
  });

  it("words a cycle in beats with both beats, starting on its start beat and ending after its end beat", () => {
    const result = cycle(2, 2, 3, 4);

    expect(result.changes).toEqual(["Cycle → bars 2 to 2 beats 3 to 4"]);
    expect(result.project.cycleRange).toEqual({ startTick: 3_840 + 2 * 960, endTick: 3_840 + 4 * 960 });
  });

  it("words a missing beat as 0, the bar line for a start and the whole bar for an end", () => {
    const startsInside = cycle(2, 3, 2, null);
    const endsInside = cycle(1, 2, null, 1);

    expect(startsInside.changes).toEqual(["Cycle → bars 2 to 3 beats 2 to 0"]);
    expect(startsInside.project.cycleRange).toEqual({ startTick: 3_840 + 960, endTick: 3 * 3_840 });
    expect(endsInside.changes).toEqual(["Cycle → bars 1 to 2 beats 0 to 1"]);
    expect(endsInside.project.cycleRange).toEqual({ startTick: 0, endTick: 3_840 + 960 });
  });
});

describe("the fake bridge's copyBars", () => {
  const copy = { toTrack: null, fromStartBar: 1, fromEndBar: 1, toStartBar: 2, toBeat: 0, times: 1, variation: null, into: null, summary: "", onTop: false };

  it("proposes a copy on one track as a write there, without counting that write as the model's", async () => {
    const fake = proposing(1);

    const result = await fake.copyBars({ ...copy, track: "Bass" });

    expect(result).toEqual({ summary: "Proposed a copy.", project: { ...twoTracks, proposal: fake.openProposal } });
    expect(fake.openProposal?.parts.map((part) => part.trackId)).toEqual([2]);
    expect(fake.writeCalls).toEqual([]);
    expect(fake.copyCalls).toEqual([{ ...copy, track: "Bass" }]);
  });

  it("proposes a copy of every track as one proposal", async () => {
    const fake = proposing(1);

    await fake.copyBars({ ...copy, track: null });

    expect(fake.proposalsOpened).toBe(1);
    expect(fake.openProposal?.parts.map((part) => part.trackId)).toEqual([1, 2]);
  });

  it("joins the proposal it names, with its label", async () => {
    const fake = proposing(1);
    await fake.writeNotes(write({ variation: "A" }));

    await fake.copyBars({ ...copy, track: "Bass", variation: "B", into: 1 });

    expect(fake.openProposal?.variations.map((v) => v.label)).toEqual(["A", "B"]);
    expect(fake.writeCalls).toHaveLength(1);
  });

  it("refuses a track that is not there, after recording the call", async () => {
    const fake = proposing(1);

    await expect(fake.copyBars({ ...copy, track: "Drums" })).rejects.toBe('nothing was copied: there is no track named "Drums".');
    expect(fake.copyCalls).toHaveLength(1);
    expect(fake.openProposal).toBeNull();
  });

  it("refuses with refuseCopy", async () => {
    const fake = proposing(1);
    fake.refuseCopy = "no";

    await expect(fake.copyBars({ ...copy, track: "Bass" })).rejects.toBe("no");
  });

  it("passes a write's refusal on, still not counting the copy's writes as the model's", async () => {
    const fake = proposing(1);
    await fake.writeNotes(write());

    await expect(fake.copyBars({ ...copy, track: "Bass", variation: "B", into: 1 })).rejects.toMatch(/^nothing was written/);
    expect(fake.writeCalls).toHaveLength(1);
  });

  it("answers with the project as it is when there are no tracks to copy", async () => {
    const fake = createFakeBridge({ ...emptyProject, tracks: [] });

    const result = await fake.copyBars({ ...copy, track: null });

    expect(result).toEqual({ summary: "Proposed a copy.", project: { ...emptyProject, tracks: [] } });
    expect(fake.openProposal).toBeNull();
  });
});

describe("the fake bridge's saveProject", () => {
  it("shows the save panel for a project never saved, and cancelling it saves nothing, refused or not", async () => {
    const fake = createFakeBridge();
    fake.nameInSavePanel = null;
    fake.refuseSave = "the disk is full";

    expect(await fake.saveProject(false)).toBeNull();
    expect(fake.savedAs).toBeNull();
  });

  it("saves under the name given in the panel, with nothing unsaved", async () => {
    const fake = createFakeBridge({ ...emptyProject, unsaved: true });

    expect(await fake.saveProject(false)).toEqual({ name: "My Song", project: emptyProject });
    expect(fake.savedAs).toBe("My Song");
  });

  it("saves a saved project where it is, without the panel, unless it is a Save As", async () => {
    const fake = createFakeBridge();
    await fake.saveProject(false);
    fake.nameInSavePanel = "Other";

    expect((await fake.saveProject(false))?.name).toBe("My Song");
    expect((await fake.saveProject(true))?.name).toBe("Other");
    expect(fake.saveCalls).toEqual([false, false, true]);
  });

  it("refuses a save with refuseSave, keeping the name it had", async () => {
    const fake = createFakeBridge();
    await fake.saveProject(false);
    fake.refuseSave = "the disk is full";
    fake.nameInSavePanel = "Other";

    await expect(fake.saveProject(false)).rejects.toBe("the disk is full");
    await expect(fake.saveProject(true)).rejects.toBe("the disk is full");
    expect(fake.savedAs).toBe("My Song");
  });
});

describe("the fake bridge's conversation waiting for the first save, as the quit check sees it", () => {
  const question: SavedChatEntry[] = [{ from: "user", text: "what is here?" }];

  it("waits while a conversation with something in it has no folder to go to, and not once it is cleared", async () => {
    const fake = createFakeBridge(emptyProject);
    expect(await fake.saveChat(question, [], null)).toBe("waitingForFirstSave");
    expect(fake.conversationWaiting).toBe(true);
    await fake.saveChat([], [], null);
    expect(fake.conversationWaiting).toBe(false);
  });

  it("is forgotten by New, the demo, Open and a save, and never starts in a saved project", async () => {
    const fake = createFakeBridge(emptyProject);
    fake.pickedInOpenPanel = { name: "Waltz", project: emptyProject };
    const leaves: (() => Promise<unknown>)[] = [
      () => fake.newProject({ numerator: 4, denominator: 4 }),
      () => fake.newFromDemo(),
      () => fake.openProject(false),
      () => fake.saveProject(false),
    ];
    for (const leave of leaves) {
      fake.savedAs = null;
      await fake.saveChat(question, [], null);
      await leave();
      expect(fake.conversationWaiting).toBe(false);
    }
    expect(await fake.saveChat(question, [], null)).toBe("written");
    expect(fake.conversationWaiting).toBe(false);
  });
});

describe("the fake bridge's conversation in a saved project, held while the music is unsaved", () => {
  const question: SavedChatEntry[] = [{ from: "user", text: "what is here?" }];
  const louder = { type: "volume", volume: 0.5 } as const;

  it("knows the music is unsaved from the last project it handed out, as Rust's session does", async () => {
    expect(createFakeBridge({ ...emptyProject, unsaved: true }).musicUnsaved).toBe(true);
    const fake = createFakeBridge(emptyProject);
    expect(fake.musicUnsaved).toBe(false);
    await fake.setTrackSetting(1, louder);
    expect(fake.musicUnsaved).toBe(true);
    await fake.saveProject(false);
    expect(fake.musicUnsaved).toBe(false);
  });

  it("writes nothing while the music is unsaved, and writes the conversation once it is saved", async () => {
    const fake = createFakeBridge(emptyProject);
    fake.savedAs = "Song";
    await fake.setTrackSetting(1, louder);

    expect(await fake.saveChat(question, [], null)).toBe("waitingForMusicSave");
    expect(fake.chats).toEqual({});
    expect(fake.conversationWaiting).toBe(false);

    await fake.saveProject(false);
    expect(await fake.saveChat(question, [], null)).toBe("written");
    expect(fake.chats.Song).toEqual(question);
  });
});

describe("the fake bridge's kept list and whether each can come back", () => {
  async function rejectedOnce() {
    const fake = createFakeBridge({ ...emptyProject, lengthBars: 12 });
    await fake.writeNotes(write());
    await fake.rejectProposal();
    return fake;
  }

  it("says each can come back while no reason is given", async () => {
    const fake = await rejectedOnce();

    expect((await fake.getProject()).setAside.map((kept) => kept.cantBringBack)).toEqual([null]);
    expect(await fake.listSetAside()).toBe("1: rejected; can be brought back");
  });

  it("gives the card the reason as a refusal, and the list the reason after the view it answered last", async () => {
    const fake = await rejectedOnce();
    fake.cantBringBackBecause = (now) => (now.lengthBars < 12 ? "bars 9–12 are past the end of the project (8 bars)" : null);
    fake.respond = () => ({ project: { ...emptyProject, lengthBars: 8 }, notes: [] });

    const shortened = await fake.applyCommand({ type: "setLength", bars: 8 });

    expect(shortened.project.setAside.map((kept) => kept.cantBringBack)).toEqual([
      "Can't bring back: bars 9–12 are past the end of the project (8 bars)",
    ]);
    expect(await fake.listSetAside()).toBe("1: rejected; can't be brought back: bars 9–12 are past the end of the project (8 bars)");
  });

  it("gives a view answered on its own the reasons too, judged by that view", async () => {
    const fake = await rejectedOnce();
    fake.cantBringBackBecause = (now) => `the project is ${now.lengthBars} bars`;

    expect((await fake.getProject()).setAside.map((kept) => kept.cantBringBack)).toEqual(["Can't bring back: the project is 12 bars"]);
    expect(await fake.listSetAside()).toBe("1: rejected; can't be brought back: the project is 12 bars");
  });

  it("leaves an answer whose project is not a view as it is", async () => {
    const fake = await rejectedOnce();
    fake.cantBringBackBecause = () => "never";
    const notAView = { project: { lengthBars: 8 }, notes: [] } as unknown as EditResult;
    fake.respond = () => notAView;

    expect(await fake.applyCommand({ type: "setLength", bars: 8 })).toBe(notAView);
  });
});

describe("the fake's outside app", () => {
  const write: NotesWrite = { track: "Synth", startBar: 1, endBar: 1, notes: "", variation: null, into: null, summary: "" };

  it("tells the page of the proposal it opens, and of the one it brings back", async () => {
    const fake = createFakeBridge(twoTracks);
    const told: { proposal: number | null; broughtBackFrom: number | null }[] = [];
    fake.onOutsideWork(({ proposal, broughtBackFrom }) => told.push({ proposal, broughtBackFrom }));

    await fake.outsideWrites("Cursor", write);
    await fake.rejectProposal();
    await fake.outsideBringsBack("Cursor", 1);

    expect(told).toEqual([
      { proposal: 1, broughtBackFrom: null },
      { proposal: 2, broughtBackFrom: 1 },
    ]);
  });

  it("tells the page of a settings change with its step", async () => {
    const fake = createFakeBridge(twoTracks);
    const told: { app: string; settings: { step: number; changes: string[] }[] }[] = [];
    fake.onOutsideWork(({ app, settings }) => told.push({ app, settings }));

    await fake.outsideSets("Cursor", settingsAsked({ tempoBpm: 90 }));

    expect(told).toHaveLength(1);
    expect(told[0].app).toBe("Cursor");
    expect(told[0].settings).toHaveLength(1);
  });
});

describe("the fake bridge's setSyllableSplit", () => {
  it("refuses, as the core does, syllables that do not spell the word exactly", async () => {
    const fake = createFakeBridge(emptyProject);

    await expect(fake.setSyllableSplit("en", "comin'", "co-min")).rejects.toThrow('"co-min" cannot be the syllables of "comin\'"');
    await expect(fake.setSyllableSplit("en", "sky", "sk--y")).rejects.toThrow("cannot be the syllables");
    await expect(fake.setSyllableSplit("en", "two words", "two-words")).rejects.toThrow("cannot be the syllables");
    await expect(fake.setSyllableSplit("en", "a", Array.from({ length: 17 }, () => "a").join("-"))).rejects.toThrow("cannot be the syllables");
    expect((await fake.setSyllableSplit("en", "comin", "co-min")).syllableSplits).toEqual({ en: { comin: "co-min" } });
    expect((await fake.setSyllableSplit("en", "comin", "")).syllableSplits).toEqual({});
  });
});
