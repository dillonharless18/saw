import TOOL_TABLES from "../../crates/saw-core/src/tool_input/tools.json";
import type { BarsCopy, Bridge, Lyrics, LyricsSection, ClipChange, MixChange, NoteRef, NotesCopy, NotesTransform, NotesWrite, NoteTransform, NotesForWords, Selected, WordsPut, ProjectSettings, RecordInput, TrackChange } from "../bridge";
import type { Bars, ViewChange } from "../viewChange";
import { messageOf } from "../errors";
import { CURRENT_WORDS, WRITERS, type WrittenBy } from "./lyrics";

export type Checked<Request> = { readonly request: Request } | { readonly refusal: string };

export const isOneOf = <T extends string>(choices: readonly T[], value: unknown): value is T => choices.some((choice) => choice === value);

const refused = (refusal: string) => ({ refusal });

const INVALID_INPUT = "INVALID_INPUT: ";

export const invalidInput = (why: string) => ({ refusal: `${INVALID_INPUT}${why}` });

export const inPlainWords = (refusal: string) => (refusal.startsWith(INVALID_INPUT) ? refusal.slice(INVALID_INPUT.length) : refusal);

export async function fromCore<T>(call: Promise<T>): Promise<T> {
  try {
    return await call;
  } catch (error) {
    throw new Error(messageOf(error));
  }
}

export function requested<Request>(checked: Checked<Request>): Request {
  if ("refusal" in checked) throw new Error(checked.refusal);
  return checked.request;
}

export type Joining<Request> = Omit<Request, "into"> & { readonly extend: boolean };

export const SUMMARY_EXAMPLE = "A four-on-the-floor kick with off-beat hats, busier in bar 8.";

export const LEAVE_VOLUME = -1;
export const NO_SOUND = "none";
export const UNCHANGED = "unchanged";
export const SWITCH = ["on", "off", UNCHANGED] as const;

const fieldsOf = (input: unknown) => (input ?? {}) as Record<string, unknown>;

type Placeholder = number | string | readonly string[];

function fieldsInUse(input: unknown, unusedValues: Readonly<Record<string, Placeholder>>, switchFields: readonly string[]): Record<string, unknown> {
  const fields = { ...fieldsOf(input) };
  for (const [name, unused] of Object.entries(unusedValues)) {
    if (saysNotInUse(fields[name], unused)) fields[name] = null;
  }
  for (const name of switchFields) fields[name] = switchSays(fields[name]);
  return fields;
}

interface ToolTable {
  readonly fields: readonly string[];
  readonly operations?: readonly string[];
  readonly unused: Readonly<Record<string, Placeholder>>;
  readonly switches?: readonly string[];
  readonly each?: Readonly<Record<string, ToolTable>>;
}

const TABLES = TOOL_TABLES satisfies Record<string, ToolTable>;

export type ToolName = keyof typeof TABLES;

const tableOf = (tool: ToolName): ToolTable => TABLES[tool];

export const listedFields = (tool: ToolName): readonly string[] => tableOf(tool).fields;

export const listedOperations = (tool: ToolName): readonly string[] => tableOf(tool).operations ?? [];

export const listedFieldsOfEach = (tool: ToolName, list: string): readonly string[] => tableOf(tool).each?.[list]?.fields ?? [];

export function propertiesOfEach<Form>(tool: ToolName, list: string, forms: Readonly<Record<string, Form>>): Record<string, Form> {
  throwUnlessAsListed(`${tool}'s fields of each of ${list}`, listedFieldsOfEach(tool, list), Object.keys(forms));
  return Object.fromEntries(listedFieldsOfEach(tool, list).map((field) => [field, forms[field]]));
}

export function fieldsReadFor(tool: ToolName, input: unknown): Record<string, unknown> {
  const { unused, switches = [] } = tableOf(tool);
  return fieldsInUse(input, unused, switches);
}

export function eachReadFor(tool: ToolName, list: string, item: unknown): Record<string, unknown> {
  const table = tableOf(tool).each?.[list];
  return table ? fieldsInUse(item, table.unused, table.switches ?? []) : { ...fieldsOf(item) };
}

export function throwUnlessAsListed(what: string, listed: readonly string[], given: readonly string[]): void {
  const unlisted = given.filter((name) => !listed.includes(name));
  const missing = listed.filter((name) => !given.includes(name));
  if (unlisted.length > 0 || missing.length > 0) {
    throw new Error(`${what} are not as the core lists them: not listed ${JSON.stringify(unlisted)}, missing ${JSON.stringify(missing)}`);
  }
}

export function everyListedOperation<Table extends Readonly<Record<string, unknown>>>(whose: string, tool: ToolName, table: Table): Table {
  throwUnlessAsListed(`${whose} ${tool} operations`, listedOperations(tool), Object.keys(table));
  return table;
}

export function propertiesOf<Form>(tool: ToolName, forms: Readonly<Record<string, Form>>): Record<string, Form> {
  throwUnlessAsListed(`${tool}'s fields`, listedFields(tool), Object.keys(forms));
  return Object.fromEntries(listedFields(tool).map((field) => [field, forms[field]]));
}

export const saidOf = (input: unknown) => String(JSON.stringify(input));

const isText = (value: unknown): value is string => typeof value === "string";

const isBlank = (value: unknown) => isText(value) && value.trim() === "";

const sameList = (value: unknown, unused: readonly string[]) =>
  Array.isArray(value) && value.length === unused.length && value.every((each, at) => each === unused[at]);

const isThePlaceholder = (value: unknown, unused: Placeholder) => (Array.isArray(unused) ? sameList(value, unused) : value === unused);

const saysNotInUse = (value: unknown, unused: Placeholder) =>
  value === undefined || isThePlaceholder(value, unused) || (unused === "" && isBlank(value));

const SWITCH_SAYS: Readonly<Record<(typeof SWITCH)[number], boolean | null>> = { on: true, off: false, [UNCHANGED]: null };

const isSwitchWord = (value: unknown): value is (typeof SWITCH)[number] => isText(value) && Object.hasOwn(SWITCH_SAYS, value);

const switchSays = (word: unknown) => (isSwitchWord(word) ? SWITCH_SAYS[word] : (word ?? null));

const TICKS_PER_QUARTER = 960;

export const STEP_TICKS: Record<string, number> = {
  "1/4": TICKS_PER_QUARTER,
  "1/8": TICKS_PER_QUARTER / 2,
  "1/16": TICKS_PER_QUARTER / 4,
  "1/32": TICKS_PER_QUARTER / 8,
};

export const MIN_VELOCITY = 1;
export const MAX_VELOCITY = 127;

export const MAX_VELOCITY_CHANGE = MAX_VELOCITY - MIN_VELOCITY;

export const OPERATIONS = listedOperations("transform_notes");

export const MAX_STEPS = 32_000;

export const MAX_BARS = 999;

export const NO_KEY = "none";

export const TRACK_OPERATIONS = listedOperations("change_track");

export const MOST_GLIDE_MS = 1000;

export const CLIP_OPERATIONS = listedOperations("change_clip");

export const FULL_VOLUME = 100;

export interface Listed {
  readonly id: string;
  readonly name: string;
}

export const idsWithNames = (items: readonly Listed[]) => items.map((item) => `${item.id} (${item.name})`).join(", ");

export const RECORD_INPUTS: readonly RecordInput[] = ["keys", "voice"];

export const SET_ASIDE_OPERATIONS = listedOperations("set_aside_proposals");

export type SetAsideRequest = { readonly operation: "list" } | { readonly operation: "bring_back"; readonly proposal: number };

export interface VariationPick {
  readonly track: string;
  readonly variation: string;
}

export interface PluginControlsAsked {
  readonly track: string;
  readonly place: number;
  readonly words: string;
}

export type TransformAsked = (
  | { readonly target: "selection"; readonly transforms: readonly NoteTransform[] }
  | { readonly target: "bars"; readonly track: string; readonly startBar: number; readonly endBar: number; readonly pitches: string; readonly transforms: readonly NoteTransform[] }
) & { readonly extend: boolean; readonly summary: string };

export type WordsPutAsked = (
  | { readonly target: "selection"; readonly words: string }
  | { readonly target: "bars"; readonly track: string; readonly startBar: number; readonly endBar: number; readonly words: string }
) & { readonly summary: string };

export type ViewAsked = Pick<ViewChange, "track" | "gridTicks" | "bars" | "select" | "recordInput" | "keySnap" | "metronome" | "countIn" | "recordSnap" | "clipsShown" | "soundMenus" | "clickVolume" | "clickPitch" | "clickLength" | "panKnobs" | "behindSwitches" | "theme" | "colours" | "toolbarHidden" | "strip" | "trackListWidth" | "chatWidth" | "songMapHeight" | "layout" | "layoutAction">;

export type NotesBehindAsked = Pick<ViewChange, "behindAll" | "behindTrack" | "onOthers" | "othersHere">;

export const COPY_SOURCES = ["bars", "selection"] as const;

export type CopySource = (typeof COPY_SOURCES)[number];

export type CopyAsked = Joining<BarsCopy> & { readonly source: CopySource };

export interface ToolRequests {
  read_region: Bars;
  write_notes: Joining<NotesWrite>;
  copy_bars: CopyAsked;
  transform_notes: TransformAsked;
  put_words_on_notes: WordsPutAsked;
  set_project: ProjectSettings;
  change_track: TrackChange;
  change_clip: ClipChange;
  mix_track: MixChange;
  set_view: ViewAsked;
  set_notes_behind: NotesBehindAsked;
  set_aside_proposals: SetAsideRequest;
  pick_variation: VariationPick;
  plugin_controls: PluginControlsAsked;
}

export async function askedOf<Tool extends ToolName>(bridge: Pick<Bridge, "toolRequest">, tool: Tool, input: unknown): Promise<ToolRequests[Tool]> {
  return (await bridge.toolRequest(tool, fieldsReadFor(tool, input), saidOf(input))) as ToolRequests[Tool];
}

export function notesToTransform(asked: TransformAsked, selected: readonly NoteRef[], into: number | null): Checked<NotesTransform> {
  const transforms = [...asked.transforms];
  if (asked.target === "bars") {
    const { track, startBar, endBar, pitches, summary } = asked;
    return { request: { notes: null, track, startBar, endBar, pitches, transforms, into, summary } };
  }
  if (selected.length === 0) {
    return refused(
      'INVALID_INPUT: nothing is selected, so there is no selection to transform. Use target "bars" with a ' +
        "track and a range of bars.",
    );
  }
  return { request: { notes: [...selected], track: null, startBar: null, endBar: null, pitches: null, transforms, into, summary: asked.summary } };
}

export const NO_NOTES_FOR_WORDS = "Select the notes to sing, or show a track with notes in the piano roll.";

export function notesForWords(selected: Selected, shown: { name: string } | undefined, lengthBars: number): Checked<NotesForWords> {
  if ("notes" in selected && selected.notes.length > 0) return { request: { notes: [...selected.notes], track: null, startBar: null, endBar: null } };
  if (!shown || lengthBars < 1) return { refusal: NO_NOTES_FOR_WORDS };
  return { request: { notes: null, track: shown.name, startBar: 1, endBar: lengthBars } };
}

export function wordsToPut(asked: WordsPutAsked, selected: readonly NoteRef[]): Checked<WordsPut> {
  const { words, summary } = asked;
  if (asked.target === "bars") return { request: { notes: null, track: asked.track, startBar: asked.startBar, endBar: asked.endBar, words, summary } };
  if (selected.length === 0) {
    return refused('INVALID_INPUT: nothing is selected, so there are no selected notes to put words on. Use target "bars" with a track and a range of bars.');
  }
  return { request: { notes: [...selected], track: null, startBar: null, endBar: null, words, summary } };
}

const isListOfText = (value: unknown): value is string[] => Array.isArray(value) && value.every(isText);

function sectionAsked(value: unknown): LyricsSection | null {
  const { name, lines } = fieldsOf(value);
  return isText(name) && isListOfText(lines) ? { name, lines: [...lines] } : null;
}

const isSection = (section: LyricsSection | null): section is LyricsSection => section !== null;

const hasWords = (sections: readonly LyricsSection[]) => sections.some((section) => section.lines.some((line) => !isBlank(line)));

const lyricsRefused = (why: string) => refused(`INVALID_INPUT: ${why}`);

export function trackToExportAsked(input: unknown): Checked<string> {
  const { track } = fieldsOf(input);
  return typeof track === "string" && !isBlank(track) ? { request: track } : refused("INVALID_INPUT: track must name the track to export, exactly as listed.");
}

export function pluginsToRestartAsked(input: unknown): Checked<string> {
  const { track } = fieldsOf(input);
  return isText(track)
    ? { request: track }
    : refused('INVALID_INPUT: restart_plugin needs track: a track\'s or a bus\'s name, exactly as <project_context> lists it, or "" for the master.');
}

export function lyricsAsked(input: unknown): Checked<Lyrics> {
  const { title, sections } = fieldsOf(input);
  if (!isText(title)) return lyricsRefused("title must be text.");
  if (!Array.isArray(sections)) return lyricsRefused("sections must be a list of sections, each with a name and its lines.");
  const asked = sections.map(sectionAsked);
  const named = asked.filter(isSection);
  if (named.length < asked.length) return lyricsRefused("each section needs a name (text) and lines (a list of text).");
  if (!hasWords(named)) return lyricsRefused("the lyrics have no words: give at least one section with a line in it.");
  return { request: { title, sections: named } };
}

export interface LyricsProposed {
  lyrics: Lyrics;
  by: WrittenBy;
}

const isWriter = (value: unknown): value is WrittenBy => WRITERS.some((writer) => writer === value);

export function lyricsProposedAsked(input: unknown): Checked<LyricsProposed> {
  const { written_by } = fieldsOf(input);
  if (!isWriter(written_by)) return lyricsRefused('written_by must be "claude" for lyrics you wrote or "user" for the user\'s own words.');
  const lyrics = lyricsAsked(input);
  return "refusal" in lyrics ? lyrics : { request: { lyrics: lyrics.request, by: written_by } };
}

export function notesToCopy(asked: CopyAsked, selected: readonly NoteRef[], gridTicks: number): Checked<Omit<NotesCopy, "into">> {
  if (selected.length === 0) {
    return refused(
      'INVALID_INPUT: nothing is selected, so there is no selection to copy. Copy bars instead: source "bars" with the ' +
        "track and from_start_bar to from_end_bar.",
    );
  }
  const { track, toTrack, toStartBar, toBeat, times, variation, summary } = asked;
  return { request: { notes: [...selected], gridTicks, track, toTrack, toStartBar, toBeat, times, variation, summary } };
}

export const LYRICS_LIST_OPERATIONS = ["list", "read", "make_current"] as const;

export type LyricsListAsked = { operation: "list" } | { operation: "read" | "make_current"; card: number; version: number };

const isWholeFrom = (least: number) => (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= least;

const isCardNumber = isWholeFrom(1);

const isSavedVersion = isWholeFrom(0);

const isAnyVersion = isWholeFrom(CURRENT_WORDS);

const isOneCardOperation = (operation: unknown): operation is "read" | "make_current" => operation === "read" || operation === "make_current";

export function lyricsListAsked(input: unknown): Checked<LyricsListAsked> {
  const { operation, card, version } = fieldsOf(input);
  if (operation === "list") return { request: { operation } };
  if (!isOneCardOperation(operation)) return lyricsRefused('operation must be "list", "read" or "make_current".');
  if (!isCardNumber(card)) return lyricsRefused("card must be a lyrics card's number, as list gives it.");
  if (operation === "make_current" && !isSavedVersion(version))
    return lyricsRefused("version must be 0 for your original or a saved version's number: -1, the current words, is current already.");
  if (!isAnyVersion(version)) return lyricsRefused("version must be -1 for the user's current words, 0 for your original, or a saved version's number.");
  return { request: { operation, card, version } };
}
