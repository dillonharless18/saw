import { noteKey, noteKeys, type LiveNoteView, type NoteRef, type NoteView, type ProjectView, type RepeatView } from "../bridge";
import { gapsBetween } from "./clipBlocks";
import { edgeTick, type ClipEdge } from "./clipRoom";
import { dragPreview, heldAt, landed, MAX_VELOCITY, NEW_NOTE_VELOCITY, type Drag, type DragDeltas } from "./editing";
import { keyBand, noteRect, pitchToY, rowHeight, tickSpan, tickToX, type NoteLike, type Rect, type RollRow, type RowMark, type Rows, type TickRange, type Viewport } from "./geometry";
import { sharingASpot, withoutWordsWhere, type WordSpot } from "./oneWordPerSpot";
import { outsideTheProposal, showingPart } from "./proposalFrame";
import { laidOn, nothingPainted, paintedUnder } from "./paintedRows";
import { snapDown, snapUp } from "./snap";
import { insideOf, outsideOf } from "./stretchCuts";

export type Colour =
  | "surface"
  | "keyWhite"
  | "keyBlack"
  | "gridLine"
  | "gridBarLine"
  | "text"
  | "textMuted"
  | "keyboardWhite"
  | "keyboardBlack"
  | "note"
  | "noteSelected"
  | "noteGhost"
  | "noteBehind"
  | "noteProposed"
  | "lyricDark"
  | "lyricLight"
  | "checkMark"
  | "playhead"
  | "cycleRegion"
  | "cycleRegionOff"
  | "clipGap"
  | "clipEdgeHeld"
  | "outsideProposal"
  | "scaleMarker"
  | "scaleRootLine";

export type Colours = Record<Colour, string>;

export interface Fill {
  colour: Colour;
  rect: Rect;
}

export type ShadedFill = Fill & { alpha: number };

export type RowFill = Fill | ShadedFill;

export interface Label {
  text: string;
  font: string;
  colour: Colour;
  x: number;
  y: number;
}

export interface RowPaint {
  fills: RowFill[];
  label: Label | null;
}

export interface CellColumn {
  alpha: number;
  rects: Rect[];
}

export interface GridLine {
  x: number;
  colour: Colour;
  alpha: number;
}

export interface ShadedRect {
  alpha: number;
  rect: Rect;
}

export interface Layer {
  colour: Colour;
  alpha: number;
}

export interface Stretch {
  from: number;
  to: number;
  over: Layer[];
}

export interface LyricPaint {
  text: string;
  font: string;
  readableOver: Stretch[];
  x: number;
  y: number;
  within: Rect;
}

export interface NotePaint {
  ghost: Rect | null;
  body: (ShadedRect & { colour: Colour }) | null;
  removalRing: Rect | null;
  lyric: LyricPaint | null;
}

export interface AddedPaint {
  fill: ShadedRect | null;
  outline: Rect;
  lyric: LyricPaint | null;
}

export interface BoxPaint {
  fill: Rect;
  outline: Rect;
}

export interface RollPicture {
  clearArea: Rect;
  rows: RowPaint[];
  gutter: number;
  gridArea: Rect;
  gaps: Fill[];
  cycle: Fill;
  cells: CellColumn[] | null;
  lines: GridLine[];
  behind: Rect[];
  repeats: ShadedRect[];
  notes: NotePaint[];
  marks: Rect[];
  live: ShadedRect[];
  wordsOverLive: LyricPaint[];
  added: AddedPaint[];
  box: BoxPaint | null;
  drawn: ShadedRect | null;
  heldEdge: Fill | null;
  outside: Fill[];
  playheadX: number;
}

export interface RollScene {
  project: ProjectView;
  behind: readonly NoteView[];
  marked: readonly NoteRef[];
  live: readonly LiveNoteView[];
  vp: Viewport;
  playheadTick: number;
  selection: readonly NoteRef[];
  drag: Drag | null;
  grid: number;
  cycle: TickRange;
  rows: readonly RollRow[];
  gutter: number;
}

const SCALE_MARKER_WIDTH = 4;
const ROOT_MARKER_WIDTH = 10;
const ROOT_LINE = 2;
const MIN_GRID_LINE_GAP = 8;
const MIN_CELL_WIDTH = 5;
const PAD_LABEL_X = 6;
const KEYBOARD_WIDTH = 12;
const BLACK_KEY_WIDTH = 8;
const KEYBOARD_LABEL_X = KEYBOARD_WIDTH + 4;
const WHITE_KEYS_WITH_A_WHITE_KEY_BELOW = new Set([0, 5]);
const WEAK_BEAT_CELL_ALPHA = 0.55;
export const BEAT_LINE_ALPHA = 0.6;
const ROW_SEAM_ALPHA = BEAT_LINE_ALPHA;
const SILENT_NOTE_ALPHA = 0.55;
const NOTE_ALPHA_GAINED_AT_FULL_VELOCITY = 0.45;
const SILENT_PROPOSED_ALPHA = 0.45;
const PROPOSED_ALPHA_GAINED_AT_FULL_VELOCITY = 0.35;
const REPEAT_ALPHA_OF_A_NOTES = 0.3;
const LIVE_ALPHA_OF_A_NOTES = 0.45;
const HELD_EDGE_WIDTH = 2;

const KEY_FILL: Record<RollRow["band"], Colour> = { white: "keyWhite", black: "keyBlack", pad: "keyWhite" };
export const CELL_FILL: Colour = "keyBlack";
const GUTTER_FILL: Record<RollRow["band"], Colour> = { white: "surface", black: "keyBlack", pad: "surface" };
const LABEL_FONT: Record<RollRow["band"], string> = { white: "10px system-ui", black: "10px system-ui", pad: "11px system-ui" };
const LABEL_X: Record<RollRow["band"], number> = { white: KEYBOARD_LABEL_X, black: KEYBOARD_LABEL_X, pad: PAD_LABEL_X };
const MARKER_WIDTH: Record<RowMark, number | null> = { root: ROOT_MARKER_WIDTH, scale: SCALE_MARKER_WIDTH, none: null };

export function noteFill(r: Rect): Rect {
  return { x: r.x + 0.5, y: r.y + 1, width: Math.max(r.width - 1, 1), height: r.height - 2 };
}

export function behindOutline(r: Rect): Rect {
  return { x: r.x + 1, y: r.y + 1.5, width: Math.max(r.width - 2, 1), height: Math.max(r.height - 3, 1) };
}

export const REMOVAL_RING_LINE = 1;

const aroundTheOutside = (r: Rect, line: number): Rect => ({ x: r.x - line / 2, y: r.y - line / 2, width: r.width + line, height: r.height + line });

export function removalRing(r: Rect): Rect {
  return aroundTheOutside(noteFill(r), REMOVAL_RING_LINE);
}

export function markRing(r: Rect): Rect {
  return { x: r.x - 1.5, y: r.y - 0.5, width: r.width + 2, height: r.height + 1 };
}

export function marksOf(notes: readonly NoteView[], marked: readonly NoteRef[], vp: Viewport): Rect[] {
  const keys = noteKeys(marked);
  return notes.filter((note) => keys.has(noteKey(note))).map((note) => markRing(noteRect(note, vp)));
}

export function addedOutline(r: Rect): Rect {
  const fillWidth = Math.max(r.width - 1, 1);
  return { x: r.x + 1, y: r.y + 1.5, width: Math.max(fillWidth - 1, 1), height: r.height - 3 };
}

function keyboardFills(pitch: number, band: RollRow["band"], y: number, height: number): Fill[] {
  if (band === "pad") return [];
  const fills: Fill[] = [{ colour: "keyboardWhite", rect: { x: 0, y, width: KEYBOARD_WIDTH, height } }];
  if (band === "black") fills.push({ colour: "keyboardBlack", rect: { x: 0, y, width: BLACK_KEY_WIDTH, height } });
  if (WHITE_KEYS_WITH_A_WHITE_KEY_BELOW.has(pitch % 12)) {
    fills.push({ colour: "keyboardBlack", rect: { x: 0, y: y + height - 1, width: KEYBOARD_WIDTH, height: 1 } });
  }
  return fills;
}

function seamFills(pitch: number, band: RollRow["band"], y: number, width: number): ShadedFill[] {
  if (band === "pad" || !WHITE_KEYS_WITH_A_WHITE_KEY_BELOW.has(pitch % 12)) return [];
  return [{ colour: "gridBarLine", alpha: ROW_SEAM_ALPHA, rect: { x: KEYBOARD_WIDTH, y, width: width - KEYBOARD_WIDTH, height: 1 } }];
}

function markFills(mark: RowMark, gridRow: Rect): Fill[] {
  const { x: gutter, y, width, height } = gridRow;
  const markerWidth = MARKER_WIDTH[mark];
  const fills: Fill[] = [];
  if (markerWidth !== null) {
    fills.push({ colour: "scaleMarker", rect: { x: gutter - markerWidth, y: y + 1, width: markerWidth, height: Math.max(height - 2, 1) } });
  }
  if (mark === "root") fills.push({ colour: "scaleRootLine", rect: { x: gutter, y: y + height - ROOT_LINE, width, height: ROOT_LINE } });
  return fills;
}

export function rowPaint({ pitch, label, band, mark, hovered }: RollRow, vp: Viewport, gutter: number): RowPaint {
  const height = rowHeight(vp);
  const y = pitchToY(pitch, vp);
  const fills: RowFill[] = [
    { colour: KEY_FILL[band], rect: { x: gutter, y, width: vp.width, height } },
    { colour: GUTTER_FILL[band], rect: { x: 0, y, width: gutter, height } },
  ];
  if (band === "pad") fills.push({ colour: "gridBarLine", rect: { x: 0, y: y + height - 1, width: gutter + vp.width, height: 1 } });
  fills.push(...keyboardFills(pitch, band, y, height), ...seamFills(pitch, band, y + height - 1, gutter + vp.width), ...markFills(mark, { x: gutter, y, width: vp.width, height }));
  if (label === null) return { fills, label: null };
  const colour = hovered ? "text" : "textMuted";
  return { fills, label: { text: label, font: LABEL_FONT[band], colour, x: LABEL_X[band], y: y + height / 2 } };
}

export function stepWidth(vp: Viewport, grid: number): number {
  return tickToX(vp.startTick + grid, vp);
}

export function showsCells(vp: Viewport, grid: number): boolean {
  return vp.rows.kind === "pads" && stepWidth(vp, grid) >= MIN_CELL_WIDTH;
}

export function onStrongBeat(tick: number, ticksPerBeat: number): boolean {
  return Math.floor(tick / ticksPerBeat) % 2 === 0;
}

export function stepCells(
  meter: Pick<ProjectView, "lengthTicks" | "ticksPerBeat">,
  vp: Viewport,
  grid: number,
  rows: readonly RollRow[],
): CellColumn[] | null {
  if (!showsCells(vp, grid)) return null;
  const width = stepWidth(vp, grid);
  const height = rowHeight(vp);
  const end = Math.min(vp.endTick, meter.lengthTicks);
  const columns: CellColumn[] = [];
  for (let step = snapDown(vp.startTick, grid); step < end; step += grid) {
    const x = tickToX(step, vp);
    columns.push({
      alpha: onStrongBeat(step, meter.ticksPerBeat) ? 1 : WEAK_BEAT_CELL_ALPHA,
      rects: rows.map(({ pitch }) => ({ x: x + 1.5, y: pitchToY(pitch, vp) + 2, width: width - 3, height: height - 5 })),
    });
  }
  return columns;
}

const linesFit = (vp: Viewport, step: number) => stepWidth(vp, step) >= MIN_GRID_LINE_GAP;

function barsThatFit(ticksPerBar: number, vp: Viewport): number {
  let step = ticksPerBar;
  while (!linesFit(vp, step) && step < vp.endTick - vp.startTick) step *= 2;
  return step;
}

export function gridLineStep(meter: Pick<ProjectView, "ticksPerBeat" | "ticksPerBar">, vp: Viewport, grid: number, cells: boolean): number {
  if (cells || (grid < meter.ticksPerBeat && linesFit(vp, grid))) return grid;
  if (linesFit(vp, meter.ticksPerBeat)) return meter.ticksPerBeat;
  return barsThatFit(meter.ticksPerBar, vp);
}

export function gridLines(meter: Pick<ProjectView, "ticksPerBeat" | "ticksPerBar">, vp: Viewport, grid: number, cells: boolean): GridLine[] {
  const step = gridLineStep(meter, vp, grid, cells);
  const lines: GridLine[] = [];
  for (let tick = snapUp(vp.startTick, step); tick <= vp.endTick; tick += step) {
    const onBar = tick % meter.ticksPerBar === 0;
    const onBeat = tick % meter.ticksPerBeat === 0;
    lines.push({
      x: Math.round(tickToX(tick, vp)) + 0.5,
      colour: onBeat ? "gridBarLine" : "gridLine",
      alpha: onBar || !onBeat ? 1 : BEAT_LINE_ALPHA,
    });
  }
  return lines;
}

export const velocityAlpha = (velocity: number) => SILENT_NOTE_ALPHA + NOTE_ALPHA_GAINED_AT_FULL_VELOCITY * (velocity / MAX_VELOCITY);
export const proposedVelocityAlpha = (velocity: number) =>
  SILENT_PROPOSED_ALPHA + PROPOSED_ALPHA_GAINED_AT_FULL_VELOCITY * (velocity / MAX_VELOCITY);

export interface Veil {
  colour: Colour;
  over: TickRange;
}

export interface CellsShown {
  grid: number;
  ticksPerBeat: number;
}

export interface RollGround {
  veil: Veil | null;
  cells: CellsShown | null;
  gaps: readonly TickRange[];
}

export interface NoteState extends RollGround {
  selected: ReadonlySet<string>;
  removed: ReadonlySet<string>;
  dragged: ReadonlySet<string>;
  hearingProposal: boolean;
  preview: DragDeltas;
}

export const previewMovesNotes = (preview: DragDeltas) => Boolean(preview.move || preview.resize);

const filledAt = (note: NoteLike, vp: Viewport) => noteFill(noteRect(note, vp));

const isLeftBehind = (key: string, state: NoteState) => state.dragged.has(key) && previewMovesNotes(state.preview);

const onlyItsGhost = (note: NoteLike, vp: Viewport): NotePaint => ({ ghost: filledAt(note, vp), body: null, removalRing: null, lyric: null });

export const LARGEST_LYRIC_PX = 12;
export const SMALLEST_LYRIC_PX = 9;
const LYRIC_INSET = 3;

const solid = (colour: Colour): Layer => ({ colour, alpha: 1 });
const rowBand = (pitch: number, rows: Rows): RollRow["band"] => (rows.kind === "pads" ? "pad" : keyBand(pitch));
const within = (tick: number, { startTick, endTick }: TickRange) => tick >= startTick && tick < endTick;
const cellAlpha = (tick: number, ticksPerBeat: number) => (onStrongBeat(tick, ticksPerBeat) ? 1 : WEAK_BEAT_CELL_ALPHA);
function cellSteps(from: number, to: number, { grid }: CellsShown): number[] {
  const steps: number[] = [];
  for (let step = snapDown(from, grid) + grid; step < to; step += grid) steps.push(step);
  return steps;
}

export interface Patch {
  over: TickRange;
  layer: Layer;
}

function ticksWhereTheGroundChanges(note: NoteLike, { veil, cells, gaps }: RollGround, patches: readonly Patch[]): number[] {
  const end = note.startTick + note.durationTicks;
  const edges = [
    ...(veil ? [veil.over.startTick, veil.over.endTick] : []),
    ...[...gaps, ...patches.map(({ over }) => over)].flatMap((range) => [range.startTick, range.endTick]),
    ...(cells ? cellSteps(note.startTick, end, cells) : []),
  ];
  return [...new Set([note.startTick, ...edges.filter((tick) => tick > note.startTick && tick < end)])].sort((a, b) => a - b);
}

function groundAt(tick: number, row: Layer, { veil, cells, gaps }: RollGround, patches: readonly Patch[]): Layer[] {
  return [
    row,
    ...(gaps.some((gap) => within(tick, gap)) ? [solid("clipGap")] : []),
    ...(veil && within(tick, veil.over) ? [solid(veil.colour)] : []),
    ...(cells ? [{ colour: CELL_FILL, alpha: cellAlpha(snapDown(tick, cells.grid), cells.ticksPerBeat) }] : []),
    ...patches.filter(({ over }) => within(tick, over)).map(({ layer }) => layer),
  ];
}

const sameGround = (one: readonly Layer[], other: readonly Layer[]) => JSON.stringify(one) === JSON.stringify(other);

function joinedWhereAlike(stretches: readonly Stretch[]): Stretch[] {
  return stretches.reduce<Stretch[]>((joined, next) => {
    const last = joined.at(-1);
    return last && sameGround(last.over, next.over) ? [...joined.slice(0, -1), { ...last, to: next.to }] : [...joined, next];
  }, []);
}

export function stretchesUnder(note: NoteLike, ground: RollGround, vp: Viewport, patches: readonly Patch[] = []): Stretch[] {
  const row = solid(KEY_FILL[rowBand(note.pitch, vp.rows)]);
  const ticks = ticksWhereTheGroundChanges(note, ground, patches);
  const ends = [...ticks.slice(1), note.startTick + note.durationTicks];
  return joinedWhereAlike(ticks.map((tick, place) => ({ from: tickToX(tick, vp), to: tickToX(ends[place], vp), over: groundAt(tick, row, ground, patches) })));
}

const withOnTop = (stretches: readonly Stretch[], top: readonly Layer[]): Stretch[] => stretches.map((stretch) => ({ ...stretch, over: [...stretch.over, ...top] }));

export function lyricPaint(lyric: string, body: Rect, readableOver: Stretch[]): LyricPaint | null {
  const px = Math.min(LARGEST_LYRIC_PX, Math.floor(body.height));
  if (lyric === "" || px < SMALLEST_LYRIC_PX || body.width <= 2 * LYRIC_INSET) return null;
  return { text: lyric, font: `${px}px system-ui`, readableOver, x: body.x + LYRIC_INSET, y: body.y + body.height / 2, within: body };
}

const bodyColour = (key: string, state: NoteState): Colour => (state.selected.has(key) ? "noteSelected" : "note");

interface NoteDrawn {
  ghost: NoteLike | null;
  body: { at: NoteLike; layer: Layer } | null;
  removed: boolean;
}

function noteDrawn(note: NoteView, state: NoteState, rows: Rows): NoteDrawn {
  const key = noteKey(note);
  const removed = state.removed.has(key);
  if (state.hearingProposal && removed) return { ghost: note, body: null, removed };
  const leftBehind = isLeftBehind(key, state);
  return {
    ghost: leftBehind ? note : null,
    body: { at: leftBehind ? landed(note, state.preview, rows) : note, layer: { colour: bodyColour(key, state), alpha: velocityAlpha(note.velocity) } },
    removed,
  };
}

export type RowPatch = Patch & { pitch: number };

const rangeOf = (note: NoteLike): TickRange => ({ startTick: note.startTick, endTick: note.startTick + note.durationTicks });

const lyingOver = (note: NoteLike, layer: Layer): RowPatch => ({ pitch: note.pitch, over: rangeOf(note), layer });

const ghostLeft = (ghost: NoteLike | null): RowPatch[] => (ghost ? [lyingOver(ghost, solid("noteGhost"))] : []);

const leftOnTheRoll = ({ ghost, body }: NoteDrawn): RowPatch[] => [...ghostLeft(ghost), ...(body ? [lyingOver(body.at, body.layer)] : [])];

const onItsRow = (note: NoteLike, under: readonly RowPatch[]): Patch[] =>
  under.filter(({ pitch, over }) => pitch === note.pitch && over.startTick < note.startTick + note.durationTicks && over.endTick > note.startTick);

export function notePaint(note: NoteView, state: NoteState, vp: Viewport): NotePaint {
  const drawn = noteDrawn(note, state, vp.rows);
  return paintOf(note, drawn, state, vp, () => []);
}

export interface NotesPainted {
  paints: NotePaint[];
  left: RowPatch[];
  drawnAt: (NoteLike | null)[];
  laidBy: RowPatch[][];
}

export function notesPaint(notes: readonly NoteView[], state: NoteState, vp: Viewport, under: readonly RowPatch[] = []): NotesPainted {
  const painted = nothingPainted<RowPatch>();
  laidOn(painted, under);
  const drawn = notes.map((note) => noteDrawn(note, state, vp.rows));
  const paints = notes.map((note, place) => {
    const paint = paintOf(note, drawn[place], state, vp, (at) => paintedUnder(painted, at.pitch, rangeOf(at)));
    laidOn(painted, leftOnTheRoll(drawn[place]));
    return paint;
  });
  const laidBy = drawn.map(leftOnTheRoll);
  return { paints, left: [...under, ...laidBy.flat()], drawnAt: drawn.map(({ body }) => body?.at ?? null), laidBy };
}

const underItsBody = (at: NoteLike, ghost: NoteLike | null, paintedUnderIt: (at: NoteLike) => Patch[]): Patch[] => [...paintedUnderIt(at), ...onItsRow(at, ghostLeft(ghost))];

function paintOf(note: NoteView, { ghost, body, removed }: NoteDrawn, ground: RollGround, vp: Viewport, paintedUnderIt: (at: NoteLike) => Patch[]): NotePaint {
  if (!body) return onlyItsGhost(note, vp);
  const r = noteRect(body.at, vp);
  const fill = { ...body.layer, rect: noteFill(r) };
  return {
    ghost: ghost && filledAt(ghost, vp),
    body: fill,
    removalRing: removed ? removalRing(r) : null,
    lyric: note.lyric === "" ? null : lyricPaint(note.lyric, fill.rect, withOnTop(stretchesUnder(body.at, ground, vp, underItsBody(body.at, ghost, paintedUnderIt)), [body.layer])),
  };
}

export type ProposalGround = RollGround & { hearingProposal: boolean; under: readonly RowPatch[] };

type AddedNote = NoteLike & { velocity: number; lyric: string };

const proposedFill = (alpha: number): Layer => ({ colour: "noteProposed", alpha });

export function addedPaint(note: AddedNote, ground: ProposalGround, vp: Viewport): AddedPaint {
  const r = noteRect(note, vp);
  const fill = ground.hearingProposal ? { alpha: proposedVelocityAlpha(note.velocity), rect: noteFill(r) } : null;
  return {
    fill,
    outline: addedOutline(r),
    lyric: lyricPaint(note.lyric, noteFill(r), withOnTop(stretchesUnder(note, ground, vp, onItsRow(note, ground.under)), fill ? [proposedFill(fill.alpha)] : [])),
  };
}

export function addedPaints(added: readonly AddedNote[], ground: ProposalGround, vp: Viewport): AddedPaint[] {
  const painted = nothingPainted<RowPatch>();
  laidOn(painted, ground.under);
  return added.map((note) => {
    const paint = addedPaint(note, { ...ground, under: paintedUnder(painted, note.pitch, rangeOf(note)) }, vp);
    if (paint.fill) laidOn(painted, [lyingOver(note, proposedFill(paint.fill.alpha))]);
    return paint;
  });
}

const repeatAlpha = (velocity: number) => velocityAlpha(velocity) * REPEAT_ALPHA_OF_A_NOTES;

const liveAlpha = (velocity: number) => velocityAlpha(velocity) * LIVE_ALPHA_OF_A_NOTES;

export const repeatPatch = (repeat: RepeatView): RowPatch => lyingOver(repeat, { colour: "note", alpha: repeatAlpha(repeat.velocity) });

export const livePatch = (note: LiveNoteView): RowPatch => lyingOver(note, { colour: "note", alpha: liveAlpha(note.velocity) });

export const repeatPaint = (repeat: RepeatView, vp: Viewport): ShadedRect => ({
  alpha: repeatAlpha(repeat.velocity),
  rect: noteFill(noteRect(repeat, vp)),
});

const spotOf = (at: NoteLike | null, lyric: LyricPaint | null): WordSpot => (at && lyric ? { pitch: at.pitch, over: rangeOf(at) } : null);

function oneWordEachSpot(notes: NotesPainted, added: AddedPaint[], addedNotes: readonly NoteLike[], hearingProposal: boolean): { notes: NotesPainted; added: AddedPaint[] } {
  const noteSpots = notes.paints.map(({ lyric }, place) => spotOf(notes.drawnAt[place], lyric));
  const addedSpots = added.map(({ lyric }, place) => spotOf(addedNotes[place], lyric));
  if (hearingProposal) return { notes: { ...notes, paints: withoutWordsWhere(notes.paints, sharingASpot(noteSpots, addedSpots)) }, added };
  return { notes, added: withoutWordsWhere(added, sharingASpot(addedSpots, noteSpots)) };
}

export interface LiftedOverLive {
  paint: NotePaint;
  overLive: LyricPaint | null;
}

export interface AroundAWord {
  ground: RollGround;
  vp: Viewport;
  painted: readonly RowPatch[];
  paintedLater: readonly RowPatch[];
  live: readonly RowPatch[];
}

const spansOf = (patches: readonly Patch[], vp: Viewport) => patches.map(({ over }) => ({ from: tickToX(over.startTick, vp), to: tickToX(over.endTick, vp) }));

export function liftedOverLive(paint: NotePaint, at: NoteLike | null, { ground, vp, painted, paintedLater, live }: AroundAWord): LiftedOverLive {
  const liveOnItsRow = at ? onItsRow(at, live) : [];
  if (!at || !paint.lyric || liveOnItsRow.length === 0) return { paint, overLive: null };
  const underEverything = stretchesUnder(at, ground, vp, [...onItsRow(at, painted), ...liveOnItsRow]);
  const lifted = outsideOf(insideOf(underEverything, spansOf(liveOnItsRow, vp)), spansOf(onItsRow(at, paintedLater), vp));
  if (lifted.length === 0) return { paint, overLive: null };
  return {
    paint: { ...paint, lyric: { ...paint.lyric, readableOver: outsideOf(paint.lyric.readableOver, lifted) } },
    overLive: { ...paint.lyric, readableOver: lifted },
  };
}

export function wordsOverLive(notes: NotesPainted, ground: RollGround, vp: Viewport, live: readonly RowPatch[]): { paints: NotePaint[]; overLive: LyricPaint[] } {
  const painted = nothingPainted<RowPatch>();
  laidOn(painted, notes.left);
  const later = nothingPainted<RowPatch>();
  const lifted: LiftedOverLive[] = [];
  for (let place = notes.paints.length - 1; place >= 0; place--) {
    const at = notes.drawnAt[place];
    const onIt = (index: typeof painted) => (at ? paintedUnder(index, at.pitch, rangeOf(at)) : []);
    lifted[place] = liftedOverLive(notes.paints[place], at, { ground, vp, painted: onIt(painted), paintedLater: onIt(later), live });
    laidOn(later, notes.laidBy[place]);
  }
  return { paints: lifted.map(({ paint }) => paint), overLive: lifted.flatMap(({ overLive }) => (overLive ? [overLive] : [])) };
}

export const livePaint = (note: LiveNoteView, vp: Viewport): ShadedRect => ({
  alpha: liveAlpha(note.velocity),
  rect: filledAt(note, vp),
});

const repeatsOnTheShownTrack = (project: ProjectView) => project.repeats.filter((repeat) => repeat.trackId === project.trackId);

export function boxPaint(drag: Drag | null): BoxPaint | null {
  if (drag?.kind !== "box") return null;
  const x = Math.min(drag.origin.x, drag.current.x);
  const y = Math.min(drag.origin.y, drag.current.y);
  const width = Math.abs(drag.current.x - drag.origin.x);
  const height = Math.abs(drag.current.y - drag.origin.y);
  return { fill: { x, y, width, height }, outline: { x: x + 0.5, y: y + 0.5, width, height } };
}

export function drawnPaint(preview: DragDeltas, vp: Viewport): ShadedRect | null {
  return preview.draw ? { alpha: velocityAlpha(NEW_NOTE_VELOCITY), rect: filledAt(preview.draw, vp) } : null;
}

const fullHeightFill = (colour: Colour, range: TickRange, vp: Viewport): Fill => {
  const { x, width } = tickSpan(range, vp);
  return { colour, rect: { x, y: 0, width, height: vp.height } };
};

export const cycleVeil = (cycle: TickRange, cycleOn: boolean): Veil => ({ colour: cycleOn ? "cycleRegion" : "cycleRegionOff", over: cycle });

export function cycleFill(cycle: TickRange, cycleOn: boolean, vp: Viewport): Fill {
  const { colour, over } = cycleVeil(cycle, cycleOn);
  return fullHeightFill(colour, over, vp);
}

export function gapFills(gaps: readonly TickRange[], vp: Viewport): Fill[] {
  return gaps.map((gap) => fullHeightFill("clipGap", gap, vp));
}

const shownClips = (project: ProjectView) => project.tracks.find((track) => track.id === project.trackId)?.clips;

function gapsOnTheShownTrack(project: ProjectView): TickRange[] {
  const clips = shownClips(project);
  return clips ? gapsBetween(clips, project.lengthTicks) : [];
}

export function outsideFills(outside: readonly TickRange[], vp: Viewport): Fill[] {
  return outside.map((range) => fullHeightFill("outsideProposal", range, vp));
}

export function heldEdgeFill(edge: ClipEdge | null, vp: Viewport): Fill | null {
  if (!edge) return null;
  const x = Math.round(tickToX(edgeTick(edge), vp)) - HELD_EDGE_WIDTH / 2;
  return { colour: "clipEdgeHeld", rect: { x, y: 0, width: HELD_EDGE_WIDTH, height: vp.height } };
}

export function rollPicture(scene: RollScene): RollPicture {
  const { project, vp, drag, grid, gutter } = scene;
  const cells = stepCells(project, vp, grid, scene.rows);
  const proposal = project.proposal;
  const hearingProposal = proposal?.hearing === "proposal";
  const proposed = showingPart(proposal);
  const gaps = gapsOnTheShownTrack(project);
  const state: NoteState = {
    selected: noteKeys(scene.selection),
    removed: noteKeys(proposed?.removed ?? []),
    dragged: noteKeys(drag?.notes ?? []),
    hearingProposal,
    preview: drag ? dragPreview(drag, project, vp, grid) : {},
    veil: cycleVeil(scene.cycle, project.cycleOn),
    cells: cells === null ? null : { grid, ticksPerBeat: project.ticksPerBeat },
    gaps,
  };
  const repeats = repeatsOnTheShownTrack(project);
  const live = scene.live.map(livePatch);
  const painted = notesPaint(project.notes, state, vp, repeats.map(repeatPatch));
  const addedNotes = proposed?.added ?? [];
  const words = oneWordEachSpot(painted, addedPaints(addedNotes, { ...state, under: [...painted.left, ...live] }, vp), addedNotes, hearingProposal);
  const notes = wordsOverLive(words.notes, state, vp, live);
  return {
    clearArea: { x: 0, y: 0, width: vp.width + gutter, height: vp.height },
    rows: scene.rows.map((row) => rowPaint(row, vp, gutter)),
    gutter,
    gridArea: { x: 0, y: 0, width: vp.width, height: vp.height },
    gaps: gapFills(gaps, vp),
    cycle: cycleFill(scene.cycle, project.cycleOn, vp),
    cells,
    lines: gridLines(project, vp, grid, cells !== null),
    behind: scene.behind.map((note) => behindOutline(noteRect(note, vp))),
    repeats: repeats.map((repeat) => repeatPaint(repeat, vp)),
    notes: notes.paints,
    marks: marksOf(project.notes, scene.marked, vp),
    live: scene.live.map((note) => livePaint(note, vp)),
    wordsOverLive: notes.overLive,
    added: words.added,
    box: boxPaint(drag),
    drawn: drawnPaint(state.preview, vp),
    heldEdge: heldEdgeFill(drag && heldAt(drag, project, vp, grid), vp),
    outside: outsideFills(outsideTheProposal(proposal, project.lengthTicks), vp),
    playheadX: Math.round(tickToX(scene.playheadTick, vp)) + 0.5,
  };
}
