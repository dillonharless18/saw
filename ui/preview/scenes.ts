import type { AiAppsView, BusLevelView, ExamplesPicked, FileMenuItem, LevelView, MasterSideView, PluginsView, Preference, ProjectOpening, ProjectView, SavedChatEntry, TakeView, TaughtSoundView, ToneExample, ToneReading } from "../bridge";
import { SAWS_OWN_COLOURS } from "../themes/gallery";
import type { SettingsPane } from "../settings/settingsPanes";
import type { TrackHeadPart } from "../trackHeads";
import { type FakeHit, type NextProposal } from "../testing/fakeBridge";
import { THIRTEEN_PADS, TWENTY_THREE_PADS } from "../testing/kits";
import { asks, says, spends, stalls, type Script } from "../testing/scriptedProvider";
import { anExample } from "../testing/toneFixture";
import { BAR, SONG_BARS, NO_PLUGINS, DRUMS, BASS, KEYS, HOOK_TRACK, SUNG_HOOK, SUNG_QUIET_TO_LOUD, WORDS_MARKED, BEAT_WITH_CRASHES, song, MIXED_TRACKS, NEW_PROJECT_BARS, newProject, MELODY_ASKED, MELODY_SAID, STILL_THINKING, REVIEW_ASKED, REVIEW_HEADING, REVIEW_SAID, writeMelody, STILL_WRITING_SAID, FIRST_CALL, SECOND_CALL, EARLIER_CARDS, KEPT_OCTAVE_UP, CHORUS_ASKED, CHORUS_QUESTIONS, VERSE_ASKED, VERSE_SO_FAR, verseChecklist, SETTINGS_ASKED, SETTINGS_SAID, setProject, renameSynth, SUNG_LINE_ASKED, SUNG_LINE_SAID, SUNG_LINE, writeSungLine, MELODY, sceneOf, LOWPASS, DELAY, EFFECTS_FOUND, MATRIX_REVERB, REVERB_FOUND, REVERB_ASKED, REVERB_SAID, settingUpReverb, MASTER_THROUGH_EFFECTS, MASTER_EFFECTS_FOUND, INSTRUMENTS_FOUND, PLAYING_PLUGINS, KEYS_THROUGH_EFFECTS, MIXED_THROUGH_EFFECTS, SEND_BUSES, SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, KEYS_THROUGH_SAWS_FILTER, ON_KEYS, KEYS_THROUGH_PLUGINS, KEYS_PLUGIN_KNOBS, LOWPASS_CUTOFF_LANE, LOWPASS_KNOB_GONE_LANE, MISSING_PLUGINS_LANE, KEYS_FILTER_SWEPT, ROOM_THROUGH_SAWS_REVERB, SENDING_TRACKS, ROUTED_BUSES, ROUTED_TRACKS, PLAYING_BUS_LEVELS, HOOK_BREATHIER, SOME_NOTES_KEPT_APART, DRUMS_BASS_AND_PAD_FOLDED, ARRANGED_TRACKS, ARRANGED_THREE_TIMES, BIG_SONG_TRACKS, ARRANGED_NOTES, BIG_SONG_NOTES, TWO_APPS_ALLOWED, PLAYING_LEVELS, PLAYING_MASTER, lensScene, REMEMBERED, colouredScenes, TONE_READ, TAUGHT_PHRASE, A_TAKE, NEXT_PHRASE } from "./sceneParts";

export { COLOURS_SHOWN } from "./sceneParts";

export type Opening =
  | { type: "none" }
  | { type: "ask"; question: string; shows: string }
  | { type: "fileMenu"; item: FileMenuItem }
  | { type: "settings"; pane: SettingsPane }
  | { type: "about" }
  | { type: "teachSounds" }
  | { type: "soundSettings"; track: string }
  | { type: "levels"; levels: LevelView[]; master: MasterSideView[]; buses?: BusLevelView[] }
  | { type: "trackHeads"; hidden: TrackHeadPart[] }
  | { type: "takeNudge"; take: Omit<TakeView, "taught"> }
  | { type: "projectOpening"; opening: ProjectOpening }
  | { type: "drawnEffect"; strip: string; effect: string }
  | { type: "knobLanes"; lanes: string[]; strip: string; effect: string }
  | { type: "lanes"; lanes: string[] }
  | { type: "soundsInUse" }
  | { type: "lyricsList" }
  | { type: "tone"; picked: ExamplesPicked; examples: ToneExample[]; reading: ToneReading };

export interface Scene {
  name: string;
  project: ProjectView;
  apiKey: string | null;
  scripts: Script[];
  proposal: NextProposal | null;
  opening: Opening;
  plugins: PluginsView;
  aiApps: AiAppsView;
  taughtSounds: TaughtSoundView[];
  phraseWillTeach: FakeHit[];
  earlier: SavedChatEntry[] | null;
  colourTheme: string;
  preferences: Preference[];
}

const SCENES: Record<string, () => Scene> = {
  tracks: () => sceneOf("tracks", song(KEYS)),
  "piano-roll": () => sceneOf("piano-roll", song(HOOK_TRACK)),
  mix: () => sceneOf("mix", song(BASS, { tracks: MIXED_TRACKS, masterVolume: 85 })),
  proposal: () =>
    sceneOf("proposal", newProject, {
      scripts: [asks(writeMelody), says(MELODY_SAID)],
      proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
      opening: { type: "ask", question: MELODY_ASKED, shows: MELODY_SAID },
    }),
  lens: () => lensScene("lens", SAWS_OWN_COLOURS.name),
  writing: () =>
    sceneOf("writing", newProject, {
      scripts: [asks(writeMelody), stalls(STILL_WRITING_SAID)],
      proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
      opening: { type: "ask", question: MELODY_ASKED, shows: STILL_WRITING_SAID },
    }),
  "card-states": () =>
    sceneOf("card-states", { ...newProject, setAside: [KEPT_OCTAVE_UP] }, {
      scripts: [asks(writeMelody), says(MELODY_SAID)],
      proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
      opening: { type: "ask", question: MELODY_ASKED, shows: MELODY_SAID },
      earlier: EARLIER_CARDS,
    }),
  "formatted-reply": () =>
    sceneOf("formatted-reply", song(KEYS), {
      scripts: [says(REVIEW_SAID)],
      opening: { type: "ask", question: REVIEW_ASKED, shows: REVIEW_HEADING },
    }),
  thinking: () =>
    sceneOf("thinking", song(HOOK_TRACK), {
      scripts: [stalls(STILL_THINKING)],
      opening: { type: "ask", question: "Make the hook answer itself in bar 7.", shows: STILL_THINKING },
    }),
  settings: () => sceneOf("settings", newProject, { apiKey: null }),
  "new-project": () => sceneOf("new-project", song(KEYS), { opening: { type: "fileMenu", item: "new" } }),
  effects: () => sceneOf("effects", song(KEYS, { tracks: KEYS_THROUGH_EFFECTS }), { plugins: EFFECTS_FOUND }),
  plugins: () => sceneOf("plugins", song(KEYS, { tracks: PLAYING_PLUGINS }), { plugins: INSTRUMENTS_FOUND }),
  "settings-card": () =>
    sceneOf("settings-card", newProject, {
      scripts: [asks(setProject("preview-length", { length_bars: 8 }), setProject("preview-tempo", { tempo_bpm: 96 }), renameSynth), says(SETTINGS_SAID)],
      opening: { type: "ask", question: SETTINGS_ASKED, shows: SETTINGS_SAID },
    }),
  "connect-an-app": () => sceneOf("connect-an-app", song(KEYS), { opening: { type: "settings", pane: "AI Apps" }, aiApps: TWO_APPS_ALLOWED }),
  "sound-settings": () =>
    sceneOf("sound-settings", song(HOOK_TRACK, { tracks: HOOK_BREATHIER }), { opening: { type: "soundSettings", track: "Vox Hook" } }),
  "mix-view": () =>
    sceneOf("mix-view", song(BASS, { tracks: MIXED_THROUGH_EFFECTS, masterVolume: 85, arrangement: "mix" }), {
      plugins: EFFECTS_FOUND,
      opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
    }),
  "mix-sends": () =>
    sceneOf("mix-sends", song(BASS, { tracks: SENDING_TRACKS, buses: SEND_BUSES, masterVolume: 85, arrangement: "mix" }), {
      plugins: EFFECTS_FOUND,
      opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
    }),
  "saws-reverb-window": () =>
    sceneOf("saws-reverb-window", song(BASS, { tracks: SENDING_TRACKS, buses: ROOM_THROUGH_SAWS_REVERB, masterVolume: 85, arrangement: "mix" }), {
      plugins: { ...EFFECTS_FOUND, effects: [SAWS_REVERB_FOUND, ...EFFECTS_FOUND.effects] },
      opening: { type: "drawnEffect", strip: "Room", effect: "Reverb" },
    }),
  "saws-filter-window": () =>
    sceneOf("saws-filter-window", song(BASS, { tracks: KEYS_THROUGH_SAWS_FILTER, masterVolume: 85, arrangement: "mix" }), {
      plugins: { ...EFFECTS_FOUND, effects: [SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, ...EFFECTS_FOUND.effects] },
      opening: { type: "drawnEffect", strip: "Keys", effect: "Filter" },
    }),
  "effect-knob-lane": () =>
    sceneOf("effect-knob-lane", song(KEYS, { tracks: KEYS_THROUGH_SAWS_FILTER, effectKnobs: KEYS_FILTER_SWEPT }), {
      plugins: { ...EFFECTS_FOUND, effects: [SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, ...EFFECTS_FOUND.effects] },
      opening: { type: "knobLanes", lanes: ["Filter (SAW) \u203a Cutoff", "Filter (SAW) \u203a Wobble Rate", "Filter (SAW) \u203a Wobble Depth"], strip: "Keys", effect: "Filter" },
    }),
  "plugin-knob-lanes": () =>
    sceneOf("plugin-knob-lanes", song(KEYS, { tracks: KEYS_THROUGH_PLUGINS, effectKnobs: KEYS_PLUGIN_KNOBS }), {
      plugins: { ...NO_PLUGINS, effects: [LOWPASS, DELAY], notRunning: [{ of: ON_KEYS, effect: 1, state: "missing" }] },
      opening: { type: "lanes", lanes: [LOWPASS_CUTOFF_LANE, LOWPASS_KNOB_GONE_LANE, MISSING_PLUGINS_LANE] },
    }),
  "mix-buses": () =>
    sceneOf("mix-buses", song(BASS, { tracks: ROUTED_TRACKS, buses: ROUTED_BUSES, masterVolume: 85, arrangement: "mix" }), {
      plugins: EFFECTS_FOUND,
      opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER, buses: PLAYING_BUS_LEVELS },
    }),
  reverb: () =>
    sceneOf("reverb", song(BASS, { tracks: MIXED_TRACKS, masterVolume: 85, arrangement: "mix" }), {
      plugins: REVERB_FOUND,
      scripts: [
        asks(
          settingUpReverb("preview-reverb-bus", { operation: "add_bus", name: "Reverb" }),
          settingUpReverb("preview-reverb-effect", { operation: "add_effect", track: "Reverb", plugin: MATRIX_REVERB.id }),
          settingUpReverb("preview-reverb-send", { operation: "set_send", track: "Keys", name: "Reverb", amount: 25 }),
        ),
        says(REVERB_SAID),
      ],
      opening: { type: "ask", question: REVERB_ASKED, shows: REVERB_SAID },
    }),
  "master-effects": () =>
    sceneOf("master-effects", song(BASS, { tracks: MIXED_THROUGH_EFFECTS, masterVolume: 85, ...MASTER_THROUGH_EFFECTS, arrangement: "mix" }), {
      plugins: MASTER_EFFECTS_FOUND,
      opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
    }),
  "master-effects-write": () =>
    sceneOf("master-effects-write", song(KEYS, { tracks: MIXED_TRACKS, masterVolume: 85, ...MASTER_THROUGH_EFFECTS }), { plugins: MASTER_EFFECTS_FOUND }),
  meters: () =>
    sceneOf("meters", song(BASS, { tracks: MIXED_TRACKS, masterVolume: 85 }), {
      opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
    }),
  folded: () => sceneOf("folded", song(KEYS, { tracks: DRUMS_BASS_AND_PAD_FOLDED })),
  "bare-heads": () =>
    sceneOf("bare-heads", song(KEYS, { tracks: MIXED_TRACKS, masterVolume: 85 }), {
      opening: { type: "trackHeads", hidden: ["pan", "notesBehind"] },
    }),
  "notes-behind": () => sceneOf("notes-behind", song(KEYS, { tracks: SOME_NOTES_KEPT_APART })),
  "notes-behind-off": () => sceneOf("notes-behind-off", song(KEYS, { tracks: SOME_NOTES_KEPT_APART, othersShown: false })),
  appearance: () => sceneOf("appearance", song(KEYS), { opening: { type: "settings", pane: "Appearance" } }),
  "claude-settings": () => sceneOf("claude-settings", song(KEYS), { opening: { type: "settings", pane: "Claude" } }),
  "settings-general": () => sceneOf("settings-general", song(KEYS), { opening: { type: "settings", pane: "General" } }),
  "settings-sound": () => sceneOf("settings-sound", song(KEYS), { opening: { type: "settings", pane: "Sound" } }),
  "claudes-memory": () => sceneOf("claudes-memory", song(KEYS), { opening: { type: "settings", pane: "Claude's Memory" }, preferences: REMEMBERED }),
  "song-map": () =>
    sceneOf("song-map", song(KEYS, { tracks: ARRANGED_TRACKS, notes: ARRANGED_NOTES, clipsShown: true, cycleOn: true, cycleRange: { startTick: 4 * BAR, endTick: SONG_BARS * BAR } })),
  "tall-song-map": () =>
    sceneOf("tall-song-map", song(KEYS, { tracks: ARRANGED_THREE_TIMES, notes: ARRANGED_NOTES, clipsShown: true, songMapHeight: 240, cycleOn: true, cycleRange: { startTick: 4 * BAR, endTick: SONG_BARS * BAR } })),
  "big-song": () => sceneOf("big-song", song(KEYS, { tracks: BIG_SONG_TRACKS, notes: BIG_SONG_NOTES, clipsShown: true })),
  "wide-panes": () => sceneOf("wide-panes", song(KEYS, { paneWidths: { trackList: 400, chat: 460 } })),
  lyrics: () => sceneOf("lyrics", song(HOOK_TRACK, { notes: SUNG_HOOK })),
  "lyrics-quiet-to-loud": () => sceneOf("lyrics-quiet-to-loud", song(HOOK_TRACK, { notes: SUNG_QUIET_TO_LOUD })),
  "proposed-lyrics": () =>
    sceneOf("proposed-lyrics", { ...newProject, cycleOn: true, cycleRange: { startTick: 2 * BAR, endTick: NEW_PROJECT_BARS * BAR } }, {
      scripts: [asks(writeSungLine), says(SUNG_LINE_SAID)],
      proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: SUNG_LINE },
      opening: { type: "ask", question: SUNG_LINE_ASKED, shows: SUNG_LINE_SAID },
    }),
  "stress-marks": () => sceneOf("stress-marks", song(HOOK_TRACK, { notes: SUNG_HOOK, ...WORDS_MARKED }), { opening: { type: "lyricsList" } }),
  "stress-marks-none": () => sceneOf("stress-marks-none", song(HOOK_TRACK, { notes: SUNG_HOOK }), { opening: { type: "lyricsList" } }),
  "teach-sounds": () =>
    sceneOf("teach-sounds", song(KEYS), {
      opening: { type: "teachSounds" },
      taughtSounds: TAUGHT_PHRASE,
      phraseWillTeach: NEXT_PHRASE,
    }),
  "teach-take": () =>
    sceneOf("teach-take", song(KEYS), {
      opening: { type: "takeNudge", take: A_TAKE },
      taughtSounds: TAUGHT_PHRASE,
    }),
  "question-card": () =>
    sceneOf("question-card", song(KEYS), {
      scripts: [asks(CHORUS_QUESTIONS), says("Done.")],
      opening: { type: "ask", question: CHORUS_ASKED, shows: "How should the chorus lift?" },
    }),
  checklist: () =>
    sceneOf("checklist", song(KEYS), {
      scripts: [asks(verseChecklist("preview-plan", "working", "not_started")), asks(verseChecklist("preview-plan-2", "done", "working")), stalls(VERSE_SO_FAR)],
      opening: { type: "ask", question: VERSE_ASKED, shows: VERSE_SO_FAR },
    }),
  "chat-cost": () =>
    sceneOf("chat-cost", newProject, {
      scripts: [spends([FIRST_CALL], "", writeMelody), spends([SECOND_CALL], MELODY_SAID)],
      proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
      opening: { type: "ask", question: MELODY_ASKED, shows: MELODY_SAID },
    }),
  about: () => sceneOf("about", song(KEYS), { opening: { type: "about" } }),
  "opening-project": () => sceneOf("opening-project", song(KEYS), { opening: { type: "projectOpening", opening: { name: "totoro house", started: 3, of: 10 } } }),
  "drum-rows": () => sceneOf("drum-rows", song(DRUMS, { pads: THIRTEEN_PADS, notes: BEAT_WITH_CRASHES })),
  "drum-rows-in-use": () => sceneOf("drum-rows-in-use", song(DRUMS, { pads: THIRTEEN_PADS, notes: BEAT_WITH_CRASHES }), { opening: { type: "soundsInUse" } }),
  "drum-rows-many": () => sceneOf("drum-rows-many", song(DRUMS, { pads: TWENTY_THREE_PADS, notes: BEAT_WITH_CRASHES })),
  "tone-card": () =>
    sceneOf("tone-card", song(KEYS), {
      scripts: [says('{"lenses": ["rnb-gospel", "hip-hop", "pop"], "why": "Swung 16ths near 92 bpm with the snare on 2 and 4 read as an R&B groove."}')],
      opening: { type: "tone", picked: { pick: 1, names: ["Late Bus Home.mp3", "Sundown (demo).m4a", "Porch Light.wav", "Ninety-Two.mp3"] }, examples: [92, 93, 184, 140].map(anExample), reading: TONE_READ },
    }),
  ...colouredScenes,
};

export interface SceneFile {
  shows: string;
  scene: (name: string) => Scene;
}

const SCENES_FOLDER = "./scenes/";

const nameOfFile = (path: string) => path.slice(SCENES_FOLDER.length, -".ts".length);

const SCENE_FILES: Record<string, SceneFile> = Object.fromEntries(
  Object.entries(import.meta.glob<SceneFile>("./scenes/*.ts", { eager: true })).map(([path, file]) => [nameOfFile(path), file]),
);

export const SCENE_NAMES: readonly string[] = [...Object.keys(SCENES), ...Object.keys(SCENE_FILES).sort()];

export const sceneNamed = (name: string | null): Scene | null => {
  if (name === null) return null;
  if (Object.hasOwn(SCENE_FILES, name)) return SCENE_FILES[name].scene(name);
  return Object.hasOwn(SCENES, name) ? SCENES[name]() : null;
};

export const sceneShows = (name: string): string => (Object.hasOwn(SCENE_FILES, name) ? SCENE_FILES[name].shows : "");
