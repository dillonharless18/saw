import { describe, expect, it } from "vitest";

import { SCENE_NAMES, sceneNamed } from "./scenes";

describe("the preview's scenes", () => {
  it("covers the screens critique 01 judged, apart from the macOS export panel, a track's effects and a turn of settings changes", () => {
    expect(SCENE_NAMES).toEqual(["empty", "tracks", "piano-roll", "mix", "proposal", "thinking", "settings", "new-project", "effects", "settings-card"]);
  });

  it("gives Keys three effects in effects, the last missing, and finds the first two", () => {
    const scene = sceneNamed("effects")!;
    expect(scene.project.tracks.find((t) => t.name === "Keys")?.effects).toHaveLength(3);
    expect(scene.plugins.effects).toHaveLength(2);
    expect(scene.plugins.missingEffects).toHaveLength(1);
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
