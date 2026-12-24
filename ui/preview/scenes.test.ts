import { describe, expect, it } from "vitest";

import { galleryColourTheme } from "../themes/gallery";
import { SCENE_NAMES, sceneNamed, sceneShows } from "./scenes";

const SCENES_OF_2026_12_24 = [
  "about",
  "appearance",
  "bare-heads",
  "big-song",
  "card-states",
  "chat-cost",
  "checklist",
  "claude-settings",
  "claudes-memory",
  "colours-forest",
  "colours-midnight",
  "colours-sand",
  "colours-sunset",
  "connect-an-app",
  "drum-rows",
  "drum-rows-in-use",
  "drum-rows-many",
  "effect-knob-lane",
  "effects",
  "empty",
  "folded",
  "formatted-reply",
  "lens",
  "lyrics",
  "lyrics-quiet-to-loud",
  "master-effects",
  "master-effects-write",
  "meters",
  "mix",
  "mix-buses",
  "mix-sends",
  "mix-view",
  "new-project",
  "notes-behind",
  "notes-behind-off",
  "opening-project",
  "piano-roll",
  "plugin-knob-lanes",
  "plugins",
  "proposal",
  "proposed-lyrics",
  "question-card",
  "reverb",
  "saws-filter-window",
  "saws-reverb-window",
  "settings",
  "settings-card",
  "settings-general",
  "settings-sound",
  "song-map",
  "sound-settings",
  "stress-marks",
  "stress-marks-none",
  "tall-song-map",
  "teach-sounds",
  "teach-take",
  "thinking",
  "tone-card",
  "tracks",
  "wide-panes",
  "writing",
];

describe("the preview's scenes", () => {
  it("still opens every scene there was on 2026-12-24 at the same address", () => {
    expect(SCENE_NAMES).toEqual(expect.arrayContaining(SCENES_OF_2026_12_24));
  });

  it("finds a scene by its file in scenes/, named for the file, with the line saying what it shows", () => {
    expect(sceneNamed("empty")?.name).toBe("empty");
    expect(sceneShows("empty")).toBe("A new project: one Synth track, four bars, no notes.");
  });

  it.each(SCENE_NAMES)("says what %s shows, for the list page", (name) => {
    expect(sceneShows(name).length).toBeGreaterThan(0);
  });

  it("shows a coloured scene as the lens scene with a gallery colour theme kept, named for its theme, and every other scene on SAW's own", () => {
    const coloured = SCENE_NAMES.map((name) => sceneNamed(name)!).filter((scene) => scene.colourTheme !== "SAW");
    const lens = sceneNamed("lens")!;
    expect(coloured.map((scene) => scene.name)).toEqual(expect.arrayContaining(["colours-midnight", "colours-sunset", "colours-forest", "colours-sand"]));
    for (const scene of coloured) {
      expect(scene.name).toBe(`colours-${scene.colourTheme.toLowerCase()}`);
      expect(galleryColourTheme(scene.colourTheme)?.theme).toBeTruthy();
      expect([scene.project, scene.proposal, scene.opening]).toEqual([lens.project, lens.proposal, lens.opening]);
    }
  });

  it("puts Keys on a plugin the scan found and Pad on one that is missing, in plugins", () => {
    const scene = sceneNamed("plugins")!;
    const keys = scene.project.tracks.find((t) => t.name === "Keys")!;
    const pad = scene.project.tracks.find((t) => t.name === "Pad")!;
    expect(scene.plugins.found.map((plugin) => plugin.id)).toEqual([keys.plugin]);
    expect(scene.plugins.notRunning).toEqual([{ of: { strip: "track", track: pad.id }, state: "missing" }]);
  });

  it("gives Keys three effects in effects, the last missing, and finds the first two", () => {
    const scene = sceneNamed("effects")!;
    const keys = scene.project.tracks.find((t) => t.name === "Keys")!;
    expect(keys.effects).toHaveLength(3);
    expect(scene.plugins.effects).toHaveLength(2);
    expect(scene.plugins.notRunning).toEqual([{ of: { strip: "track", track: keys.id }, effect: 2, state: "missing" }]);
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

  it("keeps Drums' notes off the other tracks and the others' notes off Vox Hook, in notes-behind, and turns Show other tracks off in notes-behind-off", () => {
    const [on, off] = ["notes-behind", "notes-behind-off"].map((name) => sceneNamed(name)!.project);
    const named = (name: string) => on.tracks.find((t) => t.name === name)!;

    expect(named("Drums").shownOnOthers).toBe(false);
    expect(named("Vox Hook").showsOthers).toBe(false);
    expect([on.othersShown, off.othersShown]).toEqual([true, false]);
    expect(off.tracks).toEqual(on.tracks);
  });
});
