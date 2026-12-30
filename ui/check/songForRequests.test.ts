import { describe, expect, it } from "vitest";

import type { EditCommand } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { BASS, CHORDS, DRUMS, LEAD } from "./requests";
import { applesInstrument, songForRequests } from "./songForRequests";

const DLS = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };

function made() {
  const bridge = createFakeBridge();
  const answer = bridge.respondAddTrack;
  let added = 0;
  bridge.respondAddTrack = (sound) => {
    added += 1;
    const { project, notes } = answer(sound);
    return { project: { ...project, tracks: project.tracks.map((track, at) => (at === project.tracks.length - 1 ? { ...track, id: 100 + added } : track)) }, notes };
  };
  bridge.pluginsView = { scanning: false, found: [{ id: "au:aumu:other:acme", name: "Other", maker: "Acme" }, DLS], effects: [], notRunning: [] };
  return bridge;
}

const ofType = <T extends EditCommand["type"]>(commands: readonly EditCommand[], type: T) => commands.filter((command): command is Extract<EditCommand, { type: T }> => command.type === type);

describe("the song the 20 requests start from", () => {
  it("is 10 bars in C major with Drums, Bass, Chords and Lead", async () => {
    const bridge = made();
    await songForRequests({ bridge, show: () => {}, wait: async () => {} });

    expect(ofType([...bridge.commands, ...bridge.batches.flat()], "setLength")).toEqual([{ type: "setLength", bars: 10 }]);
    expect(ofType([...bridge.commands, ...bridge.batches.flat()], "setKey")).toEqual([{ type: "setKey", key: { root: 0, scale: "major" } }]);
    expect(ofType([...bridge.commands, ...bridge.batches.flat()], "renameTrack").map((command) => command.name)).toEqual([DRUMS, BASS, CHORDS, LEAD]);
  });

  it("has 8 bars of music on every track and nothing after them but the Lead's empty clip in bars 9 and 10", async () => {
    const bridge = made();
    const project = await songForRequests({ bridge, show: () => {}, wait: async () => {} });
    const bar = project.ticksPerBar;
    const notes = ofType([...bridge.commands, ...bridge.batches.flat()], "addNote");
    const clip = ofType([...bridge.commands, ...bridge.batches.flat()], "createClip");
    const lead = ofType([...bridge.commands, ...bridge.batches.flat()], "renameTrack").find((command) => command.name === LEAD)!.trackId;

    expect(new Set(notes.map((note) => note.trackId)).size).toBe(4);
    expect(Math.max(...notes.map((note) => note.startTick + note.durationTicks))).toBe(8 * bar);
    expect(clip).toEqual([{ type: "createClip", trackId: lead, startTick: 8 * bar, endTick: 10 * bar, name: "Empty" }]);
  });

  it("plays the Chords on Apple's own instrument, the stand-in for a plugin of yours", async () => {
    const bridge = made();
    await songForRequests({ bridge, show: () => {}, wait: async () => {} });
    const chords = ofType([...bridge.commands, ...bridge.batches.flat()], "renameTrack").find((command) => command.name === CHORDS)!.trackId;

    expect(ofType([...bridge.commands, ...bridge.batches.flat()], "setTrackPlugin")).toEqual([{ type: "setTrackPlugin", trackId: chords, pluginId: DLS.id }]);
    expect(applesInstrument([{ id: "x", name: "Sampler", maker: "Apple" }])?.id).toBe("x");
  });

  it("keeps only notes in C major off the drums", async () => {
    const bridge = made();
    await songForRequests({ bridge, show: () => {}, wait: async () => {} });
    const drums = ofType([...bridge.commands, ...bridge.batches.flat()], "renameTrack").find((command) => command.name === DRUMS)!.trackId;
    const pitched = ofType([...bridge.commands, ...bridge.batches.flat()], "addNote").filter((note) => note.trackId !== drums);

    expect(pitched.every((note) => [0, 2, 4, 5, 7, 9, 11].includes(note.pitch % 12))).toBe(true);
  });
});
