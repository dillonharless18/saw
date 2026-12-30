import { AUDIO, isBringBackRefused, type AudioPicked, type Bridge, CURVE_SETTINGS, type Lyrics, type LyricsCard, type MixResult, type NoteRef, type ProjectView, type ScaleInfo, type Selected, type SettingsResult, type SoundView, type TrackExported, type TrackId, type WriteResult } from "../bridge";
import { MOST_SENT } from "../sendAmount";
import { messageOf } from "../errors";
import { HARD_SIDE } from "../pan";
import { NO_VIEW_CHANGE, REPLACE, SELECT_HOWS, type ViewChange, type ViewChanged } from "../viewChange";
import { NOTE_NAMES } from "../pianoRoll/noteText";
import { CLICK_PITCHES, CLICK_RANGES } from "../settings/click";
import { DEFAULT_PANE_WIDTHS, PANE_LIMITS, SONG_MAP_HEIGHT_AS_BUILT } from "../paneSizes";
import { THEMES } from "../settings/theme";
import { TOOLBAR_ITEMS } from "../toolbar/toolbarItems";
import { STRIP_ENTRIES } from "../strip/stripEntries";
import SOUND_SETTING_WORDS from "../../crates/saw-core/src/sound_setting_words.json";
import { KNOWN_SINGERS } from "../singers";
import type { Tool } from "./chat";
import { checklistAsked, checklistTold, MOST_CHECKLIST_STEPS, STEP_STATES, type Checklist } from "./checklist";
import type { Picture, ToolSpec } from "./provider";
import { lyricsListed, lyricsMadeCurrent, lyricsVersionRead, WRITERS, type WrittenBy } from "./lyrics";
import { lineOffered, lineOffersAsked, lineOfferTold, type LineOffer } from "./lineOffers";
import type { Finding, OnFindings } from "./findings";
import { LYRIC_STRESS } from "./lyricStress";
import { checkLyricStress as lyricStressChecked, stressCheckAsked, type StressCheckAsked } from "./lyricStressRun";
import { RULE_SET_CHOICES, VOICE_LEADING, voiceLeadingAsked, voiceLeadingChecked, type VoiceLeadingAsked } from "./counterpoint/checkRun";
import { MIX_TARGETS, mixCheckAsked } from "./mixCheck";
import { LANGUAGES, type StressBatch } from "./wordStress/port";
import { keptCheck, type KeptStressCheck } from "./stressMarks";
import { onTheEntryInForce, MARK_ACTIONS, markAsked, markDoneTold, wayChosen, waysTold, WHOLE_SONG, type MarkAsked, type WayAsked } from "./stressMarkRun";
import { placeNamed, placesListed } from "./stressPlaces";
import { bundledWays } from "./wordStress/cmudictLoaded";
import type { WaysOf } from "./wordStress/cmudict";
import { chosenSounds, wayKeyToSave, waysOffered } from "./wordStress/ways";
import { chartAsked, fromNumbersAsked, numbersTold, numbersWrite } from "./voicing/nashvilleRun";
import { OFFERED_TIME_SIGNATURES } from "./timeSignatures";
import { DRUM_PATTERNS, PATTERN_IDS } from "./drumPatterns/patterns";
import { patternAsked, patternWrite } from "./drumPatterns/patternRun";
import { STYLES as SCHEMA_STYLES } from "./galant/realise";
import { findAsked, GALANT_SCHEMATA, insertAsked, schemaWritten, schemataFound, type FindAsked } from "./galant/run";
import { SCHEMA_IDS, SCHEMATA } from "./galant/schemata";
import { METHODS, rewriteAsked, rewrittenWrite } from "./voicing/rewriteChordsRun";
import { barsAsked, STYLES, substitutionsTold, voiceChordsAsked, voicedWrite } from "./voicing/voiceChordsRun";
import { INSTRUMENTS } from "./voicing/voicings";
import { preferenceAsked, MOST_PREFERENCE_CHARACTERS } from "./preferences";
import { saveLensTool, SAVE_LENS_SPEC, setLensTool, SET_LENS_SPEC } from "./lensTools";
import { FEWEST_CHOICES, MOST_CHOICES, MOST_QUESTIONS, questionsAsked, type Question } from "./questions";
import {
  askedOf,
  lyricsProposedAsked,
  lyricsListAsked,
  trackToExportAsked,
  pluginsToRestartAsked,
  LYRICS_LIST_OPERATIONS,
  CLIP_OPERATIONS,
  COPY_SOURCES,
  FULL_VOLUME,
  idsWithNames,
  LEAVE_VOLUME,
  listedFields,
  listedFieldsOfEach,
  type Listed,
  MAX_BARS,
  MAX_STEPS,
  MAX_VELOCITY,
  MAX_VELOCITY_CHANGE,
  MIN_VELOCITY,
  NO_KEY,
  MOST_GLIDE_MS,
  NO_SOUND,
  notesToCopy,
  notesToTransform,
  wordsToPut,
  OPERATIONS,
  propertiesOf,
  propertiesOfEach,
  fromCore,
  requested,
  SET_ASIDE_OPERATIONS,
  RECORD_INPUTS,
  STEP_TICKS,
  SUMMARY_EXAMPLE,
  SWITCH,
  TRACK_OPERATIONS,
  UNCHANGED,
  type Checked,
  type ToolName,
} from "./toolRequests";

const NO_STEP = "none";

const SUMMARY_SAYS =
  "One or two sentences in plain words, shown on the proposal card under the track's row, saying what the proposal " +
  `changes in the music there: for example "${SUMMARY_EXAMPLE}" Never ` +
  "how many notes (the card counts them), and never empty.";

const summaryField = (how: string) => ({ type: "string", description: `${SUMMARY_SAYS} ${how}` });
const MIN_TEMPO = 20;
const MAX_TEMPO = 300;

const choicesOnceKnown = (known: readonly Listed[], leave: string) =>
  known.length > 0 ? { enum: [...known.map((each) => each.id), leave] } : {};

const oneOfOnceKnown = (known: readonly Listed[]) => (known.length > 0 ? ` One of: ${idsWithNames(known)}.` : "");

async function summaryOnceDone<Result extends { summary: string }>(
  call: Promise<Result>,
  done: (result: Result) => void,
): Promise<string> {
  const result = await fromCore(call);
  done(result);
  return result.summary;
}

const READ_REGION_SPEC: ToolSpec = {
  name: "read_region",
  strict: false,
  description:
    "Read the notes that start in a range of bars, on every track, as text: under each track's name, one " +
    "note per line with its position (bar.beat.tick), pitch, length and velocity (on a drum kit's track " +
    "the pad that is hit stands in place of the pitch), all under the tempo, time signature and cycle and " +
    "each track's clips that the range touches, each given by the bars it covers. Bars count from 1 and the range includes both ends. Use it to look at any part of the music " +
    "the user's message did not already include.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("read_region", {
      start_bar: { type: "integer", description: "First bar to read, counted from 1." },
      end_bar: { type: "integer", description: "Last bar to read, inclusive." },
    }),
    required: [...listedFields("read_region")],
    additionalProperties: false,
  },
};

export function readRegionTool(bridge: Pick<Bridge, "readRegion" | "toolRequest">): Tool {
  return {
    spec: READ_REGION_SPEC,
    async run(input) {
      const { startBar, endBar } = await fromCore(askedOf(bridge, "read_region", input));
      return fromCore(bridge.readRegion(startBar, endBar));
    },
  };
}

const PLUGIN_CONTROLS_SPEC: ToolSpec = {
  name: "plugin_controls",
  strict: false,
  description:
    "Read the controls of one plugin on a track, or of an effect on a bus or the master, that you could set, as the plugin names them, one per line, each " +
    'with its range and unit, its named values or on or off, and where it is now: for example "Cutoff: 20 to ' +
    '20000 Hz, now 1200". Controls that share a name are numbered ("Frequency 2"). Slots whose names say nothing ' +
    "of what they do are counted, not listed: a plugin may name a control only once the user assigns it to a slot in " +
    "its window. <project_context> says which plugins have controls and how many. " +
    "Use it when the user asks about a plugin's controls or settings.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("plugin_controls", {
      track: { type: "string", description: 'The plugin\'s track, or a bus for its effects, named exactly as <project_context> lists it, or "" for an effect on the master.' },
      place: { type: "integer", description: "0 for the track's instrument plugin, n for its effect n (the master's effect n, with track \"\"), in the order <project_context> gives them." },
      words: {
        type: "string",
        description: 'Words to narrow the list to controls named with any of them, for example "filter, cutoff", or "" for every control.',
      },
    }),
    required: [...listedFields("plugin_controls")],
    additionalProperties: false,
  },
};

export function pluginControlsTool(bridge: Pick<Bridge, "pluginControls" | "toolRequest">): Tool {
  return {
    spec: PLUGIN_CONTROLS_SPEC,
    async run(input) {
      const { track, place, words } = await fromCore(askedOf(bridge, "plugin_controls", input));
      return fromCore(bridge.pluginControls(track, place, words));
    },
  };
}

export interface Proposals {
  answering(): number | null;
  open(): number | null;
}

export const NO_PROPOSALS: Proposals = { answering: () => null, open: () => null };

const joinedProposal = (proposals: Proposals, extend: boolean) => proposals.answering() ?? (extend ? proposals.open() : null);

const WRITE_NOTES_SPEC: ToolSpec = {
  name: "write_notes",
  strict: false,
  description:
    "Propose new notes for a range of bars on one track. Every note on that track that starts in those bars " +
    "is replaced by the notes you give, so include the notes that should stay as well as the ones you change " +
    "or add. Nothing changes until the user accepts: the proposal is shown to them over their editor. To " +
    "change several tracks for one request, call it once for each track: the calls you make while answering " +
    "one message are collected into one proposal, which the user hears, accepts or rejects as a whole. A " +
    "further call for a track already in it adds to that track's part: the bars you name are rewritten, and " +
    "what you proposed for its other bars stays, so a long part can be written a stretch at a time. The " +
    "first call of an answer sets aside a proposal left open by an earlier message (the user can bring it back), " +
    "unless extend is true. To " +
    "offer alternatives, give each a different `variation` label, on every call that belongs to it: each " +
    "variation can itself change several tracks, and the user picks one. Calls with a label and calls " +
    "without are never mixed in one proposal: mixing them is refused. Read the " +
    "bars first (the user's message or read_region) so you know what is there. Notes use the same line " +
    "format read_region returns. Where the track has no clip in the bars you name, accepting makes one clip over " +
    "each stretch of them that has none, named after the track and leaving the clips beside it as they are; " +
    "rejecting makes none.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("write_notes", {
      track: {
        type: "string",
        description: 'The track\'s name exactly as the user\'s message and read_region list it, for example "Synth".',
      },
      start_bar: { type: "integer", description: "First bar to replace, counted from 1." },
      end_bar: { type: "integer", description: "Last bar to replace, inclusive." },
      notes: {
        type: "string",
        description:
          "The notes for those bars, one per line: bar.beat.tick pitch length velocity, for example " +
          "`5.1.000 C3 1/8 v96`. On a drum kit's track the pad that is hit goes in place of the pitch, for " +
          "example `5.1.000 kick 1/16 v100` (the pads are listed with the track; a pitch is refused there). " +
          'A note sung to words ends with its lyric in double quotes, for example `5.1.000 C3 1/8 v96 "star"`, as ' +
          "read_region lists it; a line without quotes has no lyric, so leaving them off clears the note's lyric. " +
          "Each must start inside the bar range. An empty string clears the bars.",
      },
      variation: {
        type: "string",
        description:
          'Empty ("") for a single proposal. When offering several alternatives, a short distinct label for this ' +
          'one, such as "1", "2", "3" or a word or two ("sparser"). Reusing a label replaces that variation.',
      },
      extend: {
        type: "boolean",
        description:
          "Whether to add to the proposal that is already open from an earlier message (the user's message " +
          "says when one is). true keeps it and adds this to it: another track's notes, one more variation, " +
          "or a variation redone; use it when the user asks for that. false starts a new proposal, setting " +
          "an open one aside (the user can bring it back). Within one answer your calls are collected whatever this says.",
      },
      summary: summaryField(
        "It is the track's summary in this proposal (in this variation, among labelled ones), and a further call for the " +
          "same track replaces it, so say what the proposal now does on the track as a whole.",
      ),
    }),
    required: [...listedFields("write_notes")],
    additionalProperties: false,
  },
};

export function writeNotesTool(
  bridge: Pick<Bridge, "writeNotes" | "toolRequest">,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: WRITE_NOTES_SPEC,
    async run(input) {
      const { extend, ...write } = await fromCore(askedOf(bridge, "write_notes", input));
      return summaryOnceDone(bridge.writeNotes({ ...write, into: joinedProposal(proposals, extend) }), ({ project }) =>
        onProposed(project),
      );
    },
  };
}

const TRANSFORM_NOTES_SPEC: ToolSpec = {
  name: "transform_notes",
  strict: false,
  description:
    "Change notes that are already there, all in the same way, without writing them out: transpose them, " +
    "quantise or swing their starts to the grid, move them earlier or later, change their length, or change how hard " +
    'they are played ("softer", "harder", "play less hard"; a plain "quieter" or "louder", "turn it down" or ' +
    '"turn it up", about a track or the mix means the fader, with mix_track, not velocity). Use it in place of ' +
    "write_notes " +
    "whenever the request is to move, tighten or re-weight existing notes and not to change which notes " +
    "there are: it is exact, and it leaves every other note untouched. Like write_notes it changes nothing: " +
    "it proposes, its calls join as write_notes' do, and it " +
    "cannot be one of several variations. Act on the user's selection, or on every note of a track that " +
    'starts in a range of bars, or only on some pitches or pads there with pitches ("make the hats softer" is ' +
    'the closed-hat and open-hat hits; "quantise the G2s in the bass" is G2), leaving the selection as it is. ' +
    "For several kinds of change at once give several operations, done in order (up a fifth and softer: " +
    "transpose, then scale_velocity); to change other notes another way, call again.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("transform_notes", {
      target: {
        type: "string",
        enum: ["selection", "bars"],
        description:
          'Which notes: "selection" for the notes the user had selected when they asked (their message lists ' +
          'them), or "bars" for the notes that start in start_bar to end_bar on track.',
      },
      track: {
        type: "string",
        description:
          'With "bars": the track\'s name exactly as the user\'s message and read_region list it, for example ' +
          '"Synth". Otherwise "".',
      },
      start_bar: { type: "integer", description: 'With "bars": the first bar, counted from 1. Otherwise 0.' },
      end_bar: { type: "integer", description: 'With "bars": the last bar, inclusive. Otherwise 0.' },
      pitches: {
        type: "string",
        description:
          'With "bars": only the notes of these pitches, or on a drum kit\'s track these pads, change; the other ' +
          'notes in those bars are untouched. Names separated by commas, as read_region writes them, for example ' +
          '"closed-hat, open-hat" or "G2". "" for every note in those bars, and "" with "selection". Use it for ' +
          '"only the hats" requests instead of selecting those notes: the user\'s selection is left as it is.',
      },
      operations: {
        type: "array",
        minItems: 1,
        items: {
          type: "object",
          properties: propertiesOfEach("transform_notes", "operations", {
            operation: {
              type: "string",
              enum: [...OPERATIONS],
              description:
                "transpose: move every pitch by semitones (refused on a drum kit's track, whose hits are pads, not " +
                "pitches: use shift_pad there). shift_pad: move every hit on a drum kit's track count pads up the " +
                "kit's list of pads or (negative count) down, keeping when and how hard it is hit; refused on a track " +
                "of pitches, and for a hit it would take past the top or bottom pad. move: shift every start by count steps of step, later or (negative count) earlier; " +
                "lengths are kept, and a note must stay inside its clip and the project. For whole bars work the count out from " +
                "the time signature (in 4/4 a bar is 4 of 1/4; in 6/8 it is 6 of 1/8). set_length: make every note " +
                "count steps of step long. change_length: make every note count steps of step longer or (negative " +
                "count) shorter, each from its own length. scale_length: make every note percent per cent as long " +
                "as now (50 for staccato, 200 for twice as long). snap_ends: move every end to the nearest step, keeping " +
                "every start; an end whose nearest step is on or before its start goes to the first step after the start. " +
                "The four length operations are refused on a drum kit's track, where a hit's length changes nothing. " +
                "quantise: move every start to the nearest step (lengths are kept). swing: quantise onto a swung grid, " +
                "the second step of each pair from the bar line at percent of the pair (50 straight, about 67 triplets); " +
                "every start, hand nudges included, snaps to it and ends stay put where they can. set_velocity: play every note " +
                "at velocity. scale_velocity: play every note percent per cent as hard as now, keeping them in " +
                "proportion. change_velocity: make every note velocity " +
                "harder or (negative velocity) softer, keeping their differences; each note stops at " +
                `${MIN_VELOCITY} or ${MAX_VELOCITY}.`,
            },
            semitones: {
              type: "integer",
              description:
                "For transpose: how many semitones up (12 is an octave, 7 a fifth) or, negative, down. Otherwise 0. " +
                "It moves every note the same distance, so it can take notes out of the project's key.",
            },
            step: {
              type: "string",
              enum: [...Object.keys(STEP_TICKS), NO_STEP],
              description:
                "For quantise and snap_ends: the step to snap to, as a note value. For swing: 1/8 or 1/16. " +
                "For move, set_length and change_length: the " +
                `note value that count is in. Otherwise "${NO_STEP}".`,
            },
            count: {
              type: "integer",
              description:
                "For move: how many steps later (2 with step 1/16 is an eighth later) or, negative, earlier. For " +
                "set_length: how many steps long, from 1 (4 with step 1/4 is a whole note). For change_length: how " +
                "many steps longer or, negative, shorter. For shift_pad: how many pads up the kit's list (1 takes a " +
                `kick to the rim) or, negative, down. At most ${MAX_STEPS} either way. Otherwise 0.`,
            },
            velocity: {
              type: "integer",
              description:
                `For set_velocity: ${MIN_VELOCITY} (softest) to ${MAX_VELOCITY} (hardest). For change_velocity: how much ` +
                `harder or, negative, softer, not 0 and at most ${MAX_VELOCITY_CHANGE} either way (10 is one press of ` +
                "Option-Up or Option-Down). Otherwise 0.",
            },
            percent: {
              type: "integer",
              description:
                "For scale_velocity: 100 leaves the notes as they are, 80 makes them a little softer, 120 a little " +
                `harder; each stays within ${MIN_VELOCITY} to ${MAX_VELOCITY}. For scale_length: 100 leaves the ` +
                "lengths as they are, 50 halves them. For swing: 50 (straight) to 75. Otherwise 0.",
            },
          }),
          required: [...listedFieldsOfEach("transform_notes", "operations")],
          additionalProperties: false,
        },
      },
      extend: { type: "boolean", description: "As write_notes' extend." },
      summary: summaryField("Every track the change reaches is given it, so with a selection on several tracks say it for them all."),
    }),
    required: [...listedFields("transform_notes")],
    additionalProperties: false,
  },
};

export function transformNotesTool(
  bridge: Pick<Bridge, "transformNotes" | "toolRequest">,
  onProposed: (project: ProjectView) => void,
  selected: () => readonly NoteRef[],
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: TRANSFORM_NOTES_SPEC,
    async run(input) {
      const asked = await fromCore(askedOf(bridge, "transform_notes", input));
      const transform = requested(notesToTransform(asked, selected(), joinedProposal(proposals, asked.extend)));
      return summaryOnceDone(bridge.transformNotes(transform), ({ project }) => onProposed(project));
    },
  };
}

const PUT_WORDS_ON_NOTES_SPEC: ToolSpec = {
  name: "put_words_on_notes",
  strict: false,
  description:
    "Put words on a melody that is already in the song (for a melody you are proposing yourself, put its lyrics in write_notes): SAW splits the words into syllables and matches them onto the notes " +
    "in order, one syllable to a note, a syllable held over a run of short notes (the later notes get \"-\"), or two or " +
    "three syllables on one long note, with each line of the words ending where the melody breaks. It changes only the " +
    "notes' lyrics, never what they play. Use it for \"put these words on the melody\" or \"sing the chorus on the " +
    "lead\"; to change or clear one word, use write_notes. Where notes start together, the top one takes the syllable. " +
    "Words past the last note are left over and notes past the last word keep the lyric they had; the result says how many. Like " +
    "write_notes it changes nothing: it opens a proposal the user hears and accepts or rejects, setting aside one that " +
    "is still open, and it cannot be one of several variations.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("put_words_on_notes", {
      target: {
        type: "string",
        enum: ["selection", "bars"],
        description:
          'Which notes: "selection" for the notes the user had selected when they asked, or "bars" for the notes ' +
          "of track that start in start_bar to end_bar.",
      },
      track: {
        type: "string",
        description: 'With "bars": the track\'s name exactly as read_region lists it, for example "Lead". Otherwise "".',
      },
      start_bar: { type: "integer", description: 'With "bars": the first bar, counted from 1. Otherwise 0.' },
      end_bar: { type: "integer", description: 'With "bars": the last bar, inclusive. Otherwise 0.' },
      words: {
        type: "string",
        description:
          "The words to sing, as written, one line of the song per line (a line break tells where a phrase ends). " +
          "Take them from the user's lyrics card when they mean one, leaving out its section names.",
      },
      summary: summaryField("It says which words go on which part of the melody."),
    }),
    required: [...listedFields("put_words_on_notes")],
    additionalProperties: false,
  },
};

export function putWordsOnNotesTool(
  bridge: Pick<Bridge, "putWordsOnNotes" | "toolRequest">,
  onProposed: (project: ProjectView) => void,
  selected: () => readonly NoteRef[],
): Tool {
  return {
    spec: PUT_WORDS_ON_NOTES_SPEC,
    async run(input) {
      const request = requested(wordsToPut(await fromCore(askedOf(bridge, "put_words_on_notes", input)), selected()));
      return summaryOnceDone(bridge.putWordsOnNotes(request), ({ project }) => onProposed(project));
    },
  };
}

function setProjectSpec(scales: readonly ScaleInfo[]): ToolSpec {
  return {
    name: "set_project",
    strict: true,
    description:
      "Change the project's settings: its time signature, length in bars, the bars the cycle plays (or their beats), whether the cycle is on, the tempo, " +
      `the key and the master volume. Give the ones to change and 0 for the rest ("${UNCHANGED}" for the time signature, cycle switch and key, ` +
      `${LEAVE_VOLUME} for the master volume); one call is one step for the user to undo. ` +
      "It takes effect at once (it is not a proposal): the user hears it, sees what changed in the chat, " +
      "and can undo it there. Time signature, length, cycle, then tempo are applied in that order, so length and cycle " +
      "count bars of the new signature and of the new length. Shortening the project hides the notes beyond the new " +
      "end without deleting them; lengthening brings them back. Lengthening changes no clip: the new bars " +
      "have no clip until notes are written there. The current values are in the user's " +
      `message. Limits: 1 to ${MAX_BARS} bars; ${MIN_TEMPO} to ${MAX_TEMPO} bpm. The key is a guide for the user ` +
      "and for you (its notes are marked on the piano roll); setting it changes no notes.",
    inputSchema: {
      type: "object",
      properties: propertiesOf("set_project", {
        time_signature: {
          type: "string",
          enum: [...OFFERED_TIME_SIGNATURES, UNCHANGED],
          description:
            "The song's one time signature. Nothing moves: notes, clips and cycle sound where they did, and the bars are counted " +
            "afresh, so bar numbers said before no longer match; the length rounds up to whole bars.",
        },
        length_bars: {
          type: "integer",
          description: "The project's new length in bars, or 0 to leave it.",
        },
        cycle_start_bar: {
          type: "integer",
          description: "First bar of the cycle, counted from 1, or 0 to leave the cycle. Give both cycle bars or neither.",
        },
        cycle_end_bar: {
          type: "integer",
          description: "Last bar of the cycle, inclusive (the same as cycle_start_bar for a cycle of one bar), or 0.",
        },
        cycle_start_beat: {
          type: "integer",
          description:
            "The beat of cycle_start_bar the cycle starts on, counted from 1 as the meter counts beats (in 6/8, 1 to 6, " +
            "each an eighth note), or 0 to start at the bar line. Only with the cycle bars.",
        },
        cycle_end_beat: {
          type: "integer",
          description:
            "The last beat of cycle_end_bar the cycle plays, inclusive, counted the same way, or 0 to play the whole bar. " +
            "Only with the cycle bars.",
        },
        cycle: {
          type: "string",
          enum: [...SWITCH],
          description:
            `"off" to turn the cycle off, so that play runs from the playhead to the end of the project and stops; "on" to turn it ` +
            `back on, so that play goes round the cycle's bars; "${UNCHANGED}" to leave it as it is, except that giving the cycle's bars ` +
            `(with or without its beats) turns the cycle on as well, unless this is "off".`,
        },
        tempo_bpm: {
          type: "number",
          description:
            "The new tempo in quarter notes a minute (whatever the time signature), or 0 to leave it. " +
            "Fractions are allowed.",
        },
        key_root: {
          type: "string",
          enum: [...NOTE_NAMES, NO_KEY, UNCHANGED],
          description:
            `The root of the key to put the project in, written with sharps (A# for B flat); "${NO_KEY}" to take ` +
            `it out of its key; or "${UNCHANGED}" to leave the key as it is. A note needs key_scale with it.`,
        },
        key_scale: {
          type: "string",
          description:
            `The scale of the key, with a key_root note; "${UNCHANGED}" with "${NO_KEY}" or to leave the key as it is.` +
            oneOfOnceKnown(scales),
        },
        master_volume: {
          type: "integer",
          description:
            `The master fader, which turns the whole song down: 0 (silent) to ${FULL_VOLUME} (as written, the top), or ${LEAVE_VOLUME} to leave it. ` +
            "Only when the user asks for the whole song to be quieter, never to fix one track.",
        },
      }),
      required: [...listedFields("set_project")],
      additionalProperties: false,
    },
  };
}

export function setProjectTool(
  bridge: Pick<Bridge, "setProject" | "toolRequest">,
  onApplied: (result: SettingsResult) => void,
  scales: readonly ScaleInfo[] = [],
): Tool {
  return {
    spec: setProjectSpec(scales),
    async run(input) {
      return summaryOnceDone(bridge.setProject(await fromCore(askedOf(bridge, "set_project", input))), onApplied);
    },
  };
}

const NO_SETTING = "none";

const AN_AUDIO_TRACK: Listed = { id: AUDIO, name: "an audio track, which holds no notes" };

const withAnAudioTrack = (sounds: readonly SoundView[]): readonly Listed[] => (sounds.length > 0 ? [...sounds, AN_AUDIO_TRACK] : sounds);

function changeTrackSpec(sounds: readonly SoundView[]): ToolSpec {
  const kinds = withAnAudioTrack(sounds);
  return {
    name: "change_track",
    strict: true,
    description:
      "Change the project's tracks: add one, duplicate one, rename one, delete one, or change what one plays. One change per " +
      "call. It takes effect at once (it is not a proposal): the user sees what changed in the chat and can undo " +
      "it there. An added instrument track is empty: propose its notes with write_notes afterwards, by its name. A " +
      "duplicate plays the same notes at the same level as the track it copies, so the two together are that " +
      "part twice as loud until one is changed. The editor is left on the track the user was looking at. Deleting a " +
      "track deletes its notes with it, so delete only when the user has asked, in so many words, for that track " +
      "to be deleted: never to tidy up, to make room, or because it is empty. A " +
      "track that has notes cannot be changed to or from the drum kit (its notes would mean something else): add " +
      "a new track with the sound wanted instead. Adding or deleting a track sets a proposal of yours that is " +
      "still open aside (the user can bring it back), and so does changing a track that proposal writes to into or out of the drum kit. A rename, a " +
      "duplicate, a move, any other change of sound, a glide time or a pan keeps it open. move puts a track in a new place " +
      "among the tracks, 1 at the top, and the others close up around it; reorder tracks only when the user asks. Adding with the sound \"audio\" makes an audio track: it holds no " +
      "notes and stays empty until audio is imported, and what it plays cannot be set. set_glide sets how long a track whose sound plays " +
      "one note at a time takes to slide into a note that overlaps the one before; it is refused on any other track. set_pan places a " +
      "track between the left and right speakers, from -100 (hard left) through 0 (centre) to 100 (hard right). set_curve gives a setting " +
      "a curve: points at any moment, joined by ramps that may bend, that the " +
      "setting follows as the song plays; it replaces the curve's points from the first moment given to the last, " +
      "so one point adds it and none clears it. change_point moves, deletes or bends one point and keeps the rest. set_plugin has a track play an instrument plugin SAW has found in place of its built-in " +
      "sound, and clear_plugin gives the track its built-in sound back. add_effect puts an effect plugin SAW has found at the end " +
      "of a track's effects, remove_effect takes off the effect in a place among them, and move_effect moves the effect in a place onto another track, last among its effects, " +
      "with its settings, as the user drags it between strips in Mix (onto its own track, it goes last there), and effect_off and effect_on switch the effect in a place off and on, " +
      "as the user can with its On switch: off, the track is heard without it, its settings kept; each of these keeps an open proposal open. " +
      'With track "", each of these acts on the master\'s effects instead, which the whole mix goes through after every track and bus, before the master ' +
      'fader, as the user adds them on the Master strip; a master effect moves only along the master\'s effects (track and name both ""), never onto a track. ' +
      "set_sound_settings changes the settings of the built-in sound a track plays, as the user can in its sound settings window: " +
      "one or more at once, as one step, or puts them back to the sound's own; it keeps an open proposal open. " +
      "set_plugin_controls sets controls of a plugin on a track, or of an effect on a bus (by its name in track) or on the master with track \"\", as the user can turn them in the plugin's window: one or more at once, " +
      "as one step; the window follows, and it keeps an open proposal open. " +
      "add_bus, rename_bus and delete_bus make, rename and delete a bus, a strip that tracks go to and that goes to Master; route sends " +
      "a track to one bus or to Master. Deleting a bus sends its tracks to Master in the same step. The effect operations take a bus by its name in track too. " +
      "set_send has a track or a bus send some of its sound, after its fader, to a bus, as the user adds a send in Mix, or changes how much it sends; " +
      "remove_send takes the send off. A send that would come back round to the strip sending is refused. Each keeps an open proposal open.",
    inputSchema: {
      type: "object",
      properties: propertiesOf("change_track", {
        operation: {
          type: "string",
          enum: [...TRACK_OPERATIONS],
          description:
            'add: a new track playing sound, called name (or "Track" and its place if name is ""). duplicate: a ' +
            'copy of track straight after it, with its notes, sound and settings, called name (or "<track> copy" ' +
            'if name is ""): for doubling a part, or for trying a change on a copy. rename: call ' +
            "track name. delete: take track away with its notes. move: put track in place amount among the tracks, 1 at the top. set_sound: have track play sound. set_glide: give " +
            "track the glide time amount. set_pan: pan track to amount. " +
            "set_curve: write points on the curve of setting. change_point: move or delete one point of the curve of setting. set_plugin: have track play the instrument plugin plugin. " +
            "clear_plugin: have track play its built-in sound again. add_effect: put the effect plugin plugin last among track's " +
            "effects. remove_effect: take the effect in place amount off track. move_effect: move the effect in place amount on track onto the track name, last among its effects. effect_off: switch the effect in place amount on track off. effect_on: switch it back on. set_sound_settings: set track's sound settings as sound_settings says. " +
            "set_plugin_controls: set the controls of the plugin in place amount on track as controls says. " +
            'add_bus: a new bus called name (or "Bus" and a number if name is ""), never "Master". rename_bus: call the bus track name. delete_bus: take the bus track away. ' +
            'route: send track to the bus name, or to Master if name is "". set_send: track sends amount to the bus name, added last among its sends, or changed if it sends there already. ' +
            "remove_send: track stops sending to the bus name.",
        },
        track: {
          type: "string",
          description:
            "For duplicate, rename, delete, move, set_sound, set_glide, set_pan, set_curve, change_point, set_plugin, clear_plugin, add_effect, remove_effect, move_effect, effect_off, effect_on, set_sound_settings, set_plugin_controls and route: the track's name exactly as the user's message lists it, or as this " +
            'tool\'s result gave it if you have just added, duplicated or renamed it. For rename_bus and delete_bus: the bus\'s name, as the bus list gives it. ' +
            "For add_effect, remove_effect, move_effect, effect_off and effect_on: a bus's name instead, for its effects. For set_send, remove_send and a send's set_curve or change_point: the track or bus sending. " +
            'For add, add_bus, set_curve or change_point of master_volume, and add_effect, remove_effect, move_effect, effect_off, effect_on or set_plugin_controls on the master: "".',
        },
        name: {
          type: "string",
          description:
            'For rename and rename_bus: the new name. For add_bus: the bus\'s name, or "" for "Bus" and a number. For route: the bus, or "" for Master. For set_send, remove_send and set_curve or change_point of send: the bus sent to. For duplicate: the copy\'s name, or "" for "<track> copy". For move_effect: the track to move the effect onto, or "" to move a master effect last among the master\'s. For add: the part\'s role ("Lead", "Bass", "Drums"), not the name of its sound, or "" when no role is known ' +
            'to have it numbered by its place ("Track 2"). No two tracks have the same name. Otherwise "".',
        },
        sound: {
          type: "string",
          ...choicesOnceKnown(kinds, NO_SOUND),
          description:
            `For add and set_sound: what the track plays; for add, "${AUDIO}" makes an audio track. Otherwise "${NO_SOUND}".` +
            oneOfOnceKnown(kinds),
        },
        amount: {
          type: "integer",
          description:
            `For set_glide: the glide time in milliseconds, 0 to ${MOST_GLIDE_MS} (0 is no slide). ` +
            `For set_pan: the pan, -${HARD_SIDE} (hard left) to ${HARD_SIDE} (hard right), 0 at the centre. ` +
            `For set_send: how much is sent, 0 (nothing) to ${MOST_SENT}. ` +
            "For remove_effect, move_effect, effect_off and effect_on: the effect's place among the track's effects (or the master's, with track \"\"), as <project_context> gives them, 1 for the first. " +
            "For move: the track's new place among the tracks, as the track list gives them, 1 at the top. " +
            "For set_plugin_controls: the plugin's place, 0 for the track's instrument plugin, n for its effect n (or the master's effect n, with track \"\"), as plugin_controls takes it. Otherwise 0.",
        },
        setting: {
          type: "string",
          enum: [...CURVE_SETTINGS, NO_SETTING],
          description:
            `For set_curve and change_point: the curve's setting, volume or pan of track, send from track to the bus in name, master_volume (with track ""), or control: the knob name of the effect amount on track. Otherwise "${NO_SETTING}".`,
        },
        points: {
          type: "array",
          items: {
            type: "object",
            properties: { at: { type: "string" }, value: { type: ["integer", "string"] }, bend: { type: "integer" } },
            required: ["at", "value", "bend"],
            additionalProperties: false,
          },
          description:
            'For set_curve: the points, in the order they are heard. at is a moment, bar.beat.tick as <project_context> gives it ("3.2.000"; "3.2" and "3" are read too). ' +
            `value is the setting's own: 0 to 100, pan -${HARD_SIDE} to ${HARD_SIDE}, control the knob's units or names. ` +
            "bend, -100 to 100, bows the ramp from the point to the next up (above 0) or down (below 0) from straight (0). " +
            "Two points at one moment are an instant jump. [] clears the curve. " +
            "For change_point: the point as it is (its at and value), then what it becomes, its bend included; given alone, it is deleted. Otherwise [].",
        },
        plugin: {
          type: "string",
          description:
            "For set_plugin: the id of an instrument plugin, exactly as <project_context>'s list of the instrument plugins SAW has " +
            "found gives it. For add_effect: the id of an effect plugin, exactly as <project_context>'s list of the effect plugins " +
            'SAW has found gives it. Otherwise "".',
        },
        sound_settings: {
          type: "string",
          description:
            'For set_sound_settings: settings and their values, separated by commas, applied in order, such as "breath 0.3, vibrato 0.01". ' +
            `A value is a number, or "default" for the sound's own; "default" alone puts back every setting. ${SOUND_SETTING_WORDS.ranges} ` +
            'Otherwise "".',
        },
        controls: {
          type: "string",
          description:
            "For set_plugin_controls: each control's name exactly as plugin_controls lists it, then its value, separated by commas, " +
            'such as "Cutoff 1200, Shape Saw": a number in the control\'s own unit and range, written without commas, ' +
            'one of its named values, or on or off. Otherwise "".',
        },
      }),
      required: [...listedFields("change_track")],
      additionalProperties: false,
    },
  };
}

export function changeTrackTool(
  bridge: Pick<Bridge, "changeTrack" | "toolRequest">,
  onApplied: (result: SettingsResult) => void,
  sounds: readonly SoundView[] = [],
): Tool {
  return {
    spec: changeTrackSpec(sounds),
    async run(input) {
      return summaryOnceDone(bridge.changeTrack(await fromCore(askedOf(bridge, "change_track", input))), onApplied);
    },
  };
}

export const IMPORT_CANCELLED =
  "cancelled: nothing was imported and nothing changed, as no audio file was picked (the user closed the file panel, or did not save the project first).";

const NO_AUDIO_PICKED = async (): Promise<AudioPicked | null> => null;

const CHANGE_CLIP_SPEC: ToolSpec = {
  name: "change_clip",
  strict: true,
  description:
    "Change the project's clips. split: cut the clip a track plays in a bar into two at the start of that bar; the " +
    "second part is a clip of its own, with the same name, holding the notes from that bar on, and a note still " +
    "sounding at the cut stays in the first part and plays its full length, so nothing heard changes. rename: give " +
    "the clip a track plays in a bar a new name. delete: remove the clip a track plays in a bar, with all its notes, " +
    "leaving those bars of the track empty; only when the user has asked, in so many words, for that clip to be " +
    "deleted. create: make a new, empty clip on a track over start_bar to end_bar, both included, named name, or " +
    "after its track when name is \"\"; it is for laying out a song's sections before writing them, as writing notes " +
    "where a track has no clip already makes one. Made over other clips, it cuts them as a move does. " +
    "move: move the clip a track plays in a bar by whole bars so its first bar is to_bar, along its track, or onto " +
    "the track to_track names, which must play notes; its notes go with it. A clip moved onto a drum track must " +
    "hold hits on the kit's pads alone, counting its notes hidden past its end. Moved over the end of another clip, it shortens that clip, whose notes in the " +
    "bars it covers are hidden, not deleted; moved over all of another, it takes that clip out with its notes; " +
    "landing inside another clip, it splits that clip around itself, the part after a clip of its own with the " +
    "same name, holding the notes from the moved clip's end on; moved over another clip's start, it trims that clip " +
    "to start where the moved clip ends, its notes before there hidden, not deleted, and the rest heard where they were. " +
    "duplicate: copy the clip a track plays in a bar, with its name and notes, onto its track so the copy's first bar is " +
    "to_bar, or straight after the clip when to_bar is 0; or onto the track to_track names, on the same bars when to_bar is 0, " +
    "which must play notes, as for a move; an independent copy, whose notes change apart from the clip's, " +
    "and it cuts the clips it lands on as a move does. copy_bars stays the tool for copying a section across every track. " +
    "resize: move where the clip a track plays in a bar starts, ends, or both in one call, so its first bar is start_bar " +
    "and its last bar is end_bar, 0 keeping that edge where it is; every note stays on the bar and beat it sounds at. " +
    "Shortening it hides its notes past the new end, and starting it later hides its notes before the new start, not " +
    "deleting them, and moving that edge back brings them back; lengthened over another clip, or started earlier over " +
    "the previous one, it cuts that clip as a move does. " +
    "loop: repeat the clip a track plays in a bar up to the end of end_bar; a loop stops where the next clip on its track " +
    "starts, and the result says so. Its repeats play the clip's own bars again: they are not notes of their own, so write " +
    "the clip's own bars to change every repeat; nothing can be written into the repeats. A clip moved, made, resized or " +
    "copied onto them shortens its loop to end where that clip starts, and the result says so; moving it away again does " +
    "not bring the repeats back. A copy of a looped clip loops too, and with to_bar 0 it lands after the repeats. A looped " +
    "clip cannot be split: unloop it first. unloop: stop the clip's repeats. For loop and unloop, bar may be any bar the clip or its repeats play in. " +
    "fade_in, fade_out: fade an audio clip in or out over seconds (0 takes it off), " +
    "only when asked; the two cannot overlap. crossfade: into the clip starting where it ends. " +
    "import: open SAW's file panel for the user to pick a WAV file, then put it as an audio clip from the start of bar on the audio track " +
    "track names, or on a new audio track when track is \"\"; the clip is named after the file and is as many whole bars long as hold it. " +
    "Only when the user asks to import audio. You never see or give the file: the user picks it, the call waits while they do, and the " +
    "result names the clip and its bars, or says cancelled when they picked none, in which case nothing changed. You cannot hear the audio. " +
    "The result has a line for each clip cut: say " +
    "what was cut. Never move a clip over another to make room unless the user asked for that. A move must start " +
    "inside the project; notes it carries past the project's end are kept but not heard. A new clip must lie " +
    "inside the project. Never make a clip over another unless the user asked for that. A " +
    "clip is picked by its track and any bar it plays in, never by its name. One change per call. It " +
    "takes effect at once (it is not a proposal): the user sees what changed in the chat and can undo it there. A " +
    "split, a delete, a move, a duplicate, a resize, a loop, an unloop or a create sets a proposal of yours that is still open aside (the user can bring it back), so " +
    "arrange the clips first and propose notes after; a rename or a fade keeps it open.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("change_clip", {
      operation: {
        type: "string",
        enum: [...CLIP_OPERATIONS],
        description:
          "split: cut the clip into two at the start of bar. rename: give the clip playing in bar the name. delete: " +
          "remove the clip playing in bar, with its notes. move: move the clip playing in bar so its first bar is to_bar, on to_track or its own track. " +
          "duplicate: copy the clip playing in bar to to_bar, or straight after it, on its own track or on to_track. " +
          "resize: make the clip playing in bar start at start_bar and end at the end of end_bar. " +
          "loop: repeat the clip playing in bar up to the end of end_bar. unloop: stop the clip playing in bar from repeating. " +
          "create: make an empty clip over start_bar to end_bar. import: let the user pick a WAV file and put it on an audio track from bar. " +
          "fade_in, fade_out, crossfade: fade the clip playing in bar in, out or into the next.",
      },
      track: {
        type: "string",
        description:
          'The track whose clip it is, named exactly as the user\'s message lists it. For import: the audio track the audio goes on, or "" for a new audio track.',
      },
      bar: {
        type: "integer",
        description:
          "For split: the bar the second part starts at, counted from 1. The clip is the one playing in that bar, and " +
          "the bar cannot be the clip's first. For rename, delete, move, duplicate or resize: any bar the clip plays in. " +
          "For loop, unloop and fades: any bar the clip or its repeats play in. For import: the bar the audio starts at, counted from 1. Otherwise 0.",
      },
      name: {
        type: "string",
        description:
          'For rename: the clip\'s new name, not empty and different from the one it has. For create: the new clip\'s name, or "" to ' +
          'name it after its track. Otherwise "".',
      },
      to_bar: {
        type: "integer",
        description:
          "For move: the bar the clip's first bar moves to, counted from 1, and not the bar it starts at now unless to_track names another track. " +
          "For duplicate: the copy's first bar, counted from 1, or 0 for straight after the clip, or for the same bars when to_track names another track. Otherwise 0.",
      },
      start_bar: {
        type: "integer",
        description: "For create: the new clip's first bar, counted from 1. For resize: the clip's new first bar, not after its last, or 0 to keep its start. Otherwise 0.",
      },
      end_bar: {
        type: "integer",
        description:
          "For create: the new clip's last bar, included, not before start_bar. For resize: the clip's new last bar, included, " +
          "not before its first, or 0 to keep its end. For loop: the last bar its repeats reach, after the clip's last bar. Otherwise 0.",
      },
      to_track: {
        type: "string",
        description:
          "For move: the track the clip moves to, named exactly as the user's message lists it, at the bar to_bar (its first " +
          "bar now, for the same bars), or \"\" to move it along its own track. For duplicate: the track the copy goes on, named the same way, " +
          "or \"\" for its own track. An audio clip goes only onto another audio track, a clip of notes only onto a track that plays notes. Otherwise \"\".",
      },
      seconds: {
        type: "number",
        description: "For fades: its length, 0 taking it off. Otherwise -1.",
      },
    }),
    required: [...listedFields("change_clip")],
    additionalProperties: false,
  },
};

export function changeClipTool(
  bridge: Pick<Bridge, "changeClip" | "claudeMayImport" | "toolRequest">,
  onApplied: (result: SettingsResult) => void,
  pickAudio: () => Promise<AudioPicked | null> = NO_AUDIO_PICKED,
): Tool {
  return {
    spec: CHANGE_CLIP_SPEC,
    async run(input) {
      const asked = await fromCore(askedOf(bridge, "change_clip", input));
      if (asked.type !== "import") return summaryOnceDone(bridge.changeClip(asked), onApplied);
      await fromCore(bridge.claudeMayImport(asked.track, asked.bar));
      const picked = await fromCore(pickAudio());
      if (picked === null) return IMPORT_CANCELLED;
      return summaryOnceDone(bridge.changeClip({ ...asked, pick: picked.pick }), onApplied);
    },
  };
}

export interface SelectionNow {
  selected: () => readonly NoteRef[];
  gridTicks: () => number;
}

const NOTHING_SELECTED_NOW: SelectionNow = { selected: () => [], gridTicks: () => STEP_TICKS["1/16"] };

const COPY_BARS_SPEC: ToolSpec = {
  name: "copy_bars",
  strict: false,
  description:
    "Copy the notes of a range of bars to another place, once or several times in a row, without writing them " +
    "out: what Duplicate and copy and paste are to the user. Use it to repeat a bar or a section, and to lay a " +
    'section out along a long project. On one track, onto another track with to_track (by hand: copy, show the other ' +
    "track and paste), or with every_track true on every track at once (a whole section). The notes that start in from_start_bar to from_end_bar are put again starting at to_start_bar, " +
    "`times` times back to back: with on_top false in place of whatever starts in those bars (with every track, a " +
    "track that is silent in the bars copied becomes silent in the bars copied to), and with on_top true added on " +
    "top of it, which stays (with every track, a track that is silent in the bars copied is left as it is). Like write_notes it changes nothing: it " +
    "goes into the proposal, with your other calls of this answer, and the user accepts or rejects the whole. " +
    "It can copy notes you have proposed in this same answer (write a section with write_notes, then lay it " +
    "out with copy_bars), and to make a copy differ, write_notes the bars that should differ afterwards. The " +
    "copies must not land on the bars being copied, and must fit in the project: make it longer with " +
    "set_project first if they do not. Where a track copied has no clip in the bars copied to, accepting makes " +
    "one clip over each stretch of them that has none, named after the track and leaving the clips beside it as " +
    "they are; a track silent in the bars copied from and to gets none, and rejecting makes none.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("copy_bars", {
      source: {
        type: "string",
        enum: [...COPY_SOURCES],
        description:
          '"bars": the notes that start in from_start_bar to from_end_bar. "selection": the notes the user had selected ' +
          "when they asked (their message lists them), placed as paste places them: the earliest keeps its offset from " +
          "the Grid step it starts in, copies go back to back as Duplicate spaces them (the selection's length rounded up " +
          'to whole Grid steps), on the selection\'s own track or the one to_track names, on top. With "selection", from_start_bar and from_end_bar ' +
          'are 0, every_track is false, track is "" or the selection\'s track, and on_top is true. The place aimed at is snapped down ' +
          "to the Grid step, as paste snaps the playhead, so with a coarse Grid a beat can land earlier: the result names where the copies went. " +
          "It copies the selected notes as they are in the music, not as a proposal of yours would change them.",
      },
      track: {
        type: "string",
        description:
          'The track to copy on, named exactly as the user\'s message lists it. "" only with every_track true, or with ' +
          'source "selection".',
      },
      to_track: {
        type: "string",
        description:
          'The track the copies go on, named exactly as the user\'s message lists it, or "" for the track copied. "Put the bass ' +
          'line on the synth too" is track "Bass", to_track "Synth". The copies land in the same way, in place or on top; ' +
          'a copy to another track may land on the same bars. "Put this fill on the toms track too" is source "selection", ' +
          'to_track "Toms". "" with every_track true. A drum ' +
          "kit and a pitched track cannot copy to each other, and an audio track takes no copies.",
      },
      every_track: {
        type: "boolean",
        description:
          "true to copy the bars of every track at once (a whole section), with track empty; false to copy on " +
          "the one track named. Said outright, so that a track left out by mistake is never a copy of all of them.",
      },
      from_start_bar: { type: "integer", description: 'First bar to copy, counted from 1; 0 with source "selection".' },
      from_end_bar: { type: "integer", description: 'Last bar to copy, inclusive; 0 with source "selection".' },
      to_start_bar: {
        type: "integer",
        description: 'The bar the first copy starts at; 0 with source "selection" and to_beat 0 for straight after the selection, as Duplicate puts it.',
      },
      to_beat: {
        type: "integer",
        description:
          "The beat of to_start_bar the first copy starts on, counted from 1 as the meter counts beats (in 6/8 an " +
          'eighth note), or 0 for the bar line. "Copy bar 4 to start on beat 3 of bar 8" is to_start_bar 8, to_beat 3. ' +
          "The copies still go back to back, each as long as the bars copied, so a copy can run over a bar line.",
      },
      times: {
        type: "integer",
        description:
          "How many copies, back to back from to_start_bar: 1 for one. Copying bars 1 to 4 to bar 5 three times " +
          "fills bars 5 to 16.",
      },
      variation: {
        type: "string",
        description:
          'Empty ("") unless the proposal is a set of labelled variations: then the label of the variation this copy ' +
          "belongs to, whose notes it copies.",
      },
      on_top: {
        type: "boolean",
        description:
          'false: the copies take the place of what starts in the bars they land on. true: they are added on top of it, ' +
          'and nothing gives way: when the user says "over", "layer" or "add" (put the clap pattern over the beat).',
      },
      extend: {
        type: "boolean",
        description:
          "As for write_notes: true adds this to the proposal already open from an earlier message (and can " +
          "copy what that proposes); false starts a new proposal if this is the first call of your answer. " +
          "Within one answer your calls are collected whatever this says.",
      },
      summary: summaryField(
        "On one track it replaces that track's summary, so say what the proposal now does there as a whole (\"The busier " +
          'groove, played four times."). With every_track true it goes only to the tracks that have none yet in this ' +
          "proposal, so a track whose part you wrote keeps your words for it.",
      ),
    }),
    required: [...listedFields("copy_bars")],
    additionalProperties: false,
  },
};

export function copyBarsTool(
  bridge: Pick<Bridge, "copyBars" | "copyNotes" | "toolRequest">,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
  now: SelectionNow = NOTHING_SELECTED_NOW,
): Tool {
  return {
    spec: COPY_BARS_SPEC,
    async run(input) {
      const asked = await fromCore(askedOf(bridge, "copy_bars", input));
      const into = joinedProposal(proposals, asked.extend);
      const proposed = ({ project }: WriteResult) => onProposed(project);
      if (asked.source === "selection") {
        const notes = requested(notesToCopy(asked, now.selected(), now.gridTicks()));
        return summaryOnceDone(bridge.copyNotes({ ...notes, into }), proposed);
      }
      const { extend: _extend, source: _source, ...copy } = asked;
      return summaryOnceDone(bridge.copyBars({ ...copy, into }), proposed);
    },
  };
}

function steppedMix({ step, ...made }: MixResult): SettingsResult | null {
  return step === null ? null : { ...made, step };
}

const MIX_TRACK_SPEC: ToolSpec = {
  name: "mix_track",
  strict: true,
  description:
    "Set how a track is heard: mute it, solo it, or set its volume, as the user does with the M and S " +
    `switches and the fader on each track. Give the ones to change, and "${UNCHANGED}" (${LEAVE_VOLUME} for the volume) for the rest; one track per call. ` +
    "It takes effect at once (it is not a proposal) and the user sees it in the track list. It is saved with " +
    "the project. Whether it is an undo step the user sets in SAW's Settings (Undo Claude's Mix Changes), and the " +
    "user's message says which way it is set: when it is not, take it back by setting it back. A muted " +
    "track is silent. While any track is soloed, only soloed tracks are heard. The volume only turns a track " +
    `down: ${FULL_VOLUME} is the top of the fader, where the track plays as written, and 0 is silent. ` +
    'A plain "quieter" or "louder", "turn it down" or "turn it up", about a track means its fader, set here, not the ' +
    "velocity of the notes, and it counts as the user asking for it; about the whole song it means the master volume, with set_project. " +
    "A track already at the top " +
    "cannot be made louder: say so, and turn the others down only when the user asks for that. " +
    "The user's message says how each track is set where that is not as it starts (unmuted, not soloed, " +
    "volume 100).",
  inputSchema: {
    type: "object",
    properties: propertiesOf("mix_track", {
      track: { type: "string", description: "The track's name exactly as the user's message lists it." },
      muted: { type: "string", enum: [...SWITCH], description: `"on" to mute the track, "off" to unmute it, "${UNCHANGED}" to leave it.` },
      soloed: { type: "string", enum: [...SWITCH], description: `"on" to solo the track, "off" to end its solo, "${UNCHANGED}" to leave it.` },
      volume: {
        type: "integer",
        description: `The fader's position, 0 (silent) to ${FULL_VOLUME} (as written), or ${LEAVE_VOLUME} to leave it.`,
      },
    }),
    required: [...listedFields("mix_track")],
    additionalProperties: false,
  },
};

export function mixTrackTool(
  bridge: Pick<Bridge, "mixTrack" | "toolRequest">,
  onChanged: (project: ProjectView) => void,
  onApplied: (result: SettingsResult) => void,
): Tool {
  return {
    spec: MIX_TRACK_SPEC,
    async run(input) {
      return summaryOnceDone(bridge.mixTrack(await fromCore(askedOf(bridge, "mix_track", input))), (mixed) => {
        const stepped = steppedMix(mixed);
        if (stepped) onApplied(stepped);
        else onChanged(mixed.project);
      });
    },
  };
}

const ONLY_THE_VIEW =
  "This is the user's view of the project: the music has not changed, and there is nothing here to undo.";

const SET_VIEW_SPEC: ToolSpec = {
  name: "set_view",
  strict: false,
  description:
    "Change what the user is looking at in the editor, as they do by hand: which track is showing, the Grid " +
    "step (where their clicks land and how far the arrow keys move a note), which bars are in view (to zoom " +
    "or scroll to a passage; every bar of the project to show it all), and what is selected: some notes, " +
    `or one clip; what R records on an instrument or drum track, the keyboard or the user's voice (a hum, or a beatbox on a drum track); whether a hum snaps to the key; whether the metronome clicks; whether R from stopped counts in a bar first; whether the user's recordings snap to the Grid step; how the metronome's click sounds (its volume, pitch and length, kept for SAW as a whole); SAW's brightness and colour theme (kept for SAW as a whole too); whether each track head shows its pan knob and its two notes-behind switches, which controls the toolbar leaves out and how wide the track list and the chat are (kept with the project); whether the window is in Write or Mix (SAW's own layouts, kept for SAW as a whole); and a layout the user saved, by its name, which sets those and the song map, the sound menus and the notes behind at once. Give the ones to change and "", 0, -1, "${UNCHANGED}" or ["${UNCHANGED}"] for the rest. It changes nothing in the ` +
    "music and is not a proposal. Use it, and each field, only when the user asks (\"show me the bass\", \"zoom in on bars 5 to 8\", " +
    "\"select the last two bars\", \"select the last beat of bar 4\", \"select only the hats in bars 1 to 4\", \"select the verse clip\", \"select the high C in bar 3\"). Select a clip or notes only when the user asks, " +
    "and do not change the track showing unasked: the user is working there, showing another track lets go " +
    "of what they had selected, and what is selected is what their next key (Delete, the arrows) acts on. " +
    "Selecting a clip lets go of the notes selected, and selecting notes lets go of a clip. Notes can also be added to the selection or taken out of it (select_how). Selecting notes " +
    "makes them the selection for transform_notes too. A proposal already brings a track it changes into " +
    "view, so do not use this to show what you proposed.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("set_view", {
      track: {
        type: "string",
        description: 'The track to show in the editor, named exactly as the user\'s message lists it, or "" to leave it.',
      },
      grid: {
        type: "string",
        enum: [...Object.keys(STEP_TICKS), UNCHANGED],
        description: `The Grid step, as a note value, or "${UNCHANGED}". It is saved with the project and is not an undo step.`,
      },
      show_start_bar: { type: "integer", description: "First bar to bring into view, counted from 1, or 0." },
      show_end_bar: { type: "integer", description: "Last bar to bring into view, inclusive, or 0. Give both or neither." },
      select: {
        type: "string",
        enum: [UNCHANGED, "none", "bars", "clip", "notes"],
        description:
          `"none" to select nothing; "bars" to select the notes that start in select_start_bar to ` +
          `select_end_bar of the track showing (the one named in track, if you name one), from select_start_beat to select_end_beat if they are not 0, only those of select_pitches if it names any; "clip" to select ` +
          `the clip of that track playing in select_start_bar, which can be any bar it plays in; "notes" to select ` +
          `exactly the notes named in select_notes, on that track; or "${UNCHANGED}".`,
      },
      select_start_bar: {
        type: "integer",
        description: 'With select "bars": the first bar. With select "clip": a bar the clip plays in. Otherwise 0.',
      },
      select_end_bar: { type: "integer", description: 'With select "bars": the last bar, inclusive. Otherwise 0.' },
      select_start_beat: {
        type: "integer",
        description:
          'With select "bars": the beat of select_start_bar the selection starts on, counted from 1 as the time signature counts beats ' +
          "(in 6/8 a beat is an eighth note), or 0 to start at the bar line. Otherwise 0.",
      },
      select_end_beat: {
        type: "integer",
        description:
          'With select "bars": the last beat of select_end_bar in the selection, included, counted as select_start_beat is, or 0 for ' +
          'the whole bar ("the last beat of bar 4" in 4/4: bars 4 to 4, beats 4 to 4). A beat past the time signature is refused. Otherwise 0.',
      },
      select_notes: {
        type: "string",
        description:
          'With select "notes": the notes to select, one per line, each as read_region lists it: its position and its pitch, ' +
          'or its pad on a drum kit\'s track ("3.2.240 C5", "5.1.000 snare"); a whole read_region line is fine too. If a line ' +
          'names no note there, nothing is selected and you are told which line and what starts near it. A note heard only ' +
          'in a loop\'s repeats cannot be selected. Otherwise "".',
      },
      select_how: {
        type: "string",
        enum: [...SELECT_HOWS],
        description:
          `With select "bars" or "notes": "${REPLACE}" to make the notes found the selection; "add" to add them to what is selected, as Shift-box does ` +
          `("add the kick in bar 2 to that"); "remove" to take them out of it, as Shift-click does ("leave the last note out"). Adding lets go of a ` +
          `clip selected. Adding or taking out works only on the track showing, since a selection is of one track; taking out a note that is not ` +
          `selected changes nothing and is refused. The answer gives the whole selection afterwards. Otherwise "${REPLACE}".`,
      },
      select_pitches: {
        type: "string",
        description:
          'With select "bars": the pitches, or the pads on a drum kit\'s track, to select there and no others, separated by commas ' +
          '("closed-hat, open-hat", "G2"), or "" for every pitch. Other notes in those bars stay unselected; if none of those ' +
          'pitches start there, nothing changes and you are told what does. Otherwise "".',
      },
      record_input: {
        type: "string",
        enum: [...RECORD_INPUTS, UNCHANGED],
        description:
          `What R records on an instrument or drum track: "keys" (the MIDI keyboard) or "voice" (from the microphone: ` +
          `a hum on an instrument track, which lands as ordinary notes, or a beatbox on a drum track, whose hits land as ` +
          `drum notes on the pads of the sounds the user taught SAW), or "${UNCHANGED}". It is saved with the ` +
          "project and is not an undo step. You still cannot record.",
      },
      key_snap: {
        type: "string",
        enum: [...SWITCH],
        description:
          `Whether the user's hummed takes snap to the project's key: "on" puts each hummed note on the nearest note in the key, ` +
          `"off" on the nearest semitone, "${UNCHANGED}" leaves it. Keyboard takes are never snapped, and with no key set it has no ` +
          "effect. It is saved with the project and is not an undo step.",
      },
      metronome: {
        type: "string",
        enum: [...SWITCH],
        description:
          `Whether the metronome clicks while the transport runs, playing or recording: "on", "off", or "${UNCHANGED}". ` +
          "It is saved with the project and is not an undo step. The count-in before a recording clicks either way. " +
          "You still cannot play or record.",
      },
      count_in: {
        type: "string",
        enum: [...SWITCH],
        description:
          `Whether R from stopped counts in one bar of clicks before recording: "on" counts in, "off" records at once, "${UNCHANGED}" leaves it. ` +
          "R while playing, and a hummed take, always start at once. It is saved with the project and is not an undo step. " +
          "You still cannot record.",
      },
      record_snap: {
        type: "string",
        enum: [...SWITCH],
        description:
          `Whether each pass the user records snaps to the Grid step: "on" lands its notes' starts on the Grid step and keeps their lengths, as Q does, inside the pass's own undo step; "off" keeps the timing as played; "${UNCHANGED}" leaves it. ` +
          "It is saved with the project and is not an undo step. You still cannot record. " +
          "To tighten a take already recorded, use transform_notes' quantise instead.",
      },
      clips_strip: {
        type: "string",
        enum: [...SWITCH],
        description:
          `Whether the song map shows above the piano roll, one row per track with its clips across the whole song, the cycle and the playhead: "on" shows it, "off" hides it, "${UNCHANGED}" leaves it. ` +
          "It is saved with the project and is not an undo step.",
      },
      sound_menus: {
        type: "string",
        enum: [...SWITCH],
        description:
          `How each track in the track list shows its sound: "on" as a menu, with an Open plugin button under it for a plugin; "off" as a button with the plugin's name that opens it, and a Change list under it; "${UNCHANGED}" leaves it. ` +
          "It is saved with the project and is not an undo step.",
      },
      click_volume: {
        type: "integer",
        minimum: -1,
        maximum: CLICK_RANGES.volume.max,
        description:
          `How loud the metronome's click is, in percent: ${CLICK_RANGES.volume.max} is as built, 0 silent; -1 leaves it. ` +
          "The count-in clicks with it too, and the master volume still turns it down. It is kept for SAW as a whole, not with the project, and is not an undo step. " +
          "For \"quieter\" or \"louder\", move it from the value in <project_context> (100 when it says nothing) by about 20 to 30, and say the number you chose.",
      },
      click_pitch: {
        type: "string",
        enum: [...CLICK_PITCHES, UNCHANGED],
        description:
          `How high the metronome's click sounds, in semitones from its own pitch: "0" is as built, "-12" an octave lower, "12" an octave higher; "${UNCHANGED}" leaves it. ` +
          "The first click of each bar stays a fourth above the others. Kept for SAW as a whole, not an undo step. " +
          "For \"lower\" or \"higher\", move it from the value in <project_context> (0 when it says nothing) by a few semitones.",
      },
      click_length: {
        type: "integer",
        minimum: 0,
        maximum: CLICK_RANGES.lengthMs.max,
        description:
          `How long the metronome's click rings, in milliseconds, from ${CLICK_RANGES.lengthMs.min} to ${CLICK_RANGES.lengthMs.max} (30 as built); 0 leaves it. ` +
          "Kept for SAW as a whole, not an undo step.",
      },
      pan_knobs: {
        type: "string",
        enum: [...SWITCH],
        description:
          `Whether each track head in the track list shows its small pan knob: "on" shows it, "off" hides it (the pan stays as it is), "${UNCHANGED}" leaves it. ` +
          "Kept with the project, not an undo step; the user's too in View ▸ Track Heads.",
      },
      notes_behind_switches: {
        type: "string",
        enum: [...SWITCH],
        description:
          `Whether each track head shows its two notes-behind switches (its notes drawn behind the other tracks, the other tracks' notes drawn behind it): "on" shows them, "off" hides them (they keep working as set, and the track's right-click menu still has them), "${UNCHANGED}" leaves it. ` +
          "Kept with the project, not an undo step; set_notes_behind sets the switches themselves.",
      },
      theme: {
        type: "string",
        enum: [...THEMES, UNCHANGED],
        description:
          `SAW's Brightness in Settings ▸ Appearance: "system" is Follow My Mac, "light" and "dark" hold SAW light or dark, "${UNCHANGED}" leaves it. ` +
          "Kept for SAW as a whole, not an undo step.",
      },
      colours: {
        type: "string",
        description:
          'SAW\'s colour theme (Settings ▸ Appearance): a theme\'s name, or a "saw-theme:" line you make then a short name; "" leaves it. ' +
          "An unknown name is refused with every name and how to write a line.",
      },
      toolbar_hidden: {
        type: "array",
        items: { type: "string", enum: [...TOOLBAR_ITEMS, UNCHANGED] },
        description:
          `Every toolbar control to leave out of the toolbar, the whole list: [] shows them all, ["${UNCHANGED}"] leaves it. Play, Record and the status are always shown, and a hidden control's key still works. ` +
          "Kept with the project, not an undo step; the user's too in View ▸ Customize Toolbar…. Give the controls already hidden too.",
      },
      strip: {
        type: "array",
        items: { type: "string", enum: [...STRIP_ENTRIES.map((entry) => entry.id), UNCHANGED] },
        description:
          `The icons on the strip at the window's right edge, in order, each once: the rest come off it and still open by their keys; [] for none, ["${UNCHANGED}"] leaves it. ` +
          "Kept for SAW as a whole, not an undo step; the user's too in View ▸ Customize Strip….",
      },
      track_list_width: {
        type: "integer",
        minimum: 0,
        maximum: PANE_LIMITS.trackList.most,
        description:
          `How wide the track list at the window's left is, in pixels, from ${PANE_LIMITS.trackList.least} to ${PANE_LIMITS.trackList.most} (${DEFAULT_PANE_WIDTHS.trackList} as built); 0 leaves it. ` +
          "The user's too by dragging its right edge. Part of the project's layout: kept with the project and in a layout saved, not an undo step. Move it by about 60 to 100 for \"wider\" or \"narrower\" from the width <project_context> gives (as built when it gives none).",
      },
      chat_width: {
        type: "integer",
        minimum: 0,
        maximum: PANE_LIMITS.chat.most,
        description:
          `How wide the chat at the window's right is, in pixels, from ${PANE_LIMITS.chat.least} to ${PANE_LIMITS.chat.most} (${DEFAULT_PANE_WIDTHS.chat} as built); 0 leaves it. ` +
          "The user's too by dragging its left edge. Part of the project's layout: kept with the project and in a layout saved, not an undo step. Move it by about 60 to 100 for \"wider\" or \"narrower\" from the width <project_context> gives (as built when it gives none).",
      },
      song_map_height: {
        type: "integer",
        minimum: 0,
        maximum: PANE_LIMITS.songMap.most,
        description:
          `How tall the song map may grow, in pixels, from ${PANE_LIMITS.songMap.least} to ${PANE_LIMITS.songMap.most} (${SONG_MAP_HEIGHT_AS_BUILT} as built); 0 leaves it. A song with fewer tracks keeps the map as short as its rows. ` +
          "The user's too by dragging its bottom edge. Part of the project's layout: kept with the project and in a layout saved, not an undo step. Move it by about 60 to 100 for \"taller\" or \"shorter\" from the height <project_context> gives (as built when it gives none).",
      },
      layout: {
        type: "string",
        description:
          "\"Write\" or \"Mix\", SAW's own layouts, or the name of a layout the user saved in View ▸ Layouts, to apply; \"\" leaves it. \"Write\" shows the track list and piano roll, \"Mix\" the song map above the tracks as side-by-side channel strips with Master at the right end; the two change nothing else, are kept for SAW as a whole and leave the project unedited (the user's ⌘1 and ⌘2). A saved layout also sets at once which toolbar controls and track-head parts show, the song map, the sound menus, whether other tracks' notes show behind, the widths of the track list and the chat and the song map's height, and Write or Mix as it was saved; it is applied before the other fields of this call, which then change it. " +
          "A saved layout's parts are saved with the project, not an undo step. A name that is neither SAW's own nor saved is refused with every name, so try the user's words first.",
      },
      layout_action: {
        type: "string",
        enum: ["apply", "save", "update", "delete"],
        description:
          "What to do with the layout named in layout: \"apply\" applies it, and is what to send when layout is \"\"; \"save\" saves the layout in the window, after this call's other fields, under that new name; \"update\" makes that saved layout the one in the window, after this call's other fields; \"delete\" deletes it from View ▸ Layouts, projects keeping the layout they have. " +
          "Saved layouts are kept for SAW as a whole.",
      },
    }),
    required: [...listedFields("set_view")],
    additionalProperties: false,
  },
};

export function setViewTool(
  bridge: Pick<Bridge, "toolRequest">,
  onView: (change: ViewChange) => Promise<ViewChanged>,
  onSelected: (selection: Selected) => void = () => {},
): Tool {
  return {
    spec: SET_VIEW_SPEC,
    async run(input) {
      const change = { ...NO_VIEW_CHANGE, ...(await fromCore(askedOf(bridge, "set_view", input))) };
      const { done, selection } = await onView(change);
      if (selection !== null) onSelected(selection);
      return `Done: ${done.join("; ")}. ${ONLY_THE_VIEW}`;
    },
  };
}

const SET_NOTES_BEHIND_SPEC: ToolSpec = {
  name: "set_notes_behind",
  strict: false,
  description:
    "Set whether other tracks' notes are drawn faintly behind the track the user is editing: the switches in " +
    "their track list. `all` is the switch for every track at once (\"Show other tracks\"). For one track, " +
    "name it in `track` and give on_others (whether its notes are drawn behind the other tracks) and " +
    `others_here (whether the other tracks' notes are drawn behind it). Give the ones to change and "${UNCHANGED}" ` +
    "for the rest. A track's own switches have no effect while `all` is off. Notes are only ever drawn " +
    "behind a track of the same kind: a drum kit's hits are not drawn behind a track of pitches, nor pitches " +
    "behind a kit. It is saved with the project and is not an undo step. Use it when the user asks (\"hide " +
    "the other tracks\", \"show me the bass behind the chords\").",
  inputSchema: {
    type: "object",
    properties: propertiesOf("set_notes_behind", {
      all: {
        type: "string",
        enum: [...SWITCH],
        description: `"on" to draw other tracks' notes behind the track showing at all, "off" for none, "${UNCHANGED}" to leave it.`,
      },
      track: {
        type: "string",
        description: 'The track on_others and others_here are for, named exactly as the user\'s message lists it. Otherwise "".',
      },
      on_others: {
        type: "string",
        enum: [...SWITCH],
        description: `Whether that track's notes are drawn behind the other tracks: "on", "off", or "${UNCHANGED}".`,
      },
      others_here: {
        type: "string",
        enum: [...SWITCH],
        description: `Whether the other tracks' notes are drawn behind that track: "on", "off", or "${UNCHANGED}".`,
      },
    }),
    required: [...listedFields("set_notes_behind")],
    additionalProperties: false,
  },
};

export function setNotesBehindTool(bridge: Pick<Bridge, "toolRequest">, onView: (change: ViewChange) => Promise<ViewChanged>): Tool {
  return {
    spec: SET_NOTES_BEHIND_SPEC,
    async run(input) {
      const change = { ...NO_VIEW_CHANGE, ...(await fromCore(askedOf(bridge, "set_notes_behind", input))) };
      const { done } = await onView(change);
      return `Done: ${done.join("; ")}. It is saved with the project and is not an undo step. ${ONLY_THE_VIEW}`;
    },
  };
}

const SET_ASIDE_PROPOSALS_SPEC: ToolSpec = {
  name: "set_aside_proposals",
  strict: false,
  description:
    "List or bring back the proposals of yours that are set aside. A proposal the user did not accept is set " +
    "aside: one they rejected, one a newer proposal replaced, and one closed by an edit, an undo, a change to the " +
    "tracks or a shorter project. The most recent are kept so that they can be brought back. list " +
    "gives them newest first, each by its number, with what it changed, why it was set aside, and whether it can be " +
    "brought back as the music is now or, if not, why not. bring_back " +
    "reopens one against the music as it is now (a write or a copy takes the place of whatever starts in its bars " +
    "now; a transform brings back each note it changed as it proposed it, one deleted since included, and leaves notes added since alone) as a new proposal with a new number, which the user hears and accepts or rejects as usual; it sets " +
    "aside the proposal that is open, if one is. It is refused, saying why, when the proposal cannot come back: when list " +
    "says one can't be brought back, tell the user why instead of trying.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("set_aside_proposals", {
      operation: {
        type: "string",
        enum: [...SET_ASIDE_OPERATIONS],
        description: "list: the proposals set aside, newest first. bring_back: reopen the one numbered proposal.",
      },
      proposal: {
        type: "integer",
        description: "For bring_back: the proposal's number, as list gives it. For list: 0.",
      },
    }),
    required: [...listedFields("set_aside_proposals")],
    additionalProperties: false,
  },
};

export function setAsideProposalsTool(
  bridge: Pick<Bridge, "listSetAside" | "claudeBringsBack" | "toolRequest">,
  onBroughtBack: (from: number, project: ProjectView) => void,
): Tool {
  return {
    spec: SET_ASIDE_PROPOSALS_SPEC,
    async run(input) {
      const asked = await fromCore(askedOf(bridge, "set_aside_proposals", input));
      if (asked.operation === "list") return fromCore(bridge.listSetAside());
      const result = await bridge.claudeBringsBack(asked.proposal).catch((error: unknown) => {
        throw new Error(isBringBackRefused(error) ? error.said : messageOf(error));
      });
      onBroughtBack(asked.proposal, result.project);
      return result.summary;
    },
  };
}

const PICK_VARIATION_SPEC: ToolSpec = {
  name: "pick_variation",
  strict: false,
  description:
    "Pick which of the open proposal's variations a track takes, as the user does with the buttons on each " +
    "track's row of the proposal card: the drums from one variation, the bass from another. Give a track's name to " +
    'pick for that track only, or "" to pick the variation for every track, as the user does with the number keys. ' +
    "A variation with no notes for a track leaves that track as it is. It changes nothing in the music: the user " +
    "hears every track's picked part together and accepts or rejects them as one change. Pick only when the user asks.",
  inputSchema: {
    type: "object",
    properties: propertiesOf("pick_variation", {
      track: {
        type: "string",
        description: 'The name of a track the open proposal changes, as the user\'s message lists it, or "" for every track.',
      },
      variation: { type: "string", description: "The variation's label, as <project_context> gives it." },
    }),
    required: [...listedFields("pick_variation")],
    additionalProperties: false,
  },
};

export function pickVariationTool(bridge: Pick<Bridge, "pickVariationNamed" | "toolRequest">, onPicked: (project: ProjectView) => void): Tool {
  return {
    spec: PICK_VARIATION_SPEC,
    async run(input) {
      const { track, variation } = await fromCore(askedOf(bridge, "pick_variation", input));
      return summaryOnceDone(bridge.pickVariationNamed(track, variation), ({ project }) => onPicked(project));
    },
  };
}

export const LYRICS_SHOWN =
  "Shown to the user as a lyrics card, which they can edit in place. Their version, edits included, comes with each " +
  "later message in the project_context block: work from it, not from what you proposed. Don't repeat the lyrics in your reply.";

const PROPOSE_LYRICS_SPEC: ToolSpec = {
  name: "propose_lyrics",
  strict: false,
  description:
    "Show the user lyrics as a card in the chat: a title, then the sections (verse, chorus, bridge and so on) in " +
    "the order they are sung, each with its lines.",
  inputSchema: {
    type: "object",
    properties: {
      title: { type: "string", description: "The song's or the lyrics' title." },
      sections: {
        type: "array",
        description: "A section sung again, such as a chorus, is given again where it comes.",
        items: {
          type: "object",
          properties: {
            name: { type: "string", description: 'What the section is, for example "Verse 1" or "Chorus".' },
            lines: { type: "array", items: { type: "string" }, description: "The section's lines, one sung line each." },
          },
          required: ["name", "lines"],
          additionalProperties: false,
        },
      },
      written_by: {
        type: "string",
        enum: [...WRITERS],
        description: "claude: you wrote them. user: the user's own words, with no original of yours.",
      },
    },
    required: ["title", "sections", "written_by"],
    additionalProperties: false,
  },
};

export function proposeLyricsTool(onLyrics: (lyrics: Lyrics, by: WrittenBy) => void): Tool {
  return {
    spec: PROPOSE_LYRICS_SPEC,
    async run(input) {
      const { lyrics, by } = requested(lyricsProposedAsked(input));
      onLyrics(lyrics, by);
      return LYRICS_SHOWN;
    },
  };
}

const LYRICS_LIST_SPEC: ToolSpec = {
  name: "lyrics_list",
  strict: false,
  description:
    "List or read the project's lyrics cards, from this conversation or an earlier one, each kept with every version " +
    "the user saved. list gives them newest first, each by its number with its title, when it was made and its " +
    "versions with when each was saved, and the time now. read gives one version's words. make_current adds an old " +
    "version's words as a new version, so nothing is lost, and the card in the chat shows them; list and read change nothing.",
  inputSchema: {
    type: "object",
    properties: {
      operation: {
        type: "string",
        enum: [...LYRICS_LIST_OPERATIONS],
        description: "list: every lyrics card and its versions. read: one version's words. make_current: make an old version the card's current words.",
      },
      card: { type: "integer", description: "For read and make_current: the card's number, as list gives it. For list: -1." },
      version: {
        type: "integer",
        description:
          "For read: 0 for your original, 1 and up for the user's saved versions, -1 for the user's current words. " +
          "For make_current: 0 or a saved version's number. For list: -1.",
      },
    },
    required: ["operation", "card", "version"],
    additionalProperties: false,
  },
};

export function lyricsListTool(
  lyricsKept: () => readonly LyricsCard[],
  onMakeCurrent: (card: number, lyrics: Lyrics) => void,
  now: () => number = Date.now,
): Tool {
  return {
    spec: LYRICS_LIST_SPEC,
    async run(input) {
      const asked = requested(lyricsListAsked(input));
      if (asked.operation === "list") return lyricsListed(lyricsKept(), now());
      if (asked.operation === "read") return requested(lyricsVersionRead(lyricsKept(), asked));
      const { card, lyrics, told } = requested(lyricsMadeCurrent(lyricsKept(), asked));
      onMakeCurrent(card, lyrics);
      return told;
    },
  };
}

const OFFER_LINES_SPEC: ToolSpec = {
  name: "offer_lines",
  strict: false,
  description:
    "Offer other ways to sing one line of a lyrics card, as buttons: a click puts one in place of that line, the old words kept in the card's versions. " +
    "SAW first checks each against the stresses of the notes the line is sung on; the result says which fit.",
  inputSchema: {
    type: "object",
    properties: {
      card: { type: "integer" },
      section: { type: "integer", description: "Counted from 1." },
      line: { type: "integer", description: "Counted from 1 in its section." },
      lines: { type: "array", items: { type: "string" }, description: "2 or 3 other lines." },
      language: { type: "string", enum: [...LANGUAGES] },
    },
    required: ["card", "section", "line", "lines", "language"],
    additionalProperties: false,
  },
};

export function offerLinesTool(
  lyricsKept: () => readonly LyricsCard[],
  projectNow: ProjectNow,
  stressSource: () => StressBatch,
  onOffered: (offer: LineOffer) => void,
): Tool {
  return {
    spec: OFFER_LINES_SPEC,
    async run(input) {
      const cards = lyricsKept();
      const asked = requested(lineOffersAsked(input, cards));
      const offer = await lineOffered(projectFrom(projectNow), cards, asked, stressSource());
      onOffered(offer);
      return lineOfferTold(offer);
    },
  };
}

export type AskTheUser = (questions: readonly Question[], signal?: AbortSignal) => Promise<string>;

const ASK_USER_SPEC: ToolSpec = {
  name: "ask_user",
  strict: false,
  description:
    "Ask the user to decide something, as a card in the chat with a button for each choice and a box to type " +
    "their own answer. Your reply waits until they answer, and the result gives each question with their answer: " +
    "a choice, words of their own, or a message they wrote instead of choosing, which may change what they want. " +
    "Use it only for a decision that is the user's (a matter of taste or of what they want), never for what you " +
    `can settle yourself by reading the project or by your own judgement. Ask 1 to ${MOST_QUESTIONS} questions at ` +
    "once; they are answered in turn. It changes nothing in the project.",
  inputSchema: {
    type: "object",
    properties: {
      questions: {
        type: "array",
        description: `1 to ${MOST_QUESTIONS} questions, asked in this order.`,
        items: {
          type: "object",
          properties: {
            question: { type: "string", description: "The question, short and plain, ending with a question mark." },
            choices: {
              type: "array",
              description: `${FEWEST_CHOICES} to ${MOST_CHOICES} choices, each a different answer.`,
              items: {
                type: "object",
                properties: {
                  label: { type: "string", description: 'The button\'s words, a few at most, for example "Push to 112 BPM".' },
                  line: { type: "string", description: "One short line under the button saying what the choice means or leads to, or \"\" for none." },
                },
                required: ["label", "line"],
                additionalProperties: false,
              },
            },
            recommended: {
              type: "integer",
              description: "The place in choices, counted from 0, of the choice you recommend, which the card shows first, marked Recommended; -1 for none.",
            },
          },
          required: ["question", "choices", "recommended"],
          additionalProperties: false,
        },
      },
    },
    required: ["questions"],
    additionalProperties: false,
  },
};

export function askUserTool(askTheUser: AskTheUser): Tool {
  return {
    spec: ASK_USER_SPEC,
    async run(input, signal) {
      return askTheUser(requested(questionsAsked(input)), signal);
    },
  };
}

const UPDATE_CHECKLIST_SPEC: ToolSpec = {
  name: "update_checklist",
  strict: false,
  description:
    "Show the user your plan for a request with three or more steps, as a checklist in the chat: a short title and " +
    "its steps, each not started, working on now, or done. Each call replaces the checklist whole, so call it first " +
    "with every step, then again as each step starts and ends, and it ticks off in place; you may add, reword or " +
    "drop steps. Never for a quick, single change or a question. It changes nothing in the project.",
  inputSchema: {
    type: "object",
    properties: {
      title: { type: "string", description: 'A few words for the whole request, for example "Building the verse".' },
      steps: {
        type: "array",
        description: `1 to ${MOST_CHECKLIST_STEPS} steps, in the order you'll do them.`,
        items: {
          type: "object",
          properties: {
            step: { type: "string", description: 'A few words for the step, for example "Drums".' },
            state: {
              type: "string",
              enum: [...STEP_STATES],
              description: "not_started, working (the one step you are on now; at most one) or done.",
            },
          },
          required: ["step", "state"],
          additionalProperties: false,
        },
      },
    },
    required: ["title", "steps"],
    additionalProperties: false,
  },
};

export function updateChecklistTool(onChecklist: (checklist: Checklist) => void): Tool {
  return {
    spec: UPDATE_CHECKLIST_SPEC,
    async run(input) {
      const checklist = requested(checklistAsked(input));
      onChecklist(checklist);
      return checklistTold(checklist);
    },
  };
}

export const WINDOW_SEEN =
  "SAW's main window as the user sees it now, scaled to fit what you read. Other apps, the desktop and plugins' own windows are not in it.";

const LOOK_AT_WINDOW_SPEC: ToolSpec = {
  name: "look_at_window",
  strict: false,
  description:
    "Take a picture of SAW's main window as the user sees it now, and see it: the tracks, the piano roll or Mix, " +
    "the chat and whatever else is open in it. Never other apps, the desktop, or a plugin's own window. Use it when " +
    'seeing helps ("does my mix look balanced?", "what\'s on screen?"), not for what project_context or a reading ' +
    "tool already tells you. The user sees a line saying you looked. It changes nothing.",
  inputSchema: { type: "object", properties: {}, required: [], additionalProperties: false },
};

export function lookAtWindowTool(lookAtWindow: () => Promise<Picture>): Tool {
  return {
    spec: LOOK_AT_WINDOW_SPEC,
    async run() {
      return { text: WINDOW_SEEN, pictures: [await lookAtWindow()] };
    },
  };
}

export const REMEMBER_SHOWN =
  "Shown to the user as a card to accept or reject. It is kept only if they accept it; what is kept comes in the " +
  "<preferences> block from their next message on. Don't repeat the fact in your reply.";

const REMEMBER_SPEC: ToolSpec = {
  name: "remember",
  strict: false,
  description:
    "Propose one fact about the user's preferences for SAW to remember across projects, as a card in the chat " +
    "they accept or reject: nothing is kept without their yes. Use it when they ask you to remember something, or " +
    "when you notice a lasting preference of theirs (a sound, a style, a way of working), never for a one-off " +
    "request or something about this project alone. It changes nothing in the project.",
  inputSchema: {
    type: "object",
    properties: {
      fact: {
        type: "string",
        description: `The preference as one short fact in the user's terms, ${MOST_PREFERENCE_CHARACTERS} characters at most, for example "Likes swung drums".`,
      },
    },
    required: ["fact"],
    additionalProperties: false,
  },
};

export function rememberTool(onRemember: (fact: string) => void): Tool {
  return {
    spec: REMEMBER_SPEC,
    async run(input) {
      onRemember(requested(preferenceAsked(input)));
      return REMEMBER_SHOWN;
    },
  };
}

export const EXPORT_CANCELLED = "The user closed the save panel, so nothing was written.";

const singersHowTo = KNOWN_SINGERS.map(({ singer, steps, ifTheWordsGoWrong }) => `For ${singer}: ${steps} ${ifTheWordsGoWrong}`).join(" ");

export type ExportTrack = (name: string) => Promise<TrackExported | null>;

const EXPORT_TRACK_SPEC: ToolSpec = {
  name: "export_track",
  strict: false,
  description:
    "Write one track alone as a MIDI file, as the user can from the track's menu (Export Track as MIDI…, or Export for " +
    "Synthesizer V… or Export for Vocaloid… when the track plays that singer's plugin): its notes, the words on its notes " +
    "as lyric events, and the song's tempo and time signature. Use it to send a part to a singer, a track playing the " +
    "Synthesizer V or Vocaloid plugin (find its plugin's name by the track's plugin id among the instrument plugins), or " +
    "whenever the user wants one track as MIDI. A save panel opens for the user to choose where the file goes and its " +
    "name; the result names the file written and the singer's next steps, or says the user cancelled. Tell the user the " +
    `steps left, which are theirs to do in the singer's own window. ${singersHowTo} When a Synthesizer V part's words ` +
    "arrive wrong, give the user the track's words in order as one line of text, one syllable per note, ready to paste " +
    "with Insert Lyrics…. Everything inside a singer's window is out of your sight: the words, phonemes, language and " +
    "tempo as set or edited there, its takes and its saved state; say so when asked about them. It changes nothing in the project.",
  inputSchema: {
    type: "object",
    properties: {
      track: { type: "string", description: "The track to export, named exactly as the user's message lists it." },
    },
    required: ["track"],
    additionalProperties: false,
  },
};

export function exportTrackTool(exportTrack: ExportTrack, onExported: (exported: TrackExported) => void): Tool {
  return {
    spec: EXPORT_TRACK_SPEC,
    async run(input) {
      const exported = await fromCore(exportTrack(requested(trackToExportAsked(input))));
      if (exported === null) return EXPORT_CANCELLED;
      onExported(exported);
      return exported.words;
    },
  };
}

const RESTART_PLUGIN_SPEC: ToolSpec = {
  name: "restart_plugin",
  strict: false,
  description:
    "Restart the plugins of a track, a bus or the master that are not running, as the user can with Restart on the strip or in its notice: " +
    "an instrument plugin or an effect that is missing, did not start in time, or stopped. A plugin still starting is not restarted: wait for it. " +
    "<project_context> lists the plugins that are not running. SAW starts them again with their saved settings and waits for them; " +
    "the result says whether they now run or what is still not running. It changes nothing in the project. " +
    "Use it when the user asks to try a plugin again, or agrees when you offer one.",
  inputSchema: {
    type: "object",
    properties: {
      track: { type: "string", description: 'The track or bus, named exactly as <project_context> lists it, or "" for the master.' },
    },
    required: ["track"],
    additionalProperties: false,
  },
};

export function restartPluginTool(bridge: Pick<Bridge, "restartPluginNamed">): Tool {
  return {
    spec: RESTART_PLUGIN_SPEC,
    async run(input) {
      return fromCore(bridge.restartPluginNamed(requested(pluginsToRestartAsked(input))));
    },
  };
}

type CheckLyricStress = (asked: StressCheckAsked) => Promise<string>;

const CHECK_LYRIC_STRESS_SPEC: ToolSpec = {
  name: "check_lyric_stress",
  strict: false,
  description:
    "Check whether the words sung on a track fall naturally on the music: each syllable's stress, as the word is said, " +
    "against where its note falls in the bar and how long it is held. It flags a weak syllable or word held on a strong " +
    'beat (such as "the" held on beat 1) and a word whose weak syllable the music leans on while its stressed one passes ' +
    'by ("singing" sung sing-ING). The result lists each mismatch by bar, beat and word, then any words SAW could not ' +
    "judge. A word no dictionary knows is looked up once, in a short separate ask to Claude, and kept in SAW's own list for every song; " +
    "a word still not known is listed as unknown, never guessed. A word the user marked (mark_word_stress) is judged by their mark, and a word whose syllables they typed by those syllables in place of its notes; where the two disagree the result says so. The mismatches are also marked on their notes in " +
    "the piano roll when that track is shown. It reads the notes as they are, not an open proposal's. It changes " +
    "nothing in the song. Explain what it finds in plain words; name the songwriting method behind it only when " +
    "the user asks why. To fix a mismatch, propose it, never change it outright: other words with put_words_on_notes, or the " +
    "notes moved with transform_notes or write_notes, each a proposal the user accepts or rejects.",
  inputSchema: {
    type: "object",
    properties: {
      track: { type: "string", description: "The track to check, named exactly as listed." },
      start_bar: { type: "integer", description: "First bar to check, counted from 1, or 0 with end_bar 0 for the whole track." },
      end_bar: { type: "integer", description: "Last bar to check, inclusive, or 0 with start_bar 0 for the whole track." },
      language: { type: "string", enum: [...LANGUAGES], description: "The language the words are in: en for English, es for Spanish." },
      words: {
        type: "string",
        description:
          "The words sung on these notes, as written, in order, so SAW knows where each word starts: from the lyrics card " +
          "they came from, or read from the notes' lyrics with read_region.",
      },
    },
    required: ["track", "start_bar", "end_bar", "language", "words"],
    additionalProperties: false,
  },
};

export function checkLyricStressTool(check: CheckLyricStress): Tool {
  return {
    spec: CHECK_LYRIC_STRESS_SPEC,
    async run(input) {
      return fromCore(check(requested(stressCheckAsked(input))));
    },
  };
}

type CheckVoiceLeading = (asked: VoiceLeadingAsked) => Promise<string>;

const CHECK_VOICE_LEADING_SPEC: ToolSpec = {
  name: "check_voice_leading",
  strict: false,
  description:
    "Check how voices move against each other: parallel and hidden fifths and octaves, crossing, overlap, leaps over an " +
    "octave, a large leap with no step back, the leading tone not rising, and singers' ranges in four parts. Give several " +
    "tracks (a voice each), or one track whose chords split into voices from the top. Rule sets: strict (species " +
    "counterpoint), common_practice (four-part harmony), loose (parallels in the outer voices only), or \"\" for the " +
    "project's lens to choose. Rules the lens sets aside (parallel fifths in rock) are never checked. The result lists " +
    "each finding by bar, beat, voices and rule; the piano roll marks its notes. It changes nothing. Explain in plain " +
    "words; name the method behind a rule only when the user asks why. To fix one, propose it with transform_notes, " +
    "write_notes or voice_chords, each a proposal the user accepts or rejects.",
  inputSchema: {
    type: "object",
    properties: {
      tracks: { type: "array", items: { type: "string" }, description: "The tracks to check, named exactly as listed." },
      start_bar: { type: "integer", description: "First bar, counted from 1, or 0 with end_bar 0 for the whole song." },
      end_bar: { type: "integer", description: "Last bar, inclusive, or 0 with start_bar 0 for the whole song." },
      rule_set: { type: "string", enum: [...RULE_SET_CHOICES], description: 'A rule set, or "" for the lens\'s choice.' },
    },
    required: ["tracks", "start_bar", "end_bar", "rule_set"],
    additionalProperties: false,
  },
};

export function checkVoiceLeadingTool(check: CheckVoiceLeading): Tool {
  return {
    spec: CHECK_VOICE_LEADING_SPEC,
    async run(input) {
      return fromCore(check(requested(voiceLeadingAsked(input))));
    },
  };
}

type FindSchemata = (asked: FindAsked) => Promise<string>;

const SCHEMATA_LISTED = SCHEMATA.map(({ id, stages }) => `${id} ${stages.map((stage) => stage.melody).join(" ")} over ${stages.map((stage) => stage.bass).join(" ")}`).join(", ");

const SCHEMATA_OFFERED =
  "Schemata are offered only under the Classical or Pop lens, or with no lens; under another the tool does nothing: tell " +
  "the user, and change the lens only if asked.";

const FIND_SCHEMATA_SPEC: ToolSpec = {
  name: "find_schemata",
  strict: false,
  description:
    "Find galant schemata (stock melody-over-bass patterns) in a melody track over a bass " +
    "track, or one track's top and bottom notes, in any key and rhythm; an arpeggiated bass between stages is missed. The result gives each by bars, key, notes and " +
    "typical harmony; the piano roll marks its notes. It changes nothing. " + SCHEMATA_OFFERED + " Name the method " +
    "only when the user asks why.",
  inputSchema: {
    type: "object",
    properties: {
      melody_track: { type: "string", description: "The melody's track, named exactly as listed." },
      bass_track: { type: "string", description: "The bass's track, or the melody's again for one track." },
      start_bar: { type: "integer", description: "First bar, counted from 1, or 0 with end_bar 0 for the whole song." },
      end_bar: { type: "integer", description: "Last bar, inclusive, or 0 with start_bar 0 for the whole song." },
    },
    required: ["melody_track", "bass_track", "start_bar", "end_bar"],
    additionalProperties: false,
  },
};

export function findSchemataTool(find: FindSchemata): Tool {
  return {
    spec: FIND_SCHEMATA_SPEC,
    async run(input) {
      return fromCore(find(requested(findAsked(input))));
    },
  };
}

const INSERT_SCHEMA_SPEC: ToolSpec = {
  name: "insert_schema",
  strict: false,
  description:
    "Propose a galant schema as a melody over a bass, in key, each line in the range of the notes already on its track; " +
    "the stages share the bars evenly. Melody over bass in degrees: " + SCHEMATA_LISTED + ". Monte, Fonte, Quiescenza: " +
    "major keys only. The tracks' notes in those bars are replaced. Like write_notes it opens a proposal " +
    "the user hears and accepts or rejects, joined to any proposal you made while answering this message. " + SCHEMATA_OFFERED,
  inputSchema: {
    type: "object",
    properties: {
      schema: { type: "string", enum: [...SCHEMA_IDS], description: "The schema." },
      key: { type: "string", description: 'The key, such as C, Bb or F#m; "" for the project\'s key.' },
      melody_track: { type: "string", description: "The track for the melody, named exactly as listed." },
      bass_track: { type: "string", description: "The track for the bass, or the melody's again for one track." },
      start_bar: { type: "integer", description: "The bar it starts on, counted from 1." },
      bars: { type: "integer", description: "How many bars it takes." },
      style: { type: "string", enum: [...SCHEMA_STYLES], description: "held: a note a stage; beats or eighths: the bass repeats on each." },
    },
    required: ["schema", "key", "melody_track", "bass_track", "start_bar", "bars", "style"],
    additionalProperties: false,
  },
};

export function insertSchemaTool(
  bridge: Pick<Bridge, "writeNotes">,
  projectNow: ProjectNow,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: INSERT_SCHEMA_SPEC,
    async run(input) {
      const { writes, told } = requested(schemaWritten(projectFrom(projectNow), requested(insertAsked(input))));
      const summaries: string[] = [];
      for (const write of writes) {
        const result = await fromCore(bridge.writeNotes({ ...write, into: joinedProposal(proposals, false) }));
        onProposed(result.project);
        summaries.push(result.summary);
      }
      return [...summaries, told].join("\n");
    },
  };
}

const CHECK_MIX_SPEC: ToolSpec = {
  name: "check_mix",
  strict: false,
  description:
    "Measure the mix in some bars, since you cannot hear it, and check it: SAW renders the mix and each heard track alone " +
    "and measures them. It finds two tracks strong in the same octave band at the same time (they mask each other, such as " +
    "bass and kick around 63 Hz), the mix too loud or too quiet for the target (more than 1 LU off, integrated loudness in " +
    "LUFS as ITU BS.1770 and EBU R 128 measure it), and its true peak over a -1 dBTP ceiling. The result gives each finding " +
    "with its numbers and where it starts, then the mix's and each track's numbers: integrated and loudest 3-second " +
    "loudness, true peak, crest factor, and the band a track is strongest in. Muted tracks are left out; masking is " +
    "measured in mono; a finding says when panning keeps the pair apart. When it does, give the clash, then the note, and suggest " +
    "EQ or the arrangement if the song must work in mono. It renders the song up to the last bar asked, which can take " +
    "a while for a long song with many tracks; it plays nothing and playback goes on. It changes nothing in the project. " +
    "Explain the findings in plain words with the numbers; name the method behind one only when the user asks why. " +
    "Suggest a fix in words (a track's level, pan or an EQ); change a track only when the user asks you to. Never " +
    "claim to have heard the mix.",
  inputSchema: {
    type: "object",
    properties: {
      start_bar: { type: "integer", description: "First bar to check, counted from 1, or 0 with end_bar 0 for the whole song." },
      end_bar: { type: "integer", description: "Last bar to check, inclusive, or 0 with start_bar 0 for the whole song." },
      target: {
        type: "string",
        enum: [...MIX_TARGETS],
        description:
          "The level to check against. streaming: -14 LUFS, as streaming services play back (the usual choice for a song). " +
          "broadcast: EBU R 128's -23 LUFS. k20, k14, k12: Bob Katz's K-System levels, read as -20, -14 and -12 LUFS " +
          "(k20 for film and classical, k14 for pop and rock, k12 for broadcast).",
      },
    },
    required: ["start_bar", "end_bar", "target"],
    additionalProperties: false,
  },
};

export function checkMixTool(bridge: Pick<Bridge, "checkMix">): Tool {
  return {
    spec: CHECK_MIX_SPEC,
    async run(input) {
      return fromCore(bridge.checkMix(requested(mixCheckAsked(input))));
    },
  };
}

export type ProjectNow = () => ProjectView | null;

function projectFrom(projectNow: ProjectNow): ProjectView {
  const project = projectNow();
  if (!project) throw new Error("No project is open.");
  return project;
}

interface CheckDone {
  told: string;
  trackIds: readonly TrackId[];
  findings: readonly Finding[];
}

type CheckRun<Asked> = (project: ProjectView, asked: Asked) => CheckDone | Promise<CheckDone>;

export function checkReported<Asked>(checker: string, run: CheckRun<Asked>, projectNow: ProjectNow, onFindings: OnFindings): (asked: Asked) => Promise<string> {
  return async (asked) => {
    const checked = await run(projectFrom(projectNow), asked);
    onFindings(checker, checked.trackIds, checked.findings);
    return checked.told;
  };
}

const lyricStressRun =
  (stressSource: () => StressBatch, onStressChecked: (kept: KeptStressCheck) => void): CheckRun<StressCheckAsked> =>
  async (project, asked) => {
    const checked = await lyricStressChecked(project, asked, stressSource());
    onStressChecked(keptCheck(asked, checked, project));
    return { told: checked.told, trackIds: [checked.trackId], findings: checked.findings };
  };

const voiceLeadingRun: CheckRun<VoiceLeadingAsked> = (project, asked) => requested(voiceLeadingChecked(project, asked));

const schemataRun: CheckRun<FindAsked> = (project, asked) => requested(schemataFound(project, asked));

const TALK_ABOUT_VOICINGS =
  "Explain the result in plain words: which notes hold over, which voice steps where, how close or open the chords sound. " +
  "Name the method behind it (Ted Greene's voicing groups such as V-2, his chord families and substitutions) only when the " +
  "user asks why or uses those words.";

const barFields = (what: string) => ({
  track: { type: "string", description: `The track ${what}, named exactly as listed.` },
  start_bar: { type: "integer", description: "First bar, counted from 1, or 0 with end_bar 0 for the whole track." },
  end_bar: { type: "integer", description: "Last bar, inclusive, or 0 with start_bar 0 for the whole track." },
});

const VOICE_CHORDS_SPEC: ToolSpec = {
  name: "voice_chords",
  strict: false,
  description:
    "Propose new voicings for chords, each moving to the next by the smallest steps and holding the notes two chords share: " +
    "the chords already on a track (three or more different notes struck together), or a chord list written onto it. " +
    "Every four-note voicing is sorted into Ted Greene's voicing groups by how its notes are spread: V-1 is close position, " +
    "V-2 and V-4 the common open voicings, higher numbers ever wider. Triads double their root; bigger chords leave out " +
    "the 5th, then the root. Other notes in the bars stay as they are: a melody, a bass line, a note sung to a lyric, or a " +
    "top note struck with a chord but held for its own length. It reads the notes as they " +
    "are, not an open proposal's: accept that first to voice its chords. Like write_notes it opens a " +
    "proposal the user hears and accepts or rejects, joined to any proposal you made while answering this message; it " +
    "never changes the project outright. The result lists each chord's notes, its group and, for guitar, its frets. " +
    TALK_ABOUT_VOICINGS,
  inputSchema: {
    type: "object",
    properties: {
      ...barFields("whose chords are voiced, or that the chord list is written onto"),
      chords: {
        type: "string",
        description:
          '"" to voice the chords already on the track. Otherwise a chord list, one chord per line: bar.beat, the chord ' +
          'symbol and its length in beats, for example "5.1 Dm7 4" then "6.1 G7 2". Symbols such as C, Am, G7, Cmaj7, ' +
          "Dm9, F#m7b5, Bbdim7, G7#5, C6/9, C/E. Chords already on the track under a listed chord are replaced; the rest stay.",
      },
      instrument: {
        type: "string",
        enum: [...INSTRUMENTS],
        description: "any: only the range limits the voicings (the usual choice). keyboard: two hands of an octave each. guitar: playable shapes in standard tuning.",
      },
      style: {
        type: "string",
        enum: [...STYLES],
        description:
          "smooth: whatever voicing moves least. close: close position (V-1). open: V-2 and V-4. wide: V-5 and wider. " +
          "moving_line: smooth, and inside a major or minor triad held two beats or more one inner voice steps down by " +
          "half steps (root, major 7th, 7th, 6th). V-1 to V-14: that group only, where the range allows.",
      },
      lowest: { type: "string", description: 'Lowest note allowed, such as C3, or "" for the instrument\'s usual range.' },
      highest: { type: "string", description: 'Highest note allowed, such as G5, or "" for the instrument\'s usual range.' },
      summary: summaryField("Say how the voicings change, in words the user knows."),
    },
    required: ["track", "start_bar", "end_bar", "chords", "instrument", "style", "lowest", "highest", "summary"],
    additionalProperties: false,
  },
};

export function voiceChordsTool(
  bridge: Pick<Bridge, "writeNotes">,
  projectNow: ProjectNow,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: VOICE_CHORDS_SPEC,
    async run(input) {
      const { write, told } = requested(voicedWrite(projectFrom(projectNow), requested(voiceChordsAsked(input))));
      const result = await fromCore(bridge.writeNotes({ ...write, into: joinedProposal(proposals, false) }));
      onProposed(result.project);
      return `${result.summary}\n${told}`;
    },
  };
}

const SUGGEST_SUBSTITUTIONS_SPEC: ToolSpec = {
  name: "suggest_substitutions",
  strict: false,
  description:
    "List the chords on a track in a range of bars and, for each, chords that could stand in for it, each with its reason: " +
    "a richer chord of the same family, the dominant a flat fifth away, chords with the same notes heard from another root. " +
    "It changes nothing. To try one, propose it with voice_chords and a chord list, so the user hears it and accepts or " +
    "rejects it. " +
    TALK_ABOUT_VOICINGS,
  inputSchema: {
    type: "object",
    properties: barFields("whose chords are looked at"),
    required: ["track", "start_bar", "end_bar"],
    additionalProperties: false,
  },
};

export function suggestSubstitutionsTool(projectNow: ProjectNow): Tool {
  return {
    spec: SUGGEST_SUBSTITUTIONS_SPEC,
    async run(input) {
      return requested(substitutionsTold(projectFrom(projectNow), requested(barsAsked(input))));
    },
  };
}

const REWRITE_CHORDS_SPEC: ToolSpec = {
  name: "rewrite_chords",
  strict: false,
  description:
    "Propose the chords on a track rewritten by one known method, voice-led from the chord before; other notes in the bars " +
    "stay. The card shows each chord before → after with the method named. Chords a method doesn't apply to are left alone; " +
    "only the result says which and why, so tell the user. If nothing changes, no proposal opens; a refusal may ask for more " +
    "bars. Like write_notes it opens a proposal the user hears and accepts or rejects, joined to any proposal you made while " +
    "answering this message; accepted, one undo takes it back. Say what changed in sound in plain words; name the method " +
    "only when the user asks why or named it.",
  inputSchema: {
    type: "object",
    properties: {
      ...barFields("whose chords (or melody) are rewritten"),
      method: {
        type: "string",
        enum: [...METHODS],
        description:
          "tritone_sub: each dominant 7th becomes the one a flat fifth away (G7 → Db7). negative_harmony: each chord " +
          "mirrored round the axis between the key's minor and major 3rd (in C, G7 → Fm6, C → Cm). coltrane_changes: the " +
          "chords before the last major chord in the bars become a cycle through keys a major third apart, each led in by " +
          "its V7, keeping a ii (Dm7 G7 Cmaj7 → Dm7 Eb7 Abmaj7 B7 Emaj7 G7 Cmaj7). barry_harris_chords: each major or minor " +
          "chord becomes its 6th chord where it starts and on beats 1 and 3, the diminished 7th a half step below on 2 and 4. " +
          "barry_harris_melody: on the melody's own track, three notes close below each melody note (a note with nothing " +
          "higher sounding over it) from the key's 6th chord or its diminished; unsung notes held under it are taken out. " +
          "applied_dominants: each chord after the first is led in by its own V7 in the second half of the chord before " +
          "(C F → C C7 F); not before a chord already led in by its V7, one with no perfect 5th, or after one under 2 beats. " +
          "gospel_turnaround: in a major key, the four chords before the last tonic chord become iii–vi–ii–V (in C: Em7 Am7 " +
          "Dm7 G7); the tonic and what follows stay.",
      },
      key: {
        type: "string",
        description: 'The key, such as C, Bb or F#m, for negative_harmony, gospel_turnaround and barry_harris_melody; "" for the project\'s key.',
      },
    },
    required: ["track", "start_bar", "end_bar", "method", "key"],
    additionalProperties: false,
  },
};

export function rewriteChordsTool(
  bridge: Pick<Bridge, "writeNotes">,
  projectNow: ProjectNow,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: REWRITE_CHORDS_SPEC,
    async run(input) {
      const { write, told } = requested(rewrittenWrite(projectFrom(projectNow), requested(rewriteAsked(input))));
      if (!write) return told;
      const result = await fromCore(bridge.writeNotes({ ...write, into: joinedProposal(proposals, false) }));
      onProposed(result.project);
      return `${result.summary}\n${told}`;
    },
  };
}

const NUMBER_MARKS =
  "Each number, or each bracket, is a bar; numbers count from the key's tonic: 6m minor, b7 a root outside the key, 4/1 a bass, 2m7 any chord " +
  "quality. (1 4) shares a bar evenly, (1... 4.) counts its beats with dots, ^4 is pushed an eighth note early, <1> is a " +
  "diamond (struck and held), NC no chord. A minor key counts from its own tonic (in Am, C is b3); name the relative major " +
  "to count from it.";

const CHART_IN_NUMBERS_SPEC: ToolSpec = {
  name: "chart_in_numbers",
  strict: false,
  description:
    "Read the chords on a track in a range of bars as a Nashville number chart, with the same chart in letters. It " +
    "changes nothing. " + NUMBER_MARKS + " SAW reads no diamonds off a track. Talk in numbers when the user does.",
  inputSchema: {
    type: "object",
    properties: {
      ...barFields("whose chords are charted"),
      key: { type: "string", description: 'The key the numbers count from, such as C, Bb or F#m; "" for the project\'s key.' },
    },
    required: ["track", "start_bar", "end_bar", "key"],
    additionalProperties: false,
  },
};

export function chartInNumbersTool(projectNow: ProjectNow): Tool {
  return {
    spec: CHART_IN_NUMBERS_SPEC,
    async run(input) {
      return requested(numbersTold(projectFrom(projectNow), requested(chartAsked(input))));
    },
  };
}

const WRITE_FROM_NUMBERS_SPEC: ToolSpec = {
  name: "write_from_numbers",
  strict: false,
  description:
    "Propose a Nashville number chart written onto a track in a key, as block chords voice-led from the chord before, one " +
    "bar per number or bracket from start_bar, each chord's root in the bass unless the chart names another; chords " +
    "already in those bars are replaced (NC leaves its bar without one), other notes stay. To change key, chart the " +
    "bars with chart_in_numbers and write the same chart in the new key. " + NUMBER_MARKS + " A diamond is written as " +
    "any chord is. Like write_notes it opens a proposal the user hears and accepts or rejects, joined to any proposal you " +
    "made while answering this message.",
  inputSchema: {
    type: "object",
    properties: {
      track: { type: "string", description: "The track the chords are written onto, named exactly as listed." },
      start_bar: { type: "integer", description: "The bar the chart's first number falls on, counted from 1." },
      chart: { type: "string", description: 'The chart in numbers, such as "1 6m 4 5" or "1 (4 5) ^1 b7".' },
      key: { type: "string", description: 'The key, such as C, Bb or F#m; "" for the project\'s key.' },
    },
    required: ["track", "start_bar", "chart", "key"],
    additionalProperties: false,
  },
};

export function writeFromNumbersTool(
  bridge: Pick<Bridge, "writeNotes">,
  projectNow: ProjectNow,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: WRITE_FROM_NUMBERS_SPEC,
    async run(input) {
      const { write, told } = requested(numbersWrite(projectFrom(projectNow), requested(fromNumbersAsked(input))));
      const result = await fromCore(bridge.writeNotes({ ...write, into: joinedProposal(proposals, false) }));
      onProposed(result.project);
      return `${result.summary}\n${told}`;
    },
  };
}

const PATTERNS_LISTED = PATTERN_IDS.map((id) => `${id} (${DRUM_PATTERNS[id].listedAs})`).join(", ");

const WRITE_PATTERN_SPEC: ToolSpec = {
  name: "write_pattern",
  strict: false,
  description:
    "Propose a genre's drum pattern on a drum kit's track, 4/4 only, programmed as a magazine lesson does it, accents and " +
    "swing included: " + PATTERNS_LISTED + ". It repeats from start_bar to end_bar, replacing the pads it plays there; other " +
    "pads stay. Like write_notes it opens a proposal the user hears and accepts or rejects, joined to any proposal you made " +
    "while answering this message.",
  inputSchema: {
    type: "object",
    properties: {
      track: { type: "string", description: "The drum kit's track, named exactly as listed." },
      start_bar: { type: "integer", description: "The first bar, from 1; 0 with end_bar 0 for the whole song." },
      end_bar: { type: "integer", description: "The last bar." },
      pattern: { type: "string", enum: [...PATTERN_IDS], description: "The pattern." },
    },
    required: ["track", "start_bar", "end_bar", "pattern"],
    additionalProperties: false,
  },
};

export function writePatternTool(
  bridge: Pick<Bridge, "writeNotes">,
  projectNow: ProjectNow,
  onProposed: (project: ProjectView) => void,
  proposals: Proposals = NO_PROPOSALS,
): Tool {
  return {
    spec: WRITE_PATTERN_SPEC,
    async run(input) {
      const { write, told } = requested(patternWrite(projectFrom(projectNow), requested(patternAsked(input))));
      const result = await fromCore(bridge.writeNotes({ ...write, into: joinedProposal(proposals, false) }));
      onProposed(result.project);
      return `${result.summary}\n${told}`;
    },
  };
}

export const TONE_OPERATIONS = ["start", "again", "swing_on", "swing_off"] as const;
export type ToneOperation = (typeof TONE_OPERATIONS)[number];
export type SetTheTone = (operation: ToneOperation) => Promise<string>;

export function toneOperationAsked(input: unknown): Checked<ToneOperation> {
  const operation = TONE_OPERATIONS.find((each) => each === (input as { operation?: unknown } | null)?.operation);
  return operation ? { request: operation } : { refusal: `operation must be one of ${TONE_OPERATIONS.map((each) => `"${each}"`).join(", ")}.` };
}

const SET_THE_TONE_SPEC: ToolSpec = {
  name: "set_the_tone",
  strict: false,
  description:
    "Set the Tone (File ▸ Set the Tone…): show The tone card, measured from 1 to 8 example songs. start: the user picks the " +
    "files in SAW's file panel while the call waits; the result says what was read, or says cancelled when none were picked " +
    "and nothing changed. again: show the card of the tone the project keeps. Only the user accepts or dismisses the card; " +
    "nothing changes before that. swing_on, swing_off: the switch for starting swing from the kept tone's swing or straight; one undo step.",
  inputSchema: {
    type: "object",
    properties: {
      operation: { type: "string", enum: [...TONE_OPERATIONS], description: "start: pick and measure new examples. again: show the kept tone's card. swing_on, swing_off: the switch." },
    },
    required: ["operation"],
    additionalProperties: false,
  },
};

export function setTheToneTool(setTheTone: SetTheTone): Tool {
  return {
    spec: SET_THE_TONE_SPEC,
    async run(input) {
      return setTheTone(requested(toneOperationAsked(input)));
    },
  };
}

const MARK_WORD_STRESS_SPEC: ToolSpec = {
  name: "mark_word_stress",
  strict: false,
  description:
    "The user's stress marks: how a word is said in this song, kept in the project, beating every dictionary. The user " +
    "clicks the marks over sung syllables after a check; Lyrics lists them. split types a word's syllables, used in " +
    "place of its notes; from_notes undoes it. way picks which dictionary way a word is said. Change any only when the " +
    "user says how a word is said, or that a missetting is meant (mark there); tell them. It changes no music.",
  inputSchema: {
    type: "object",
    properties: {
      action: {
        type: "string",
        enum: [...MARK_ACTIONS],
        description: "list; set or clear a mark; split, from_notes; way lists or picks ways.",
      },
      language: { type: "string", enum: [...LANGUAGES], description: "en English, es Spanish. Any with list." },
      word: { type: "string", description: 'One word, as written. "" with list.' },
      stresses: { type: "string", description: 'With set: a digit per syllable as sung, 1 strong, 2 a bit hard, 0 weak, such as "01". "" otherwise.' },
      syllables: { type: "string", description: 'With split: hyphenated, as "to-mor-row". "" otherwise.' },
      way: { type: "string", description: 'With way: "" lists ways, a number picks one, "0" forgets. "" otherwise.' },
      place: { type: "string", description: 'With set or clear: where the word starts, "bar 3 beat 1 on <track>", for there only; "" for the whole song.' },
    },
    required: ["action", "language", "word", "stresses", "syllables", "way", "place"],
    additionalProperties: false,
  },
};

type MarkBridge = Pick<Bridge, "setStressOverride" | "setSyllableSplit" | "setWordWay" | "setPlaceStress">;

type MarkSet = Exclude<MarkAsked, { action: "list" } | WayAsked>;

function markSet(bridge: MarkBridge, asked: MarkSet, project: ProjectView): Promise<ProjectView> {
  if (!("stresses" in asked)) return bridge.setSyllableSplit(asked.language, asked.word, asked.syllables);
  if (asked.place === WHOLE_SONG) return bridge.setStressOverride(asked.language, asked.word, asked.stresses);
  return bridge.setPlaceStress(requested(placeNamed(project, asked.place, asked.word)), asked.language, asked.word, asked.stresses);
}

async function wayOrWays(bridge: MarkBridge, asked: WayAsked, project: ProjectView, waysOf: WaysOf): Promise<{ told: string } | { set: Promise<ProjectView> }> {
  const chosen = chosenSounds(project.wordWays, asked.language, asked.word);
  const ways = waysOffered(asked.word, await waysOf(asked.word, asked.language), chosen);
  if (asked.way === null) return { told: waysTold(asked, ways, chosen) };
  return { set: bridge.setWordWay(asked.language, wayKeyToSave(project.wordWays, asked.language, asked.word), requested(wayChosen(asked, ways))) };
}

export function markWordStressTool(bridge: MarkBridge, projectNow: ProjectNow, onMarked: (project: ProjectView) => void, waysOf: WaysOf = bundledWays): Tool {
  return {
    spec: MARK_WORD_STRESS_SPEC,
    async run(input) {
      const now = projectFrom(projectNow);
      const asked = onTheEntryInForce(requested(markAsked(input)), now);
      if (asked.action === "list") {
        return markDoneTold(asked, now, placesListed(now));
      }
      const done = asked.action === "way" ? await wayOrWays(bridge, asked, now, waysOf) : { set: markSet(bridge, asked, now) };
      if ("told" in done) return done.told;
      const project = await fromCore(done.set);
      onMarked(project);
      return markDoneTold(asked, project, placesListed(project));
    },
  };
}

export interface ToolWiring {
  bridge: Pick<
    Bridge,
    | "readRegion"
    | "pluginControls"
    | "writeNotes"
    | "copyBars"
    | "copyNotes"
    | "transformNotes"
    | "putWordsOnNotes"
    | "setProject"
    | "changeTrack"
    | "changeClip"
    | "mixTrack"
    | "listSetAside"
    | "claudeBringsBack"
    | "claudeMayImport"
    | "pickVariationNamed"
    | "restartPluginNamed"
    | "checkMix"
    | "setLens"
    | "savedLenses"
    | "keepSavedLenses"
    | "startNewSavedLenses"
    | "setStressOverride"
    | "setSyllableSplit"
    | "setWordWay"
    | "setPlaceStress"
    | "toolRequest"
  >;
  scales: readonly ScaleInfo[];
  sounds: readonly SoundView[];
  proposals: Proposals;
  asked: () => readonly NoteRef[];
  gridTicks: () => number;
  onProposed: (project: ProjectView) => void;
  onApplied: (result: SettingsResult) => void;
  onMixed: (project: ProjectView) => void;
  onView: (change: ViewChange) => Promise<ViewChanged>;
  pickAudio: () => Promise<AudioPicked | null>;
  onSelected: (selection: Selected) => void;
  onBroughtBack: (from: number, project: ProjectView) => void;
  onPicked: (project: ProjectView) => void;
  onLyrics: (lyrics: Lyrics, by: WrittenBy) => void;
  lyricsKept: () => readonly LyricsCard[];
  onMakeLyricsCurrent: (card: number, lyrics: Lyrics) => void;
  onLineOffered: (offer: LineOffer) => void;
  askTheUser: AskTheUser;
  onChecklist: (checklist: Checklist) => void;
  lookAtWindow: () => Promise<Picture>;
  exportTrack: ExportTrack;
  onExported: (exported: TrackExported) => void;
  onFindings: OnFindings;
  stressSource: () => StressBatch;
  onStressChecked: (kept: KeptStressCheck) => void;
  projectNow: ProjectNow;
  onLensSet: (project: ProjectView) => void;
  onMarked: (project: ProjectView) => void;
  setTheTone: SetTheTone;
}

export type FromTheApp = Pick<ToolWiring, "pickAudio" | "exportTrack" | "onFindings" | "stressSource" | "onStressChecked" | "projectNow" | "setTheTone">;

export type ChatToolName = ToolName | "propose_lyrics" | "lyrics_list" | "offer_lines" | "ask_user" | "update_checklist" | "look_at_window" | "remember" | "export_track" | "restart_plugin" | "check_lyric_stress" | "check_voice_leading" | "voice_chords" | "suggest_substitutions" | "rewrite_chords" | "check_mix" | "chart_in_numbers" | "write_from_numbers" | "write_pattern" | "find_schemata" | "insert_schema" | "set_lens" | "save_lens" | "mark_word_stress" | "set_the_tone";

export type OfferedToolName = Exclude<ChatToolName, "remember">;

type Offered<Each> = { readonly [name in OfferedToolName]: Each };

export function claudeToolSpecs({ scales, sounds }: Pick<ToolWiring, "scales" | "sounds">): Offered<ToolSpec> {
  return {
    read_region: READ_REGION_SPEC,
    plugin_controls: PLUGIN_CONTROLS_SPEC,
    write_notes: WRITE_NOTES_SPEC,
    copy_bars: COPY_BARS_SPEC,
    transform_notes: TRANSFORM_NOTES_SPEC,
    put_words_on_notes: PUT_WORDS_ON_NOTES_SPEC,
    set_project: setProjectSpec(scales),
    change_track: changeTrackSpec(sounds),
    change_clip: CHANGE_CLIP_SPEC,
    mix_track: MIX_TRACK_SPEC,
    set_view: SET_VIEW_SPEC,
    set_notes_behind: SET_NOTES_BEHIND_SPEC,
    pick_variation: PICK_VARIATION_SPEC,
    propose_lyrics: PROPOSE_LYRICS_SPEC,
    lyrics_list: LYRICS_LIST_SPEC,
    offer_lines: OFFER_LINES_SPEC,
    ask_user: ASK_USER_SPEC,
    update_checklist: UPDATE_CHECKLIST_SPEC,
    look_at_window: LOOK_AT_WINDOW_SPEC,
    export_track: EXPORT_TRACK_SPEC,
    restart_plugin: RESTART_PLUGIN_SPEC,
    check_lyric_stress: CHECK_LYRIC_STRESS_SPEC,
    mark_word_stress: MARK_WORD_STRESS_SPEC,
    check_voice_leading: CHECK_VOICE_LEADING_SPEC,
    voice_chords: VOICE_CHORDS_SPEC,
    suggest_substitutions: SUGGEST_SUBSTITUTIONS_SPEC,
    rewrite_chords: REWRITE_CHORDS_SPEC,
    chart_in_numbers: CHART_IN_NUMBERS_SPEC,
    write_from_numbers: WRITE_FROM_NUMBERS_SPEC,
    write_pattern: WRITE_PATTERN_SPEC,
    find_schemata: FIND_SCHEMATA_SPEC,
    insert_schema: INSERT_SCHEMA_SPEC,
    check_mix: CHECK_MIX_SPEC,
    set_lens: SET_LENS_SPEC,
    save_lens: SAVE_LENS_SPEC,
    set_the_tone: SET_THE_TONE_SPEC,
    set_aside_proposals: SET_ASIDE_PROPOSALS_SPEC,
  };
}

function claudeToolRuns({
  bridge,
  scales,
  sounds,
  proposals,
  asked,
  gridTicks,
  onProposed,
  onApplied,
  onMixed,
  onView,
  pickAudio,
  onSelected,
  onBroughtBack,
  onPicked,
  onLyrics,
  lyricsKept,
  onMakeLyricsCurrent,
  onLineOffered,
  askTheUser,
  onChecklist,
  lookAtWindow,
  exportTrack,
  onExported,
  onFindings,
  stressSource,
  onStressChecked,
  projectNow,
  onLensSet,
  onMarked,
  setTheTone,
}: ToolWiring): Offered<Tool["run"]> {
  const reported = <Asked>(checker: string, run: CheckRun<Asked>) => checkReported(checker, run, projectNow, onFindings);
  return {
    read_region: readRegionTool(bridge).run,
    plugin_controls: pluginControlsTool(bridge).run,
    write_notes: writeNotesTool(bridge, onProposed, proposals).run,
    copy_bars: copyBarsTool(bridge, onProposed, proposals, { selected: asked, gridTicks }).run,
    transform_notes: transformNotesTool(bridge, onProposed, asked, proposals).run,
    put_words_on_notes: putWordsOnNotesTool(bridge, onProposed, asked).run,
    set_project: setProjectTool(bridge, onApplied, scales).run,
    change_track: changeTrackTool(bridge, onApplied, sounds).run,
    change_clip: changeClipTool(bridge, onApplied, pickAudio).run,
    mix_track: mixTrackTool(bridge, onMixed, onApplied).run,
    set_view: setViewTool(bridge, onView, onSelected).run,
    set_notes_behind: setNotesBehindTool(bridge, onView).run,
    pick_variation: pickVariationTool(bridge, onPicked).run,
    propose_lyrics: proposeLyricsTool(onLyrics).run,
    lyrics_list: lyricsListTool(lyricsKept, onMakeLyricsCurrent).run,
    offer_lines: offerLinesTool(lyricsKept, projectNow, stressSource, onLineOffered).run,
    ask_user: askUserTool(askTheUser).run,
    update_checklist: updateChecklistTool(onChecklist).run,
    look_at_window: lookAtWindowTool(lookAtWindow).run,
    export_track: exportTrackTool(exportTrack, onExported).run,
    restart_plugin: restartPluginTool(bridge).run,
    check_lyric_stress: checkLyricStressTool(reported(LYRIC_STRESS, lyricStressRun(stressSource, onStressChecked))).run,
    mark_word_stress: markWordStressTool(bridge, projectNow, onMarked).run,
    check_voice_leading: checkVoiceLeadingTool(reported(VOICE_LEADING, voiceLeadingRun)).run,
    voice_chords: voiceChordsTool(bridge, projectNow, onProposed, proposals).run,
    suggest_substitutions: suggestSubstitutionsTool(projectNow).run,
    rewrite_chords: rewriteChordsTool(bridge, projectNow, onProposed, proposals).run,
    chart_in_numbers: chartInNumbersTool(projectNow).run,
    write_from_numbers: writeFromNumbersTool(bridge, projectNow, onProposed, proposals).run,
    write_pattern: writePatternTool(bridge, projectNow, onProposed, proposals).run,
    find_schemata: findSchemataTool(reported(GALANT_SCHEMATA, schemataRun)).run,
    insert_schema: insertSchemaTool(bridge, projectNow, onProposed, proposals).run,
    check_mix: checkMixTool(bridge).run,
    set_lens: setLensTool(bridge, onLensSet).run,
    save_lens: saveLensTool(bridge, askTheUser).run,
    set_the_tone: setTheToneTool(setTheTone).run,
    set_aside_proposals: setAsideProposalsTool(bridge, onBroughtBack).run,
  };
}

export function claudeTools(wiring: ToolWiring): Tool[] {
  const specs = claudeToolSpecs(wiring);
  const runs = claudeToolRuns(wiring);
  return (Object.keys(specs) as OfferedToolName[]).map((name) => ({ spec: specs[name], run: runs[name] }));
}
