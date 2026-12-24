import type { AiAppsView, BusLevelView, BusView, EffectControl, EffectKnobsView, ExamplesPicked, FileMenuItem, LevelView, MasterSideView, NoteView, PluginsView, Preference, ProjectOpening, ProjectView, ProposedNote, SavedChatEntry, SendView, SetAsideView, TakeHitView, TakeView, TaughtSoundView, ToneExample, ToneReading, TrackView } from "../bridge";
import { SAWS_FILTER, SAWS_REVERB } from "../drawnEffects";
import { SAWS_OWN_COLOURS } from "../themes/gallery";
import type { SettingsPane } from "../settings/settingsPanes";
import type { TrackHeadPart } from "../trackHeads";
import { bus, clipOverBars, effectKnobsOf, emptyProject, type FakeHit, knobNotOffered, NO_AI_APPS, type NextProposal, sawsFilterControls, track } from "../testing/fakeBridge";
import { THIRTEEN_PADS, TWENTY_THREE_PADS } from "../testing/kits";
import type { ToolCall } from "../model/provider";
import { asks, callOn, says, spends, stalls, type Script } from "../testing/scriptedProvider";
import { anExample, aReading, drumsAt } from "../testing/toneFixture";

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

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;
const BEATS_PER_BAR = BAR / BEAT;
const SONG_BARS = 8;
const PREVIEW_KEY = "preview-key";
const NO_OPENING: Opening = { type: "none" };
const NO_PLUGINS: PluginsView = { scanning: false, found: [], effects: [], notRunning: [] };

type Played = [pitch: number, beat: number, beats: number, velocity?: number];

const played = (trackId: number, clipId: number, notes: Played[], firstNoteId: number): NoteView[] =>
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

const DRUMS = 1;
const BASS = 2;
const KEYS = 3;
const HOOK_TRACK = 4;
const PAD_TRACK = 5;

const wholeSong = (id: number, name: string) => [clipOverBars(id, name, 1, SONG_BARS, BAR)];

const SONG_TRACKS: TrackView[] = [
  track(DRUMS, "Drums", { sound: "drums", clips: wholeSong(DRUMS, "Beat") }),
  track(BASS, "Bass", { sound: "bass", clips: wholeSong(BASS, "Bassline") }),
  track(KEYS, "Keys", { sound: "epiano", clips: wholeSong(KEYS, "Chords") }),
  track(HOOK_TRACK, "Vox Hook", { sound: "flute", clips: [clipOverBars(HOOK_TRACK, "Hook", 5, 4, BAR)] }),
  track(PAD_TRACK, "Pad", { sound: "warm-pad", clips: wholeSong(PAD_TRACK, "Pad") }),
];

const SONG_NOTES: NoteView[] = [
  ...played(DRUMS, DRUMS, everyBar(SONG_BARS, 1, BEAT_BAR), 1),
  ...played(BASS, BASS, BASS_LINE, 100),
  ...played(KEYS, KEYS, CHORDS, 200),
  ...played(HOOK_TRACK, HOOK_TRACK, HOOK, 300),
  ...played(PAD_TRACK, PAD_TRACK, PAD, 400),
];

const HOOK_WORDS = ["Hold", "on", "to", "me", "now", "the", "night", "is", "cold", "and", "we", "are", "far", "home"];

const SUNG_HOOK: NoteView[] = SONG_NOTES.map((note) =>
  note.trackId === HOOK_TRACK ? { ...note, lyric: HOOK_WORDS[note.noteId - 300] ?? "" } : note,
);

const C5 = 72;
const C_SHARP_5 = 73;
const QUIET_TO_LOUD = [1, 24, 48, 64, 80, 104, 127];
const FIRST_HOOK_BEAT = 16;

const quietToLoudOn = (pitch: number, firstBeat: number): Played[] => QUIET_TO_LOUD.map((velocity, place) => [pitch, firstBeat + place, 1, velocity]);

const SUNG_QUIET_TO_LOUD: NoteView[] = [
  ...SONG_NOTES.filter((note) => note.trackId !== HOOK_TRACK),
  ...played(HOOK_TRACK, HOOK_TRACK, [...quietToLoudOn(C5, FIRST_HOOK_BEAT), ...quietToLoudOn(C_SHARP_5, FIRST_HOOK_BEAT + QUIET_TO_LOUD.length)], 300).map((note, place) => ({ ...note, lyric: HOOK_WORDS[place] })),
];

const WORDS_MARKED: Pick<ProjectView, "stressOverrides" | "syllableSplits" | "wordWays"> = {
  stressOverrides: { en: { the: "1", tonight: "01" } },
  syllableSplits: { en: { tonight: "to-night", fire: "fi-re" } },
  wordWays: { en: { either: "AY1 DH ER0" } },
};

const CRASH = 49;
const A_CRASH_EVERY_FOUR_BARS: Played[] = [
  [CRASH, 0, 0.25],
  [CRASH, 4 * BEATS_PER_BAR, 0.25],
];
const BEAT_WITH_CRASHES: NoteView[] = [...SONG_NOTES, ...played(DRUMS, DRUMS, A_CRASH_EVERY_FOUR_BARS, 500)];

const A_MINOR = { root: 9, scale: "minor", pitchClasses: [9, 11, 0, 2, 4, 5, 7] };

const song = (showing: number, changed: Partial<ProjectView> = {}): ProjectView => ({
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

const MIXED_TRACKS: TrackView[] = SONG_TRACKS.map((shown) => {
  const mixed: Record<number, Partial<TrackView>> = {
    [DRUMS]: { volume: 0.9 },
    [BASS]: { volume: 0.75, pan: -10 },
    [KEYS]: { volume: 0.6, pan: 30 },
    [HOOK_TRACK]: { pan: -100, muted: true },
    [PAD_TRACK]: { volume: 0.5 },
  };
  return { ...shown, ...mixed[shown.id] };
});

const NEW_PROJECT_BARS = 4;

const newProject: ProjectView = {
  ...emptyProject,
  lengthBars: NEW_PROJECT_BARS,
  lengthTicks: NEW_PROJECT_BARS * BAR,
  cycleRange: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR },
  tracks: [track(1, "Synth", { clips: [clipOverBars(1, "Synth", 1, NEW_PROJECT_BARS, BAR)] })],
};

const MELODY_ASKED = "Write a melody for bars 1 to 4.";
const MELODY_SAID = "I wrote a rising melody over bars 1 to 4, ending high on G5. Have a listen and accept it if it works.";
const STILL_THINKING = "Let me read bars 5 to 8 of Vox Hook first…";
const REVIEW_ASKED = "What would you change about this song?";
const REVIEW_HEADING = "What I'd change";
const REVIEW_SAID = `It sits well in A minor at this tempo.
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
const A_NOTE_THE_STAND_IN_REPLACES = "1.1.000 A3 1/4 v100";

const writeMelody: ToolCall = {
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

const STILL_WRITING_SAID = "Writing the melody now, then a second take";

const FIRST_CALL = callOn({ input: 14, cacheWritten1h: 45_600, output: 2_350 });
const SECOND_CALL = callOn({ input: 220, cacheWritten1h: 2_600, cacheRead: 45_600, output: 410 });

const pluckRow = (notes: number, removed: number) => ({
  name: "Synth",
  notes: notes + removed,
  kinds: [
    { kind: "new", notes },
    { kind: "removed", notes: removed },
  ].filter((count) => count.notes > 0),
  summary: "A plucked line that climbs through the bar.",
});

const KEPT_ID = 3;

const EARLIER_CARDS: SavedChatEntry[] = [
  { from: "user", text: "Give me a background line, two ways." },
  { from: "claude", text: "Two takes: a busy one and a sparse background.", proposal: { outcome: "accepted", variation: "background", added: 40, undone: false, tracks: [pluckRow(40, 25)] } },
  { from: "user", text: "Try a bass under it." },
  { from: "claude", text: "Here is a walking bass.", proposal: { outcome: "discarded" } },
  { from: "user", text: "Double the line an octave up." },
  { from: "claude", text: "Doubled an octave up.", proposal: { outcome: "setaside", id: KEPT_ID } },
];

const KEPT_OCTAVE_UP: SetAsideView = {
  id: KEPT_ID,
  why: "rejected",
  pickedForAll: 0,
  variations: [{ label: "" }],
  tracks: [{ ...pluckRow(12, 0), trackId: 1, picked: 0 }],
  cantBringBack: null,
};

const CHORUS_ASKED = "Give the chorus more lift.";
const CHORUS_QUESTIONS: ToolCall = {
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

const VERSE_ASKED = "Build the verse: drums, bass and chords.";
const VERSE_SO_FAR = "Drums are in. Writing the bass now…";
const verseChecklist = (id: string, drums: string, bass: string): ToolCall => ({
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

const SETTINGS_ASKED = "Make it eight bars, a bit slower, and call the synth Lead.";
const SETTINGS_SAID = "Eight bars at 96 bpm, and the synth is Lead now.";
const setProject = (id: string, input: object): ToolCall => ({
  id,
  name: "set_project",
  input: { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: null, ...input },
});
const renameSynth: ToolCall = {
  id: "preview-rename",
  name: "change_track",
  input: { operation: "rename", track: "Synth", name: "Lead", sound: "none" },
};

const SUNG_LINE_ASKED = "Write a sung line for bars 1 to 4.";
const SUNG_LINE_SAID = "I wrote a sung line over bars 1 to 4 on C5 and C#5, from a whisper to full voice. Press Original to hear what was there.";

const sungFromQuietToLoud = (pitch: number, firstWord: number): ProposedNote[] =>
  QUIET_TO_LOUD.map((velocity, place) => ({ pitch, startTick: place * 2 * BEAT, durationTicks: 2 * BEAT - BEAT / 4, velocity, lyric: HOOK_WORDS[firstWord + place] }));

const SUNG_LINE: ProposedNote[] = [...sungFromQuietToLoud(C5, 0), ...sungFromQuietToLoud(C_SHARP_5, QUIET_TO_LOUD.length)];

const writeSungLine: ToolCall = {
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

const MELODY: ProposedNote[] = [57, 60, 64, 62, 64, 67, 69, 67, 69, 72, 71, 74, 76, 74, 77, 79].map((pitch, index) => ({
  pitch,
  startTick: index * BEAT,
  durationTicks: index % 4 === 3 ? BEAT * 0.9 : BEAT / 2,
  velocity: 100 - (index % 4) * 8,
  lyric: "",
}));

const sceneOf = (name: string, project: ProjectView, rest: Partial<Omit<Scene, "name" | "project">> = {}): Scene => ({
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

const LOWPASS = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter", drawn: false } as const;
const DELAY = { id: "au:aufx:dely:appl", name: "AUDelay", maker: "Apple", kind: "Delay", drawn: false } as const;
const NOT_INSTALLED = "au:aufx:Vrb1:Acme";
const EFFECTS_FOUND: PluginsView = { ...NO_PLUGINS, effects: [LOWPASS, DELAY], notRunning: [{ of: { strip: "track", track: KEYS }, effect: 2, state: "missing" }] };
const MATRIX_REVERB = { id: "au:aufx:mrev:appl", name: "AUMatrixReverb", maker: "Apple", kind: "Reverb", drawn: false } as const;
const REVERB_FOUND: PluginsView = { ...NO_PLUGINS, effects: [LOWPASS, DELAY, MATRIX_REVERB] };
const REVERB_ASKED = "Put some reverb on the keys.";
const REVERB_SAID = "Keys sends 25% to a new Reverb bus, through your AUMatrixReverb.";
const settingUpReverb = (id: string, input: object): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "add_bus", track: "", name: "", sound: "none", amount: 0, setting: "none", points: [], plugin: "", sound_settings: "", controls: "", ...input },
});
const MASTER_THROUGH_EFFECTS = { masterEffects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], masterEffectsOn: [true, false, true] };
const MASTER_EFFECTS_FOUND: PluginsView = { ...EFFECTS_FOUND, notRunning: [...EFFECTS_FOUND.notRunning, { of: { strip: "master" }, effect: 2, state: "missing" }] };
const INSTRUMENT = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };
const INSTRUMENT_NOT_INSTALLED = "au:aumu:Smpl:Acme";
const INSTRUMENTS_FOUND: PluginsView = { ...NO_PLUGINS, found: [INSTRUMENT], notRunning: [{ of: { strip: "track", track: PAD_TRACK }, state: "missing" }] };
const PLAYING_PLUGINS: TrackView[] = SONG_TRACKS.map((shown) =>
  shown.id === KEYS ? { ...shown, plugin: INSTRUMENT.id, pluginSound: "80's Sci-Fi Movie" } : shown.id === PAD_TRACK ? { ...shown, plugin: INSTRUMENT_NOT_INSTALLED } : shown,
);
const KEYS_THROUGH_EFFECTS: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], effectsOn: [true, false, true] } : shown));
const MIXED_THROUGH_EFFECTS: TrackView[] = MIXED_TRACKS.map((mixed) => (mixed.id === KEYS ? { ...mixed, effects: [LOWPASS.id, DELAY.id, NOT_INSTALLED], effectsOn: [true, false, true] } : mixed));

const ECHO_BUS = 1;
const ROOM_BUS = 2;
const PLATE_BUS = 3;
const SEND_BUSES: BusView[] = [
  bus(ECHO_BUS, "Echo"),
  bus(ROOM_BUS, "Room"),
  bus(PLATE_BUS, "Plate"),
];
const ALL_SEND_BUSES = SEND_BUSES.map((bus) => bus.id);
const SAWS_REVERB_FOUND = { id: SAWS_REVERB, name: "Reverb", maker: "SAW", kind: "Reverb", drawn: true } as const;
const SAWS_FILTER_FOUND = { id: SAWS_FILTER, name: "Filter", maker: "SAW", kind: "Filter", drawn: true } as const;
const KEYS_THROUGH_SAWS_FILTER: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [SAWS_FILTER_FOUND.id], effectsOn: [true] } : shown));
const ON_KEYS = { strip: "track", track: KEYS } as const;
const KEYS_THROUGH_PLUGINS: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [LOWPASS.id, NOT_INSTALLED], effectsOn: [true, true] } : shown));
const KEYS_LOWPASS_SLOT = 910;
const KEYS_MISSING_SLOT = 911;
const LOWPASS_LABEL = `${LOWPASS.name} (${LOWPASS.maker})`;
const A_KNOB_THE_LOWPASS_TOOK_AWAY = 7;
const A_KNOB_OF_THE_MISSING_PLUGIN = 2;
const LOWPASS_CONTROLS: EffectControl[] = [
  { id: 0, name: "Cutoff", unit: "Hz", least: 10, most: 21800, value: 6900, rest: 6900, valueNames: [], row: 0 },
  { id: 1, name: "Resonance", unit: "dB", least: -20, most: 40, value: 0, rest: 0, valueNames: [], row: 0 },
];
const LOWPASS_READ = effectKnobsOf(ON_KEYS, 0, KEYS_LOWPASS_SLOT, LOWPASS_LABEL, LOWPASS_CONTROLS, {
  0: [
    { tick: 0, value: 0.3, bend: 0.4 },
    { tick: 4 * BAR, value: 0.95 },
  ],
});
const KEYS_PLUGIN_KNOBS: EffectKnobsView[] = [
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
const LOWPASS_CUTOFF_LANE = `${LOWPASS_LABEL} \u203a Cutoff`;
const LOWPASS_KNOB_GONE_LANE = `${LOWPASS_LABEL} \u203a Knob ${A_KNOB_THE_LOWPASS_TOOK_AWAY}`;
const MISSING_PLUGINS_LANE = `${NOT_INSTALLED} \u203a Knob ${A_KNOB_OF_THE_MISSING_PLUGIN}`;
const KEYS_FILTER_SLOT = 900;
const KEYS_FILTER_SWEPT = [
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
const ROOM_THROUGH_SAWS_REVERB: BusView[] = SEND_BUSES.map((shown) => (shown.id === ROOM_BUS ? { ...shown, effects: [SAWS_REVERB_FOUND.id], effectsOn: [true] } : shown));

const SENDING_TRACKS: TrackView[] = MIXED_THROUGH_EFFECTS.map((mixed) => {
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

const DRUM_BUS = 4;
const VOCAL_BUS = 5;
const ROUTED_BUSES: BusView[] = [
  bus(DRUM_BUS, "Drum Bus", { effects: [LOWPASS.id], effectsOn: [true], keptHeardBy: ["Drums"], busesItMaySendTo: [VOCAL_BUS] }),
  bus(VOCAL_BUS, "Vocals", { volume: 0.8, pan: -10, busesItMaySendTo: [DRUM_BUS] }),
];
const ROUTED_TRACKS: TrackView[] = MIXED_THROUGH_EFFECTS.map((mixed) => {
  const outputBus = mixed.id === DRUMS || mixed.id === BASS ? DRUM_BUS : mixed.id === HOOK_TRACK ? VOCAL_BUS : null;
  return { ...mixed, outputBus, soloed: mixed.id === DRUMS, busesItMaySendTo: [DRUM_BUS, VOCAL_BUS] };
});
const PLAYING_BUS_LEVELS = [
  { bus: DRUM_BUS, level: 0.6, clipped: false },
  { bus: VOCAL_BUS, level: 0.3, clipped: false },
];

const HOOK_BREATHIER: TrackView[] = SONG_TRACKS.map((shown) =>
  shown.id === HOOK_TRACK && shown.soundSettings !== null
    ? { ...shown, soundSettings: { ...shown.soundSettings, breath: 0.15, vibratoDepth: 0.008, releaseS: 0.3 } }
    : shown,
);

const SOME_NOTES_KEPT_APART: TrackView[] = MIXED_TRACKS.map((shown) =>
  shown.id === DRUMS ? { ...shown, shownOnOthers: false } : shown.id === HOOK_TRACK ? { ...shown, showsOthers: false } : shown,
);
const DRUMS_BASS_AND_PAD_FOLDED: TrackView[] = MIXED_TRACKS.map((shown) => ({ ...shown, folded: [DRUMS, BASS, PAD_TRACK].includes(shown.id) }));

const ARRANGED_CLIPS: Record<number, TrackView["clips"]> = {
  [DRUMS]: [clipOverBars(DRUMS, "Beat", 3, 6, BAR)],
  [KEYS]: [clipOverBars(KEYS, "Verse", 1, 4, BAR), clipOverBars(KEYS + 10, "Chorus", 5, 4, BAR)],
  [PAD_TRACK]: [clipOverBars(PAD_TRACK, "Pad", 1, 2, BAR), clipOverBars(PAD_TRACK + 10, "Swell", 7, 2, BAR)],
};
const ARRANGED_TRACKS: TrackView[] = SONG_TRACKS.map((shown) => ({ ...shown, clips: ARRANGED_CLIPS[shown.id] ?? shown.clips }));
const ARRANGED_THREE_TIMES: TrackView[] = [1, 2, 3].flatMap((take) =>
  ARRANGED_TRACKS.map((each) =>
    take === 1 ? each : { ...each, id: each.id + 100 * take, name: `${each.name} ${take}`, clips: each.clips.map((clip) => ({ ...clip, id: clip.id + 1000 * take })) },
  ),
);
const BIG_SONG_COPIES = 20;
const copyId = (id: number, take: number) => id + 1000 * take;
const BIG_SONG_TRACKS: TrackView[] = Array.from({ length: BIG_SONG_COPIES }, (_, take) =>
  ARRANGED_TRACKS.map((each) =>
    take === 0 ? each : { ...each, id: copyId(each.id, take), name: `${each.name} ${take + 1}`, clips: each.clips.map((clip) => ({ ...clip, id: copyId(clip.id, take) })) },
  ),
).flat();
const holdingClip = (note: NoteView) =>
  ARRANGED_TRACKS.find((each) => each.id === note.trackId)?.clips.find((clip) => note.startTick >= clip.startTick && note.startTick < clip.endTick);
const ARRANGED_NOTES: NoteView[] = SONG_NOTES.flatMap((note) => {
  const clip = holdingClip(note);
  return clip ? [{ ...note, clipId: clip.id }] : [];
});

const BIG_SONG_NOTES: NoteView[] = Array.from({ length: BIG_SONG_COPIES }, (_, take) =>
  ARRANGED_NOTES.map((note) => (take === 0 ? note : { ...note, trackId: copyId(note.trackId, take), clipId: copyId(note.clipId, take), noteId: copyId(note.noteId, take) })),
).flat();

const TWO_APPS_ALLOWED: AiAppsView = {
  ...NO_AI_APPS,
  on: true,
  apps: [
    { name: "Claude Desktop", connected: true },
    { name: "Cursor", connected: false },
  ],
};

const PLAYING_LEVELS: LevelView[] = [
  { track: DRUMS, level: 1, clipped: true },
  { track: BASS, level: 0.5, clipped: false },
  { track: KEYS, level: 0.12, clipped: false },
  { track: PAD_TRACK, level: 0.03, clipped: false },
];

const PLAYING_MASTER: MasterSideView[] = [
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

const lensScene = (name: string, colourTheme: string): Scene =>
  sceneOf(name, song(KEYS), {
    scripts: [asks(writeArpeggios), says(LENS_SAID)],
    proposal: { range: LENS_BARS, removed: keysInLensBars.map(({ clipId, noteId }) => ({ clipId, noteId })), added: ARPEGGIOS },
    opening: { type: "ask", question: LENS_ASKED, shows: LENS_SAID },
    colourTheme,
  });

const REMEMBERED: Preference[] = [
  { text: "Likes swung drums", added: "2026-12-02" },
  { text: "Keeps the bass simple under a busy melody", added: "2026-12-09" },
  { text: "Writes in minor keys more often than major", added: "2026-12-14" },
];

export const COLOURS_SHOWN = ["Midnight", "Sunset", "Forest", "Sand"] as const;

const colouredScenes: Record<string, () => Scene> = Object.fromEntries(
  COLOURS_SHOWN.map((theme) => {
    const name = `colours-${theme.toLowerCase()}`;
    return [name, () => lensScene(name, theme)];
  }),
);

const SCENES: Record<string, () => Scene> = {
  empty: () => sceneOf("empty", newProject),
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

const TONE_READ = aReading({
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

const SIXTEENTH_SECONDS = 0.15;

const hitsAt = (phrase: number, steps: number[]) => steps.map((step) => ({ phrase, seconds: 0.4 + step * SIXTEENTH_SECONDS }));

const TAUGHT_PHRASE: TaughtSoundView[] = [
  { id: 0, pad: "kick", colour: 0, name: null, hits: hitsAt(0, [0, 3, 6, 8, 11]) },
  { id: 1, pad: "closed hat", colour: 1, name: null, hits: hitsAt(0, [2, 5, 7, 10, 13, 15]) },
  { id: 2, pad: "snare", colour: 2, name: null, hits: hitsAt(0, [4, 12]) },
  { id: 3, pad: "snare", colour: 3, name: "pencil tap", hits: hitsAt(0, [14]) },
];

const takeHit = (step: number, pad: string, colour: number | null, unclear = false): TakeHitView => ({
  seconds: step * SIXTEENTH_SECONDS,
  pad,
  sound: colour,
  colour,
  unclear,
});

const A_TAKE: Omit<TakeView, "taught"> = {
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

const NEXT_PHRASE: FakeHit[] = [
  ...[0, 6, 8].map((step) => ({ pad: "kick", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 0 })),
  ...[2, 10].map((step) => ({ pad: "closed hat", seconds: 0.3 + step * SIXTEENTH_SECONDS, like: 1 })),
  ...[4, 12].map((step) => ({ pad: "open hat", seconds: 0.3 + step * SIXTEENTH_SECONDS })),
];

export const SCENE_NAMES: readonly string[] = Object.keys(SCENES);

export const sceneNamed = (name: string | null): Scene | null => (name !== null && Object.hasOwn(SCENES, name) ? SCENES[name]() : null);
