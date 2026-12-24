import type { AiAppsView, BusView, EffectControl, EffectKnobsView, LevelView, MasterSideView, NoteView, PluginsView, Preference, ProjectView, ProposedNote, SavedChatEntry, SendView, SetAsideView, TakeHitView, TakeView, TaughtSoundView, TrackView } from "../bridge";
import { SAWS_FILTER, SAWS_REVERB } from "../drawnEffects";
import { SAWS_OWN_COLOURS } from "../themes/gallery";
import { bus, clipOverBars, effectKnobsOf, emptyProject, type FakeHit, knobNotOffered, NO_AI_APPS, sawsFilterControls, track } from "../testing/fakeBridge";
import type { ToolCall } from "../model/provider";
import { asks, callOn, says } from "../testing/scriptedProvider";
import { aReading, drumsAt } from "../testing/toneFixture";
import type { Opening, Scene } from "./scenes";

export const BEAT = emptyProject.ticksPerBeat;
export const BAR = emptyProject.ticksPerBar;
export const BEATS_PER_BAR = BAR / BEAT;
export const SONG_BARS = 8;
export const PREVIEW_KEY = "preview-key";
export const NO_OPENING: Opening = { type: "none" };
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

export const everyBar = (bars: number, firstBar: number, oneBar: Played[]): Played[] =>
  Array.from({ length: bars }, (_, bar) => oneBar.map(([pitch, beat, beats, velocity]): Played => [pitch, (firstBar - 1 + bar) * BEATS_PER_BAR + beat, beats, velocity])).flat();

export const KICK = 36;
export const SNARE = 38;
export const CLOSED_HAT = 42;

export const BEAT_BAR: Played[] = [
  [KICK, 0, 0.25],
  [CLOSED_HAT, 0.5, 0.25, 70],
  [SNARE, 1, 0.25],
  [CLOSED_HAT, 1.5, 0.25, 70],
  [KICK, 2, 0.25],
  [KICK, 2.5, 0.25, 80],
  [SNARE, 3, 0.25],
  [CLOSED_HAT, 3.5, 0.25, 70],
];

export const BASS_LINE: Played[] = [33, 33, 29, 29, 36, 36, 31, 31].flatMap((root, bar): Played[] => [
  [root, bar * BEATS_PER_BAR, 1.5],
  [root, bar * BEATS_PER_BAR + 2, 1],
  [root + 7, bar * BEATS_PER_BAR + 3, 1, 85],
]);

export const CHORDS: Played[] = [
  [57, 60, 64],
  [53, 57, 60],
  [60, 64, 67],
  [55, 59, 62],
].flatMap((chord, index) => chord.map((pitch): Played => [pitch, index * 8, 7.5, 80]));

export const HOOK: Played[] = [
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

export const PAD: Played[] = [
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

export const wholeSong = (id: number, name: string) => [clipOverBars(id, name, 1, SONG_BARS, BAR)];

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
export const FIRST_HOOK_BEAT = 16;

export const quietToLoudOn = (pitch: number, firstBeat: number): Played[] => QUIET_TO_LOUD.map((velocity, place) => [pitch, firstBeat + place, 1, velocity]);

export const SUNG_QUIET_TO_LOUD: NoteView[] = [
  ...SONG_NOTES.filter((note) => note.trackId !== HOOK_TRACK),
  ...played(HOOK_TRACK, HOOK_TRACK, [...quietToLoudOn(C5, FIRST_HOOK_BEAT), ...quietToLoudOn(C_SHARP_5, FIRST_HOOK_BEAT + QUIET_TO_LOUD.length)], 300).map((note, place) => ({ ...note, lyric: HOOK_WORDS[place] })),
];

export const WORDS_MARKED: Pick<ProjectView, "stressOverrides" | "syllableSplits" | "wordWays"> = {
  stressOverrides: { en: { the: "1", tonight: "01" } },
  syllableSplits: { en: { tonight: "to-night", fire: "fi-re" } },
  wordWays: { en: { either: "AY1 DH ER0" } },
};

export const CRASH = 49;
export const A_CRASH_EVERY_FOUR_BARS: Played[] = [
  [CRASH, 0, 0.25],
  [CRASH, 4 * BEATS_PER_BAR, 0.25],
];
export const BEAT_WITH_CRASHES: NoteView[] = [...SONG_NOTES, ...played(DRUMS, DRUMS, A_CRASH_EVERY_FOUR_BARS, 500)];

export const A_MINOR = { root: 9, scale: "minor", pitchClasses: [9, 11, 0, 2, 4, 5, 7] };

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
export const STILL_THINKING = "Let me read bars 5 to 8 of Vox Hook first…";
export const REVIEW_ASKED = "What would you change about this song?";
export const REVIEW_HEADING = "What I'd change";
export const REVIEW_SAID = `It sits well in A minor at this tempo.
- The **drums** keep a steady backbeat.
- The bass follows the roots of \`Am F C G\`.

## ${REVIEW_HEADING}
1. **The hook barely varies.** Bars 5 to 8 repeat bars 1 to 4 note for note.
   - Lift the last note of bar 8 to *E5*.
   - Leave a rest before the chorus.
2. **The pad masks the keys.** Pull it down 3 dB.

| Bar | Chord |
|---|---|
| 5 | Am |
| 6 | F |

\`\`\`
5.1.000 E5 1/4 v96
\`\`\`
C#, bar_3 and 5 * 3 stay as written.`;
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

export const STILL_WRITING_SAID = "Writing the melody now, then a second take";

export const FIRST_CALL = callOn({ input: 14, cacheWritten1h: 45_600, output: 2_350 });
export const SECOND_CALL = callOn({ input: 220, cacheWritten1h: 2_600, cacheRead: 45_600, output: 410 });

export const pluckRow = (notes: number, removed: number) => ({
  name: "Synth",
  notes: notes + removed,
  kinds: [
    { kind: "new", notes },
    { kind: "removed", notes: removed },
  ].filter((count) => count.notes > 0),
  summary: "A plucked line that climbs through the bar.",
});

export const KEPT_ID = 3;

export const EARLIER_CARDS: SavedChatEntry[] = [
  { from: "user", text: "Give me a background line, two ways." },
  { from: "claude", text: "Two takes: a busy one and a sparse background.", proposal: { outcome: "accepted", variation: "background", added: 40, undone: false, tracks: [pluckRow(40, 25)] } },
  { from: "user", text: "Try a bass under it." },
  { from: "claude", text: "Here is a walking bass.", proposal: { outcome: "discarded" } },
  { from: "user", text: "Double the line an octave up." },
  { from: "claude", text: "Doubled an octave up.", proposal: { outcome: "setaside", id: KEPT_ID } },
];

export const KEPT_OCTAVE_UP: SetAsideView = {
  id: KEPT_ID,
  why: "rejected",
  pickedForAll: 0,
  variations: [{ label: "" }],
  tracks: [{ ...pluckRow(12, 0), trackId: 1, picked: 0 }],
  cantBringBack: null,
};

export const CHORUS_ASKED = "Give the chorus more lift.";
export const CHORUS_QUESTIONS: ToolCall = {
  id: "preview-questions",
  name: "ask_user",
  input: {
    questions: [
      {
        question: "How should the chorus lift?",
        choices: [
          { label: "Push the tempo to 104", line: "A clear rise in drive; the verse stays at 96." },
          { label: "Add a pad an octave up", line: "Same tempo, wider and brighter." },
          { label: "Drop the drums for bar 5", line: "A breath before the chorus lands." },
        ],
        recommended: 1,
      },
      {
        question: "Keep the bass line as it is?",
        choices: [
          { label: "Keep it", line: "" },
          { label: "Let it follow the new part", line: "Rewritten to sit under the chorus." },
        ],
        recommended: -1,
      },
    ],
  },
};

export const VERSE_ASKED = "Build the verse: drums, bass and chords.";
export const VERSE_SO_FAR = "Drums are in. Writing the bass now…";
export const verseChecklist = (id: string, drums: string, bass: string): ToolCall => ({
  id,
  name: "update_checklist",
  input: {
    title: "Building the verse",
    steps: [
      { step: "Drums", state: drums },
      { step: "Bass", state: bass },
      { step: "Chords", state: "not_started" },
    ],
  },
});

export const SETTINGS_ASKED = "Make it eight bars, a bit slower, and call the synth Lead.";
export const SETTINGS_SAID = "Eight bars at 96 bpm, and the synth is Lead now.";
export const setProject = (id: string, input: object): ToolCall => ({
  id,
  name: "set_project",
  input: { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: null, ...input },
});
export const renameSynth: ToolCall = {
  id: "preview-rename",
  name: "change_track",
  input: { operation: "rename", track: "Synth", name: "Lead", sound: "none" },
};

export const SUNG_LINE_ASKED = "Write a sung line for bars 1 to 4.";
export const SUNG_LINE_SAID = "I wrote a sung line over bars 1 to 4 on C5 and C#5, from a whisper to full voice. Press Original to hear what was there.";

export const sungFromQuietToLoud = (pitch: number, firstWord: number): ProposedNote[] =>
  QUIET_TO_LOUD.map((velocity, place) => ({ pitch, startTick: place * 2 * BEAT, durationTicks: 2 * BEAT - BEAT / 4, velocity, lyric: HOOK_WORDS[firstWord + place] }));

export const SUNG_LINE: ProposedNote[] = [...sungFromQuietToLoud(C5, 0), ...sungFromQuietToLoud(C_SHARP_5, QUIET_TO_LOUD.length)];

export const writeSungLine: ToolCall = {
  id: "preview-sung-line",
  name: "write_notes",
  input: {
    track: "Synth",
    start_bar: 1,
    end_bar: 4,
    notes: A_NOTE_THE_STAND_IN_REPLACES,
    variation: "",
    extend: false,
    summary: "A sung line over bars 1 to 4 on C5 and C#5, from a whisper to full voice.",
  },
};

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
  ...rest,
});

export const LOWPASS = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter", drawn: false } as const;
export const DELAY = { id: "au:aufx:dely:appl", name: "AUDelay", maker: "Apple", kind: "Delay", drawn: false } as const;
export const NOT_INSTALLED = "au:aufx:Vrb1:Acme";
export const EFFECTS_FOUND: PluginsView = { ...NO_PLUGINS, effects: [LOWPASS, DELAY], notRunning: [{ of: { strip: "track", track: KEYS }, effect: 2, state: "missing" }] };
export const MATRIX_REVERB = { id: "au:aufx:mrev:appl", name: "AUMatrixReverb", maker: "Apple", kind: "Reverb", drawn: false } as const;
export const REVERB_FOUND: PluginsView = { ...NO_PLUGINS, effects: [LOWPASS, DELAY, MATRIX_REVERB] };
export const REVERB_ASKED = "Put some reverb on the keys.";
export const REVERB_SAID = "Keys sends 25% to a new Reverb bus, through your AUMatrixReverb.";
export const settingUpReverb = (id: string, input: object): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "add_bus", track: "", name: "", sound: "none", amount: 0, setting: "none", points: [], plugin: "", sound_settings: "", controls: "", ...input },
});
export const MASTER_THROUGH_EFFECTS = { masterEffects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], masterEffectsOn: [true, false, true] };
export const MASTER_EFFECTS_FOUND: PluginsView = { ...EFFECTS_FOUND, notRunning: [...EFFECTS_FOUND.notRunning, { of: { strip: "master" }, effect: 2, state: "missing" }] };
export const INSTRUMENT = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };
export const INSTRUMENT_NOT_INSTALLED = "au:aumu:Smpl:Acme";
export const INSTRUMENTS_FOUND: PluginsView = { ...NO_PLUGINS, found: [INSTRUMENT], notRunning: [{ of: { strip: "track", track: PAD_TRACK }, state: "missing" }] };
export const PLAYING_PLUGINS: TrackView[] = SONG_TRACKS.map((shown) =>
  shown.id === KEYS ? { ...shown, plugin: INSTRUMENT.id, pluginSound: "80's Sci-Fi Movie" } : shown.id === PAD_TRACK ? { ...shown, plugin: INSTRUMENT_NOT_INSTALLED } : shown,
);
export const KEYS_THROUGH_EFFECTS: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], effectsOn: [true, false, true] } : shown));
export const MIXED_THROUGH_EFFECTS: TrackView[] = MIXED_TRACKS.map((mixed) => (mixed.id === KEYS ? { ...mixed, effects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], effectsOn: [true, false, true] } : mixed));

export const ECHO_BUS = 1;
export const ROOM_BUS = 2;
export const PLATE_BUS = 3;
export const SEND_BUSES: BusView[] = [
  bus(ECHO_BUS, "Echo"),
  bus(ROOM_BUS, "Room"),
  bus(PLATE_BUS, "Plate"),
];
export const ALL_SEND_BUSES = SEND_BUSES.map((bus) => bus.id);
export const SAWS_REVERB_FOUND = { id: SAWS_REVERB, name: "Reverb", maker: "SAW", kind: "Reverb", drawn: true } as const;
export const SAWS_FILTER_FOUND = { id: SAWS_FILTER, name: "Filter", maker: "SAW", kind: "Filter", drawn: true } as const;
export const KEYS_THROUGH_SAWS_FILTER: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [SAWS_FILTER_FOUND.id], effectsOn: [true] } : shown));
export const ON_KEYS = { strip: "track", track: KEYS } as const;
export const KEYS_THROUGH_PLUGINS: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [LOWPASS.id, NOT_INSTALLED], effectsOn: [true, true] } : shown));
export const KEYS_LOWPASS_SLOT = 910;
export const KEYS_MISSING_SLOT = 911;
export const LOWPASS_LABEL = `${LOWPASS.name} (${LOWPASS.maker})`;
export const A_KNOB_THE_LOWPASS_TOOK_AWAY = 7;
export const A_KNOB_OF_THE_MISSING_PLUGIN = 2;
export const LOWPASS_CONTROLS: EffectControl[] = [
  { id: 0, name: "Cutoff", unit: "Hz", least: 10, most: 21800, value: 6900, rest: 6900, valueNames: [], row: 0 },
  { id: 1, name: "Resonance", unit: "dB", least: -20, most: 40, value: 0, rest: 0, valueNames: [], row: 0 },
];
export const LOWPASS_READ = effectKnobsOf(ON_KEYS, 0, KEYS_LOWPASS_SLOT, LOWPASS_LABEL, LOWPASS_CONTROLS, {
  0: [
    { tick: 0, value: 0.3, bend: 0.4 },
    { tick: 4 * BAR, value: 0.95 },
  ],
});
export const KEYS_PLUGIN_KNOBS: EffectKnobsView[] = [
  {
    ...LOWPASS_READ,
    knobs: [
      ...LOWPASS_READ.knobs,
      knobNotOffered(A_KNOB_THE_LOWPASS_TOOK_AWAY, [
        { tick: 0, value: 0.6 },
        { tick: 4 * BAR, value: 0.2 },
      ]),
    ],
  },
  {
    of: ON_KEYS,
    place: 1,
    slot: KEYS_MISSING_SLOT,
    effect: NOT_INSTALLED,
    state: "missing",
    knobs: [
      knobNotOffered(A_KNOB_OF_THE_MISSING_PLUGIN, [
        { tick: 0, value: 0.1 },
        { tick: 2 * BAR, value: 0.8 },
        { tick: 4 * BAR, value: 0.4 },
      ]),
    ],
  },
];
export const LOWPASS_CUTOFF_LANE = `${LOWPASS_LABEL} \u203a Cutoff`;
export const LOWPASS_KNOB_GONE_LANE = `${LOWPASS_LABEL} \u203a Knob ${A_KNOB_THE_LOWPASS_TOOK_AWAY}`;
export const MISSING_PLUGINS_LANE = `${NOT_INSTALLED} \u203a Knob ${A_KNOB_OF_THE_MISSING_PLUGIN}`;
export const KEYS_FILTER_SLOT = 900;
export const KEYS_FILTER_SWEPT = [
  effectKnobsOf({ strip: "track", track: KEYS }, 0, KEYS_FILTER_SLOT, "Filter (SAW)", sawsFilterControls(0, 20000, 0, [0, 50, 0]), {
    1: [
      { tick: 0, value: 0.25, bend: 0.4 },
      { tick: 4 * BAR, value: 1 },
    ],
    3: [
      { tick: 0, value: 0 },
      { tick: 4 * BAR, value: 3 / 9 },
      { tick: 6 * BAR, value: 4 / 9 },
      { tick: 7 * BAR, value: 5 / 9 },
    ],
  }),
];
export const ROOM_THROUGH_SAWS_REVERB: BusView[] = SEND_BUSES.map((shown) => (shown.id === ROOM_BUS ? { ...shown, effects: [SAWS_REVERB_FOUND.id], effectsOn: [true] } : shown));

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

export const DRUM_BUS = 4;
export const VOCAL_BUS = 5;
export const ROUTED_BUSES: BusView[] = [
  bus(DRUM_BUS, "Drum Bus", { effects: [LOWPASS.id], effectsOn: [true], keptHeardBy: ["Drums"], busesItMaySendTo: [VOCAL_BUS] }),
  bus(VOCAL_BUS, "Vocals", { volume: 0.8, pan: -10, busesItMaySendTo: [DRUM_BUS] }),
];
export const ROUTED_TRACKS: TrackView[] = MIXED_THROUGH_EFFECTS.map((mixed) => {
  const outputBus = mixed.id === DRUMS || mixed.id === BASS ? DRUM_BUS : mixed.id === HOOK_TRACK ? VOCAL_BUS : null;
  return { ...mixed, outputBus, soloed: mixed.id === DRUMS, busesItMaySendTo: [DRUM_BUS, VOCAL_BUS] };
});
export const PLAYING_BUS_LEVELS = [
  { bus: DRUM_BUS, level: 0.6, clipped: false },
  { bus: VOCAL_BUS, level: 0.3, clipped: false },
];

export const HOOK_BREATHIER: TrackView[] = SONG_TRACKS.map((shown) =>
  shown.id === HOOK_TRACK && shown.soundSettings !== null
    ? { ...shown, soundSettings: { ...shown.soundSettings, breath: 0.15, vibratoDepth: 0.008, releaseS: 0.3 } }
    : shown,
);

export const SOME_NOTES_KEPT_APART: TrackView[] = MIXED_TRACKS.map((shown) =>
  shown.id === DRUMS ? { ...shown, shownOnOthers: false } : shown.id === HOOK_TRACK ? { ...shown, showsOthers: false } : shown,
);
export const DRUMS_BASS_AND_PAD_FOLDED: TrackView[] = MIXED_TRACKS.map((shown) => ({ ...shown, folded: [DRUMS, BASS, PAD_TRACK].includes(shown.id) }));

export const ARRANGED_CLIPS: Record<number, TrackView["clips"]> = {
  [DRUMS]: [clipOverBars(DRUMS, "Beat", 3, 6, BAR)],
  [KEYS]: [clipOverBars(KEYS, "Verse", 1, 4, BAR), clipOverBars(KEYS + 10, "Chorus", 5, 4, BAR)],
  [PAD_TRACK]: [clipOverBars(PAD_TRACK, "Pad", 1, 2, BAR), clipOverBars(PAD_TRACK + 10, "Swell", 7, 2, BAR)],
};
export const ARRANGED_TRACKS: TrackView[] = SONG_TRACKS.map((shown) => ({ ...shown, clips: ARRANGED_CLIPS[shown.id] ?? shown.clips }));
export const ARRANGED_THREE_TIMES: TrackView[] = [1, 2, 3].flatMap((take) =>
  ARRANGED_TRACKS.map((each) =>
    take === 1 ? each : { ...each, id: each.id + 100 * take, name: `${each.name} ${take}`, clips: each.clips.map((clip) => ({ ...clip, id: clip.id + 1000 * take })) },
  ),
);
export const BIG_SONG_COPIES = 20;
export const copyId = (id: number, take: number) => id + 1000 * take;
export const BIG_SONG_TRACKS: TrackView[] = Array.from({ length: BIG_SONG_COPIES }, (_, take) =>
  ARRANGED_TRACKS.map((each) =>
    take === 0 ? each : { ...each, id: copyId(each.id, take), name: `${each.name} ${take + 1}`, clips: each.clips.map((clip) => ({ ...clip, id: copyId(clip.id, take) })) },
  ),
).flat();
export const holdingClip = (note: NoteView) =>
  ARRANGED_TRACKS.find((each) => each.id === note.trackId)?.clips.find((clip) => note.startTick >= clip.startTick && note.startTick < clip.endTick);
export const ARRANGED_NOTES: NoteView[] = SONG_NOTES.flatMap((note) => {
  const clip = holdingClip(note);
  return clip ? [{ ...note, clipId: clip.id }] : [];
});

export const BIG_SONG_NOTES: NoteView[] = Array.from({ length: BIG_SONG_COPIES }, (_, take) =>
  ARRANGED_NOTES.map((note) => (take === 0 ? note : { ...note, trackId: copyId(note.trackId, take), clipId: copyId(note.clipId, take), noteId: copyId(note.noteId, take) })),
).flat();

export const TWO_APPS_ALLOWED: AiAppsView = {
  ...NO_AI_APPS,
  on: true,
  apps: [
    { name: "Claude Desktop", connected: true },
    { name: "Cursor", connected: false },
  ],
};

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

export const LENS_ASKED = "Open up the Keys chords in bars 5 to 8.";
export const LENS_SAID = "I spread the Keys chords in bars 5 to 8 into rising arpeggios. Have a listen.";
export const LENS_BARS = { startTick: 4 * BAR, endTick: SONG_BARS * BAR };
export const keysInLensBars = SONG_NOTES.filter((note) => note.trackId === KEYS && note.startTick >= LENS_BARS.startTick);
export const ARPEGGIOS: ProposedNote[] = [57, 60, 64, 69, 53, 57, 60, 65, 55, 59, 62, 67, 52, 56, 59, 64].map((pitch, index) => ({
  pitch,
  startTick: LENS_BARS.startTick + index * BEAT,
  durationTicks: BEAT * 0.9,
  velocity: 96 - (index % 4) * 6,
  lyric: "",
}));
export const writeArpeggios: ToolCall = {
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

export const REMEMBERED: Preference[] = [
  { text: "Likes swung drums", added: "2026-12-02" },
  { text: "Keeps the bass simple under a busy melody", added: "2026-12-09" },
  { text: "Writes in minor keys more often than major", added: "2026-12-14" },
];

export const COLOURS_SHOWN = ["Midnight", "Sunset", "Forest", "Sand"] as const;

export const colouredScenes: Record<string, () => Scene> = Object.fromEntries(
  COLOURS_SHOWN.map((theme) => {
    const name = `colours-${theme.toLowerCase()}`;
    return [name, () => lensScene(name, theme)];
  }),
);


export const TONE_READ = aReading({
  examples: 4,
  tempo: [
    { bpm: 92.5, group: 0, fold: "asRead", examples: [0, 1, 2], drums: drumsAt(16, [0, 1, 2, 3]) },
    { bpm: 46.3, group: 0, fold: "half", examples: [0, 1, 2], drums: drumsAt(16, [0, 1, 2, 3]) },
    { bpm: 185, group: 0, fold: "double", examples: [0, 1, 2], drums: null },
    { bpm: 140, group: 1, fold: "asRead", examples: [3], drums: null },
    { bpm: 70, group: 1, fold: "half", examples: [3], drums: null },
    { bpm: 280, group: 1, fold: "double", examples: [3], drums: null },
  ],
  tempoSelected: 0,
  key: [
    { root: 9, minor: true, examples: [0, 1], strength: 1.6, relativeRoot: 0 },
    { root: 0, minor: false, examples: [2, 3], strength: 1.3, relativeRoot: 9 },
  ],
  keySelected: null,
  swing: [{ step: "1/16", percent: 58, low: 56, high: 61, examples: [0, 1, 2] }],
  swingSelected: 0,
});

export const SIXTEENTH_SECONDS = 0.15;

export const hitsAt = (phrase: number, steps: number[]) => steps.map((step) => ({ phrase, seconds: 0.4 + step * SIXTEENTH_SECONDS }));

export const TAUGHT_PHRASE: TaughtSoundView[] = [
  { id: 0, pad: "kick", colour: 0, name: null, hits: hitsAt(0, [0, 3, 6, 8, 11]) },
  { id: 1, pad: "closed hat", colour: 1, name: null, hits: hitsAt(0, [2, 5, 7, 10, 13, 15]) },
  { id: 2, pad: "snare", colour: 2, name: null, hits: hitsAt(0, [4, 12]) },
  { id: 3, pad: "snare", colour: 3, name: "pencil tap", hits: hitsAt(0, [14]) },
];

export const takeHit = (step: number, pad: string, colour: number | null, unclear = false): TakeHitView => ({
  seconds: step * SIXTEENTH_SECONDS,
  pad,
  sound: colour,
  colour,
  unclear,
});

export const A_TAKE: Omit<TakeView, "taught"> = {
  track: "Drums",
  hits: [
    takeHit(0, "kick", 0),
    takeHit(2, "closed hat", 1),
    takeHit(4, "snare", 2),
    takeHit(5, "kick", 0, true),
    takeHit(6, "closed hat", 1),
    takeHit(8, "kick", 0),
    takeHit(10, "closed hat", 1),
    takeHit(12, "snare", 2),
    takeHit(13, "snare", 3, true),
    takeHit(14, "closed hat", 1),
  ],
};

export const NEXT_PHRASE: FakeHit[] = [
  ...[0, 6, 8].map((step) => ({ pad: "kick", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 0 })),
  ...[2, 10].map((step) => ({ pad: "closed hat", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 1 })),
  ...[4, 12].map((step) => ({ pad: "open hat", seconds: 0.3 + step * SIXTEENTH_SECONDS })),
];
