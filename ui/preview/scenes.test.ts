import { describe, expect, it } from "vitest";

import { galleryColourTheme } from "../themes/gallery";
import { COLOURS_SHOWN, SCENE_NAMES, sceneNamed } from "./scenes";

describe("the preview's scenes", () => {
  it("covers the screens critique 01 judged, apart from the macOS export panel, a track's effects, a turn of settings changes, tracks playing plugins, the Connect page, a sound's settings, the tracks' meters, the Mix layout's strips, Claude setting up reverb with a bus and a send, SAW's Reverb's and SAW's Filter's own windows, the master's effects in Mix and Write, folded tracks, track heads with their pan, send and notes-behind switches hidden, each track's notes-behind switches with Show other tracks on and off, the theme in Settings, Settings' Claude, General, Sound and Claude's Memory panes, the song map, a hundred-track song, the side panes dragged wider, the Teach Your Sounds window with taught sounds, the Teach Your Sounds window opened on a take by the nudge, a question card, a checklist part-way through, the proposal lens, a proposal Claude is still writing, a proposal card in each state, the line saying what the chat cost, a project opening behind its loading screen, and SAW ▸ About SAW with the licences it ships, The tone card from Set the Tone, a drum track's rows with Show Only Sounds in Use off and on and with twenty-three pads, the lens in four generated colour themes, and the stress marks under Lyrics with words marked and with none, and sung notes from the quietest to the loudest, as notes and as Claude's proposal", () => {
    expect(SCENE_NAMES).toEqual([
      "empty",
      "tracks",
      "piano-roll",
      "mix",
      "proposal",
      "lens",
      "writing",
      "card-states",
      "formatted-reply",
      "thinking",
      "settings",
      "new-project",
      "effects",
      "plugins",
      "settings-card",
      "connect-an-app",
      "sound-settings",
      "mix-view",
      "mix-sends",
      "saws-reverb-window",
      "saws-filter-window",
      "effect-knob-lane",
      "plugin-knob-lanes",
      "mix-buses",
      "reverb",
      "master-effects",
      "master-effects-write",
      "meters",
      "folded",
      "bare-heads",
      "notes-behind",
      "notes-behind-off",
      "appearance",
      "claude-settings",
      "settings-general",
      "settings-sound",
      "claudes-memory",
      "song-map",
      "tall-song-map",
      "big-song",
      "wide-panes",
      "lyrics",
      "lyrics-quiet-to-loud",
      "proposed-lyrics",
      "stress-marks",
      "stress-marks-none",
      "teach-sounds",
      "teach-take",
      "question-card",
      "checklist",
      "chat-cost",
      "about",
      "opening-project",
      "drum-rows",
      "drum-rows-in-use",
      "drum-rows-many",
      "tone-card",
      "colours-midnight",
      "colours-sunset",
      "colours-forest",
      "colours-sand",
    ]);
  });

  it("shows the lens scene with each of four gallery colour themes kept, and every other scene on SAW's own", () => {
    const coloured = SCENE_NAMES.filter((name) => sceneNamed(name)!.colourTheme !== "SAW");
    expect(coloured).toEqual(COLOURS_SHOWN.map((theme) => `colours-${theme.toLowerCase()}`));
    for (const theme of COLOURS_SHOWN) {
      const scene = sceneNamed(`colours-${theme.toLowerCase()}`)!;
      expect(scene.colourTheme).toBe(theme);
      expect(galleryColourTheme(theme)?.theme).toBeTruthy();
      const lens = sceneNamed("lens")!;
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
