import { describe, expect, it } from "vitest";

import { SCENE_NAMES, sceneNamed } from "./scenes";

describe("the preview's scenes", () => {
  it("covers the screens critique 01 judged, apart from the macOS export panel, a track's effects, a turn of settings changes, tracks playing plugins, the Connect page, a sound's settings, the tracks' meters, folded tracks, track heads with their pan, send and notes-behind switches hidden, the theme in Settings, the song map, the proposal lens, a proposal Claude is still writing, and a proposal card in each state", () => {
    expect(SCENE_NAMES).toEqual([
      "empty",
      "tracks",
      "piano-roll",
      "mix",
      "proposal",
      "lens",
      "writing",
      "card-states",
      "thinking",
      "settings",
      "new-project",
      "effects",
      "plugins",
      "settings-card",
      "connect-an-app",
      "sound-settings",
      "meters",
      "folded",
      "bare-heads",
      "appearance",
      "song-map",
      "lyrics",
    ]);
  });

  it("puts Keys on a plugin the scan found and Pad on one that is missing, in plugins", () => {
    const scene = sceneNamed("plugins")!;
    const keys = scene.project.tracks.find((t) => t.name === "Keys")!;
    const pad = scene.project.tracks.find((t) => t.name === "Pad")!;
    expect(scene.plugins.found.map((plugin) => plugin.id)).toEqual([keys.plugin]);
    expect(scene.plugins.missing).toEqual([pad.id]);
  });

  it("gives Keys three effects in effects, the last missing, and finds the first two", () => {
    const scene = sceneNamed("effects")!;
    expect(scene.project.tracks.find((t) => t.name === "Keys")?.effects).toHaveLength(3);
    expect(scene.plugins.effects).toHaveLength(2);
    expect(scene.plugins.missingEffects).toHaveLength(1);
  });

  it("opens meters with Drums clipping, three more tracks heard and muted Vox Hook left silent", () => {
    const scene = sceneNamed("meters")!;
    const hook = scene.project.tracks.find((t) => t.name === "Vox Hook")!;
    expect(scene.opening.type === "levels" && scene.opening.levels.map((level) => level.clipped)).toEqual([true, false, false, false]);
    expect(scene.opening.type === "levels" && scene.opening.levels.some((level) => level.track === hook.id)).toBe(false);
    expect(hook.muted).toBe(true);
  });

  it.each(SCENE_NAMES)("builds %s", (name) => {
    expect(sceneNamed(name)?.name).toBe(name);
  });

  it.each([null, "", "export", "Proposal"])("has no scene called %j", (name) => {
    expect(sceneNamed(name)).toBeNull();
  });

  it("shows the API key form in settings because no key is kept", () => {
    expect(sceneNamed("settings")?.apiKey).toBeNull();
  });

  it.each(["proposal", "thinking"])("opens %s by asking Claude, who is scripted", (name) => {
    const scene = sceneNamed(name);
    expect(scene?.opening.type).toBe("ask");
    expect(scene?.scripts.length).toBeGreaterThan(0);
    expect(scene?.apiKey).not.toBeNull();
  });

  it("gives every track of a scene's project a clip that holds its notes", () => {
    for (const name of SCENE_NAMES) {
      const { project } = sceneNamed(name)!;
      for (const note of project.notes) {
        const track = project.tracks.find((t) => t.id === note.trackId);
        expect(track?.clips.some((clip) => clip.id === note.clipId && note.startTick >= clip.startTick && note.startTick < clip.endTick)).toBe(true);
      }
    }
  });
});
