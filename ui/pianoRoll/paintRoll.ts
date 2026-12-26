import type { Rect } from "./geometry";
import { writtenIn } from "./lyricInk";
import { clipToGrid, themeColours } from "./painting";
import { CELL_FILL, REMOVAL_RING_LINE, type AddedPaint, type BoxPaint, type CellColumn, type Colour, type Colours, type Fill, type GridLine, type LyricPaint, type NotePaint, type RollPicture, type RowFill, type RowPaint, type ShadedFill, type ShadedRect } from "./rollPicture";

export const ROLL_COLOUR_TOKENS: Record<Colour, string> = {
  surface: "--surface",
  keyWhite: "--key-white",
  keyBlack: "--key-black",
  gridLine: "--grid-line",
  gridBarLine: "--grid-bar-line",
  text: "--text",
  textMuted: "--text-muted",
  keyboardWhite: "--keyboard-white",
  keyboardBlack: "--keyboard-black",
  note: "--note",
  noteSelected: "--note-selected",
  noteGhost: "--note-ghost",
  noteBehind: "--note-behind",
  noteProposed: "--note-proposed",
  lyricDark: "--lyric-dark",
  lyricLight: "--lyric-light",
  checkMark: "--check-mark",
  playhead: "--playhead",
  cycleRegion: "--cycle-region",
  cycleRegionOff: "--cycle-region-off",
  clipGap: "--clip-gap",
  clipEdgeHeld: "--clip-edge-held",
  outsideProposal: "--outside-proposal",
  scaleMarker: "--scale-marker",
  scaleRootLine: "--scale-root-line",
};

const REMOVAL_DASH = [3, 2];
const PLAYHEAD_WIDTH = 2;
const MARK_WIDTH = 2;

export function rollColours(): Colours {
  return themeColours(ROLL_COLOUR_TOKENS);
}

type Ctx = CanvasRenderingContext2D;

const fillRect = (ctx: Ctx, r: Rect) => ctx.fillRect(r.x, r.y, r.width, r.height);
const strokeRect = (ctx: Ctx, r: Rect) => ctx.strokeRect(r.x, r.y, r.width, r.height);

function fill(ctx: Ctx, colours: Colours, { colour, rect }: Fill) {
  ctx.fillStyle = colours[colour];
  fillRect(ctx, rect);
}

function shadedFill(ctx: Ctx, colours: Colours, { alpha, ...solid }: ShadedFill) {
  ctx.save();
  ctx.globalAlpha = alpha;
  fill(ctx, colours, solid);
  ctx.restore();
}

const rowFill = (ctx: Ctx, colours: Colours, each: RowFill) => ("alpha" in each ? shadedFill(ctx, colours, each) : fill(ctx, colours, each));

function verticalLine(ctx: Ctx, x: number, height: number) {
  ctx.beginPath();
  ctx.moveTo(x, 0);
  ctx.lineTo(x, height);
  ctx.stroke();
}

function paintRow(ctx: Ctx, colours: Colours, { fills, label }: RowPaint) {
  for (const each of fills) rowFill(ctx, colours, each);
  if (!label) return;
  ctx.fillStyle = colours[label.colour];
  ctx.font = label.font;
  ctx.textBaseline = "middle";
  ctx.fillText(label.text, label.x, label.y);
}

function paintCells(ctx: Ctx, colours: Colours, cells: CellColumn[] | null) {
  if (!cells) return;
  ctx.fillStyle = colours[CELL_FILL];
  for (const { alpha, rects } of cells) {
    ctx.globalAlpha = alpha;
    for (const rect of rects) fillRect(ctx, rect);
  }
  ctx.globalAlpha = 1;
}

function paintGridLines(ctx: Ctx, colours: Colours, lines: GridLine[], height: number) {
  for (const { x, colour, alpha } of lines) {
    ctx.strokeStyle = colours[colour];
    ctx.globalAlpha = alpha;
    verticalLine(ctx, x, height);
  }
  ctx.globalAlpha = 1;
}

function paintBehind(ctx: Ctx, colours: Colours, behind: Rect[]) {
  ctx.globalAlpha = 1;
  ctx.strokeStyle = colours.noteBehind;
  ctx.lineWidth = 1;
  for (const rect of behind) strokeRect(ctx, rect);
}

function paintShadedNotes(ctx: Ctx, colours: Colours, shaded: ShadedRect[]) {
  if (shaded.length === 0) return;
  ctx.fillStyle = colours.note;
  for (const { alpha, rect } of shaded) {
    ctx.globalAlpha = alpha;
    fillRect(ctx, rect);
  }
  ctx.globalAlpha = 1;
}

function paintLyric(ctx: Ctx, colours: Colours, lyric: LyricPaint | null) {
  if (!lyric) return;
  const { within } = lyric;
  for (const { colour, x, width } of writtenIn(colours, lyric)) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(Math.max(x, within.x), within.y, Math.min(x + width, within.x + within.width) - Math.max(x, within.x), within.height);
    ctx.clip();
    ctx.globalAlpha = 1;
    ctx.fillStyle = colours[colour];
    ctx.font = lyric.font;
    ctx.textBaseline = "middle";
    ctx.fillText(lyric.text, lyric.x, lyric.y);
    ctx.restore();
  }
}

function paintNote(ctx: Ctx, colours: Colours, { ghost, body, removalRing, lyric }: NotePaint) {
  if (ghost) {
    ctx.globalAlpha = 1;
    ctx.fillStyle = colours.noteGhost;
    fillRect(ctx, ghost);
  }
  if (body) {
    ctx.fillStyle = colours[body.colour];
    ctx.globalAlpha = body.alpha;
    fillRect(ctx, body.rect);
  }
  paintRemovalRing(ctx, colours, removalRing);
  paintLyric(ctx, colours, lyric);
}

function paintRemovalRing(ctx: Ctx, colours: Colours, ring: Rect | null) {
  if (!ring) return;
  ctx.globalAlpha = 1;
  ctx.strokeStyle = colours.noteProposed;
  ctx.lineWidth = REMOVAL_RING_LINE;
  ctx.setLineDash(REMOVAL_DASH);
  strokeRect(ctx, ring);
  ctx.setLineDash([]);
}

function paintMarks(ctx: Ctx, colours: Colours, marks: Rect[]) {
  if (marks.length === 0) return;
  ctx.globalAlpha = 1;
  ctx.strokeStyle = colours.checkMark;
  ctx.lineWidth = MARK_WIDTH;
  for (const rect of marks) strokeRect(ctx, rect);
  ctx.lineWidth = 1;
}

function paintAdded(ctx: Ctx, colours: Colours, { fill: filled, outline, lyric }: AddedPaint) {
  if (filled) {
    ctx.fillStyle = colours.noteProposed;
    ctx.globalAlpha = filled.alpha;
    fillRect(ctx, filled.rect);
  }
  ctx.globalAlpha = 1;
  ctx.strokeStyle = colours.noteProposed;
  ctx.lineWidth = 1;
  strokeRect(ctx, outline);
  paintLyric(ctx, colours, lyric);
}

function paintBox(ctx: Ctx, colours: Colours, box: BoxPaint | null) {
  if (!box) return;
  ctx.fillStyle = colours.noteGhost;
  fillRect(ctx, box.fill);
  ctx.strokeStyle = colours.noteSelected;
  ctx.lineWidth = 1;
  strokeRect(ctx, box.outline);
}

function paintDrawn(ctx: Ctx, colours: Colours, drawn: ShadedRect | null) {
  if (!drawn) return;
  ctx.globalAlpha = drawn.alpha;
  ctx.fillStyle = colours.noteSelected;
  fillRect(ctx, drawn.rect);
  ctx.globalAlpha = 1;
}

function paintPlayhead(ctx: Ctx, colours: Colours, x: number, height: number) {
  ctx.strokeStyle = colours.playhead;
  ctx.lineWidth = PLAYHEAD_WIDTH;
  verticalLine(ctx, x, height);
}

export function paintRoll(ctx: Ctx, colours: Colours, picture: RollPicture) {
  ctx.clearRect(picture.clearArea.x, picture.clearArea.y, picture.clearArea.width, picture.clearArea.height);
  for (const row of picture.rows) paintRow(ctx, colours, row);
  ctx.save();
  clipToGrid(ctx, picture.gutter, picture.gridArea);
  for (const gap of picture.gaps) fill(ctx, colours, gap);
  fill(ctx, colours, picture.cycle);
  paintCells(ctx, colours, picture.cells);
  paintGridLines(ctx, colours, picture.lines, picture.gridArea.height);
  paintBehind(ctx, colours, picture.behind);
  paintShadedNotes(ctx, colours, picture.repeats);
  for (const note of picture.notes) paintNote(ctx, colours, note);
  ctx.globalAlpha = 1;
  paintMarks(ctx, colours, picture.marks);
  paintShadedNotes(ctx, colours, picture.live);
  for (const word of picture.wordsOverLive) paintLyric(ctx, colours, word);
  for (const outside of picture.outside) fill(ctx, colours, outside);
  for (const note of picture.added) paintAdded(ctx, colours, note);
  ctx.globalAlpha = 1;
  paintBox(ctx, colours, picture.box);
  paintDrawn(ctx, colours, picture.drawn);
  if (picture.heldEdge) fill(ctx, colours, picture.heldEdge);
  paintPlayhead(ctx, colours, picture.playheadX, picture.gridArea.height);
  ctx.restore();
}
