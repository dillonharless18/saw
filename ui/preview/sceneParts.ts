import type { BusView, LevelView, MasterSideView, NoteView, PluginsView, ProjectView, ProposedNote, SendView, TaughtSoundView, TrackView } from "../bridge";
import { SAWS_FILTER, SAWS_REVERB } from "../drawnEffects";
import { SAWS_OWN_COLOURS } from "../themes/gallery";
import { bus, clipOverBars, emptyProject, NO_AI_APPS, track } from "../testing/fakeBridge";
import type { ToolCall } from "../model/provider";
import { asks, says } from "../testing/scriptedProvider";
import type { LensPanelStep, Opening, Scene } from "./scenes";

export const BEAT = emptyProject.ticksPerBeat;
export const BAR = emptyProject.ticksPerBar;
const BEATS_PER_BAR = BAR / BEAT;
export const SONG_BARS = 8;
const PREVIEW_KEY = "preview-key";
const NO_OPENING: Opening = { type: "none" };
export const NO_PLUGINS: PluginsView = { scanning: false, found: [], effects: [], notRunning: [] };

export type Played = [pitch: number, beat: number, beats: number, velocity?: number];

export const played = (trackId: number, clipId: number, notes: Played[], firstNoteId: number): NoteView[] =>
  notes.map(([pitch, beat, beats, velocity = 100], index) => ({
    clipId,
    noteId: firstNoteId + index,
    trackId,
    pitch,
    startTick: Math.round(beat * BEAT),
    durationTicks: Math.round(beats * BEAT),
    velocity,
    lyric: "",
  }));

const everyBar = (bars: number, firstBar: number, oneBar: Played[]): Played[] =>
  Array.from({ length: bars }, (_, bar) => oneBar.map(([pitch, beat, beats, velocity]): Played => [pitch, (firstBar - 1 + bar) * BEATS_PER_BAR + beat, beats, velocity])).flat();

const KICK = 36;
const SNARE = 38;
const CLOSED_HAT = 42;

const BEAT_BAR: Played[] = [
  [KICK, 0, 0.25],
  [CLOSED_HAT, 0.5, 0.25, 70],
  [SNARE, 1, 0.25],
  [CLOSED_HAT, 1.5, 0.25, 70],
  [KICK, 2, 0.25],
  [KICK, 2.5, 0.25, 80],
  [SNARE, 3, 0.25],
  [CLOSED_HAT, 3.5, 0.25, 70],
];

const BASS_LINE: Played[] = [33, 33, 29, 29, 36, 36, 31, 31].flatMap((root, bar): Played[] => [
  [root, bar * BEATS_PER_BAR, 1.5],
  [root, bar * BEATS_PER_BAR + 2, 1],
  [root + 7, bar * BEATS_PER_BAR + 3, 1, 85],
]);

const CHORDS: Played[] = [
  [57, 60, 64],
  [53, 57, 60],
  [60, 64, 67],
  [55, 59, 62],
].flatMap((chord, index) => chord.map((pitch): Played => [pitch, index * 8, 7.5, 80]));

const HOOK: Played[] = [
  [69, 16, 1],
  [72, 17, 0.5],
  [74, 17.5, 0.5],
  [76, 18, 2],
  [79, 20, 1],
  [76, 21, 1],
  [74, 22, 2],
  [72, 24, 1],
  [74, 25, 0.5],
  [76, 25.5, 0.5],
  [81, 26, 2],
  [79, 28, 1.5],
  [76, 29.5, 0.5],
  [74, 30, 2],
];

const PAD: Played[] = [
  [45, 0, 16, 60],
  [52, 0, 16, 60],
  [41, 16, 16, 60],
  [48, 16, 16, 60],
];

export const DRUMS = 1;
export const BASS = 2;
export const KEYS = 3;
export const HOOK_TRACK = 4;
export const PAD_TRACK = 5;

const wholeSong = (id: number, name: string) => [clipOverBars(id, name, 1, SONG_BARS, BAR)];

export const SONG_TRACKS: TrackView[] = [
  track(DRUMS, "Drums", { sound: "drums", clips: wholeSong(DRUMS, "Beat") }),
  track(BASS, "Bass", { sound: "bass", clips: wholeSong(BASS, "Bassline") }),
  track(KEYS, "Keys", { sound: "epiano", clips: wholeSong(KEYS, "Chords") }),
  track(HOOK_TRACK, "Vox Hook", { sound: "flute", clips: [clipOverBars(HOOK_TRACK, "Hook", 5, 4, BAR)] }),
  track(PAD_TRACK, "Pad", { sound: "warm-pad", clips: wholeSong(PAD_TRACK, "Pad") }),
];

export const SONG_NOTES: NoteView[] = [
  ...played(DRUMS, DRUMS, everyBar(SONG_BARS, 1, BEAT_BAR), 1),
  ...played(BASS, BASS, BASS_LINE, 100),
  ...played(KEYS, KEYS, CHORDS, 200),
  ...played(HOOK_TRACK, HOOK_TRACK, HOOK, 300),
  ...played(PAD_TRACK, PAD_TRACK, PAD, 400),
];

export const HOOK_WORDS = ["Hold", "on", "to", "me", "now", "the", "night", "is", "cold", "and", "we", "are", "far", "home"];

export const SUNG_HOOK: NoteView[] = SONG_NOTES.map((note) =>
  note.trackId === HOOK_TRACK ? { ...note, lyric: HOOK_WORDS[note.noteId - 300] ?? "" } : note,
);

export const C5 = 72;
export const C_SHARP_5 = 73;
export const QUIET_TO_LOUD = [1, 24, 48, 64, 80, 104, 127];

export const sungQuietToLoud = (every: number): ProposedNote[] =>
  [C5, C_SHARP_5].flatMap((pitch, row) =>
    QUIET_TO_LOUD.map((velocity, place) => ({ pitch, startTick: place * every, durationTicks: every - every / 8, velocity, lyric: HOOK_WORDS[row * QUIET_TO_LOUD.length + place] })),
  );

export const notesOfTrackOne = (notes: readonly ProposedNote[]): NoteView[] => notes.map((note, place) => ({ ...note, clipId: 1, noteId: place + 1, trackId: 1 }));
const CRASH = 49;
const A_CRASH_EVERY_FOUR_BARS: Played[] = [
  [CRASH, 0, 0.25],
  [CRASH, 4 * BEATS_PER_BAR, 0.25],
];
export const BEAT_WITH_CRASHES: NoteView[] = [...SONG_NOTES, ...played(DRUMS, DRUMS, A_CRASH_EVERY_FOUR_BARS, 500)];

const A_MINOR = { root: 9, scale: "minor", pitchClasses: [9, 11, 0, 2, 4, 5, 7] };

export const song = (showing: number, changed: Partial<ProjectView> = {}): ProjectView => ({
  ...emptyProject,
  tempoBpm: 96,
  lengthBars: SONG_BARS,
  lengthTicks: SONG_BARS * BAR,
  cycleRange: { startTick: 0, endTick: SONG_BARS * BAR },
  cycleOn: false,
  key: A_MINOR,
  tracks: SONG_TRACKS,
  notes: SONG_NOTES,
  trackId: showing,
  ...changed,
});

export const MIXED_TRACKS: TrackView[] = SONG_TRACKS.map((shown) => {
  const mixed: Record<number, Partial<TrackView>> = {
    [DRUMS]: { volume: 0.9 },
    [BASS]: { volume: 0.75, pan: -10 },
    [KEYS]: { volume: 0.6, pan: 30 },
    [HOOK_TRACK]: { pan: -100, muted: true },
    [PAD_TRACK]: { volume: 0.5 },
  };
  return { ...shown, ...mixed[shown.id] };
});

export const NEW_PROJECT_BARS = 4;

export const newProject: ProjectView = {
  ...emptyProject,
  lengthBars: NEW_PROJECT_BARS,
  lengthTicks: NEW_PROJECT_BARS * BAR,
  cycleRange: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR },
  tracks: [track(1, "Synth", { clips: [clipOverBars(1, "Synth", 1, NEW_PROJECT_BARS, BAR)] })],
};

export const MELODY_ASKED = "Write a melody for bars 1 to 4.";
export const MELODY_SAID = "I wrote a rising melody over bars 1 to 4, ending high on G5. Have a listen and accept it if it works.";
export const REVIEW_HEADING = "What I'd change";
export const A_NOTE_THE_STAND_IN_REPLACES = "1.1.000 A3 1/4 v100";

export const writeMelody: ToolCall = {
  id: "preview-write",
  name: "write_notes",
  input: {
    track: "Synth",
    start_bar: 1,
    end_bar: 4,
    notes: A_NOTE_THE_STAND_IN_REPLACES,
    variation: "",
    extend: false,
    summary: "A rising melody over bars 1 to 4 that outlines A minor and ends on G5.",
  },
};

export const setProject = (id: string, input: object): ToolCall => ({
  id,
  name: "set_project",
  input: { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: null, ...input },
});
export const MELODY: ProposedNote[] = [57, 60, 64, 62, 64, 67, 69, 67, 69, 72, 71, 74, 76, 74, 77, 79].map((pitch, index) => ({
  pitch,
  startTick: index * BEAT,
  durationTicks: index % 4 === 3 ? BEAT * 0.9 : BEAT / 2,
  velocity: 100 - (index % 4) * 8,
  lyric: "",
}));

export const sceneOf = (name: string, project: ProjectView, rest: Partial<Omit<Scene, "name" | "project">> = {}): Scene => ({
  name,
  project,
  apiKey: PREVIEW_KEY,
  scripts: [],
  proposal: null,
  opening: NO_OPENING,
  plugins: NO_PLUGINS,
  aiApps: NO_AI_APPS,
  taughtSounds: [],
  phraseWillTeach: [],
  earlier: null,
  colourTheme: SAWS_OWN_COLOURS.name,
  preferences: [],
  wordStresses: {},
  ...rest,
});

export const LOWPASS = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter", drawn: false } as const;
export const DELAY = { id: "au:aufx:dely:appl", name: "AUDelay", maker: "Apple", kind: "Delay", drawn: false } as const;
export const NOT_INSTALLED = "au:aufx:Vrb1:Acme";
export const EFFECTS_FOUND: PluginsView = { ...NO_PLUGINS, effects: [LOWPASS, DELAY], notRunning: [{ of: { strip: "track", track: KEYS }, effect: 2, state: "missing" }] };
export const MATRIX_REVERB = { id: "au:aufx:mrev:appl", name: "AUMatrixReverb", maker: "Apple", kind: "Reverb", drawn: false } as const;
export const MASTER_THROUGH_EFFECTS = { masterEffects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], masterEffectsOn: [true, false, true] };
export const MASTER_EFFECTS_FOUND: PluginsView = { ...EFFECTS_FOUND, notRunning: [...EFFECTS_FOUND.notRunning, { of: { strip: "master" }, effect: 2, state: "missing" }] };
export const MIXED_THROUGH_EFFECTS: TrackView[] = MIXED_TRACKS.map((mixed) => (mixed.id === KEYS ? { ...mixed, effects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], effectsOn: [true, false, true] } : mixed));

const ECHO_BUS = 1;
export const ROOM_BUS = 2;
const PLATE_BUS = 3;
export const SEND_BUSES: BusView[] = [
  bus(ECHO_BUS, "Echo"),
  bus(ROOM_BUS, "Room"),
  bus(PLATE_BUS, "Plate"),
];
const ALL_SEND_BUSES = SEND_BUSES.map((bus) => bus.id);
export const SAWS_REVERB_FOUND = { id: SAWS_REVERB, name: "Reverb", maker: "SAW", kind: "Reverb", drawn: true } as const;
export const SAWS_FILTER_FOUND = { id: SAWS_FILTER, name: "Filter", maker: "SAW", kind: "Filter", drawn: true } as const;
export const KEYS_THROUGH_SAWS_FILTER: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [SAWS_FILTER_FOUND.id], effectsOn: [true] } : shown));
export const ON_KEYS = { strip: "track", track: KEYS } as const;
export const LOWPASS_LABEL = `${LOWPASS.name} (${LOWPASS.maker})`;
export const SENDING_TRACKS: TrackView[] = MIXED_THROUGH_EFFECTS.map((mixed) => {
  const sends: Record<number, SendView[]> = {
    [KEYS]: [
      { busId: ECHO_BUS, amount: 35, curve: [] },
      { busId: ROOM_BUS, amount: 20, curve: [] },
    ],
    [HOOK_TRACK]: [
      { busId: ECHO_BUS, amount: 15, curve: [] },
      { busId: ROOM_BUS, amount: 40, curve: [] },
      { busId: PLATE_BUS, amount: 60, curve: [] },
    ],
    [PAD_TRACK]: [{ busId: PLATE_BUS, amount: 50, curve: [] }],
  };
  const its = sends[mixed.id] ?? [];
  return { ...mixed, sends: its, busesItMaySendTo: ALL_SEND_BUSES.filter((bus) => !its.some((send) => send.busId === bus)) };
});

export const SOME_NOTES_KEPT_APART: TrackView[] = MIXED_TRACKS.map((shown) =>
  shown.id === DRUMS ? { ...shown, shownOnOthers: false } : shown.id === HOOK_TRACK ? { ...shown, showsOthers: false } : shown,
);
const ARRANGED_CLIPS: Record<number, TrackView["clips"]> = {
  [DRUMS]: [clipOverBars(DRUMS, "Beat", 3, 6, BAR)],
  [KEYS]: [clipOverBars(KEYS, "Verse", 1, 4, BAR), clipOverBars(KEYS + 10, "Chorus", 5, 4, BAR)],
  [PAD_TRACK]: [clipOverBars(PAD_TRACK, "Pad", 1, 2, BAR), clipOverBars(PAD_TRACK + 10, "Swell", 7, 2, BAR)],
};
export const ARRANGED_TRACKS: TrackView[] = SONG_TRACKS.map((shown) => ({ ...shown, clips: ARRANGED_CLIPS[shown.id] ?? shown.clips }));
const holdingClip = (note: NoteView) =>
  ARRANGED_TRACKS.find((each) => each.id === note.trackId)?.clips.find((clip) => note.startTick >= clip.startTick && note.startTick < clip.endTick);
export const ARRANGED_NOTES: NoteView[] = SONG_NOTES.flatMap((note) => {
  const clip = holdingClip(note);
  return clip ? [{ ...note, clipId: clip.id }] : [];
});

export const PLAYING_LEVELS: LevelView[] = [
  { track: DRUMS, level: 1, clipped: true },
  { track: BASS, level: 0.5, clipped: false },
  { track: KEYS, level: 0.12, clipped: false },
  { track: PAD_TRACK, level: 0.03, clipped: false },
];

export const PLAYING_MASTER: MasterSideView[] = [
  { side: "left", level: 0.71, clipped: false },
  { side: "right", level: 0.6, clipped: false },
];

const LENS_ASKED = "Open up the Keys chords in bars 5 to 8.";
const LENS_SAID = "I spread the Keys chords in bars 5 to 8 into rising arpeggios. Have a listen.";
const LENS_BARS = { startTick: 4 * BAR, endTick: SONG_BARS * BAR };
const keysInLensBars = SONG_NOTES.filter((note) => note.trackId === KEYS && note.startTick >= LENS_BARS.startTick);
const ARPEGGIOS: ProposedNote[] = [57, 60, 64, 69, 53, 57, 60, 65, 55, 59, 62, 67, 52, 56, 59, 64].map((pitch, index) => ({
  pitch,
  startTick: LENS_BARS.startTick + index * BEAT,
  durationTicks: BEAT * 0.9,
  velocity: 96 - (index % 4) * 6,
  lyric: "",
}));
const writeArpeggios: ToolCall = {
  id: "preview-lens",
  name: "write_notes",
  input: {
    track: "Keys",
    start_bar: 5,
    end_bar: 8,
    notes: A_NOTE_THE_STAND_IN_REPLACES,
    variation: "",
    extend: false,
    summary: "The chords in bars 5 to 8 spread into rising arpeggios.",
  },
};

export const lensScene = (name: string, colourTheme: string): Scene =>
  sceneOf(name, song(KEYS), {
    scripts: [asks(writeArpeggios), says(LENS_SAID)],
    proposal: { range: LENS_BARS, removed: keysInLensBars.map(({ clipId, noteId }) => ({ clipId, noteId })), added: ARPEGGIOS },
    opening: { type: "ask", question: LENS_ASKED, shows: LENS_SAID },
    colourTheme,
  });

const SAVED_LENSES = [
  { name: "Jazz-metal", parts: ["jazz.harmony", "metal.groove", "jazz.bass"] },
  { name: "Polka night", parts: ["polka.groove", "country.melody"] },
];

export const NARROWEST_CHAT: Partial<ProjectView> = { paneWidths: { trackList: 280, chat: 280 } };

export const lensPanelScene = (name: string, step: LensPanelStep, changed: Partial<ProjectView> = {}): Scene =>
  sceneOf(name, song(KEYS, { lens: "jazz", ...changed }), { opening: { type: "lensPanel", saved: SAVED_LENSES, step } });

export const SIXTEENTH_SECONDS = 0.15;

const hitsAt = (phrase: number, steps: number[]) => steps.map((step) => ({ phrase, seconds: 0.4 + step * SIXTEENTH_SECONDS }));

export const TAUGHT_PHRASE: TaughtSoundView[] = [
  { id: 0, pad: "kick", colour: 0, name: null, hits: hitsAt(0, [0, 3, 6, 8, 11]) },
  { id: 1, pad: "closed hat", colour: 1, name: null, hits: hitsAt(0, [2, 5, 7, 10, 13, 15]) },
  { id: 2, pad: "snare", colour: 2, name: null, hits: hitsAt(0, [4, 12]) },
  { id: 3, pad: "snare", colour: 3, name: "pencil tap", hits: hitsAt(0, [14]) },
];

const REAL_PROJECT_COPIES = 5;
const copiedId = (id: number, take: number) => id + 1000 * take;
export const REAL_SIZED_TRACKS: TrackView[] = Array.from({ length: REAL_PROJECT_COPIES }, (_, take) =>
  MIXED_TRACKS.map((each) =>
    take === 0 ? each : { ...each, id: copiedId(each.id, take), name: `${each.name} ${take + 1}`, clips: each.clips.map((clip) => ({ ...clip, id: copiedId(clip.id, take) })) },
  ),
).flat();
export const REAL_SIZED_BUSES: BusView[] = ["Drum Bus", "Vocals", "Room", "Keys Bus"].map((name, index) => bus(900 + index, name));
export const REAL_SIZED_LEVELS: LevelView[] = REAL_SIZED_TRACKS.map((each, index) => ({ track: each.id, level: ((index % 7) + 1) / 8, clipped: false }));
export const THREE_TRACKS: TrackView[] = MIXED_TRACKS.slice(0, 3);
export const THREE_TRACKS_NOTES: NoteView[] = SONG_NOTES.filter((note) => THREE_TRACKS.some((each) => each.id === note.trackId));
