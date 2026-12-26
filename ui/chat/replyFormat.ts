export type Inline = { text: string } | { bold: Inline[] } | { italic: Inline[] } | { code: string };

export interface ListItem {
  number: number | null;
  words: Inline[];
  children: List[];
}

export interface List {
  ordered: boolean;
  items: ListItem[];
}

export interface Table {
  header: Inline[][];
  rows: Inline[][][];
}

export type Block = { paragraph: Inline[] } | { heading: Inline[] } | { list: List } | { code: string } | { table: Table } | { wideTable: Table };

const WIDEST_TABLE = 3;
const NESTED_INDENT = 2;
const ESCAPABLE = new Set(["\\", "`", "*", "_", "[", "]", "#", "|"]);

const isWordCharacter = (character: string | undefined) => character !== undefined && /[\p{L}\p{N}]/u.test(character);
const isSpace = (character: string | undefined) => character === undefined || /\s/.test(character);

const runAt = (text: string, at: number) => {
  let end = at;
  while (text[end] === text[at]) end += 1;
  return end - at;
};

function codeSpanEnd(text: string, at: number): number {
  const size = runAt(text, at);
  const close = text.indexOf("`".repeat(size), at + size);
  return close >= 0 && runAt(text, close) === size ? close + size : -1;
}

const ADDRESS_STARTS = ["https://", "http://"];
const ADDRESS_TRAILERS = new Set(["?", "!", ".", ",", ":", ";", "*", "_", "~", "'", '"']);
const endsAnAddress = (character: string) => isSpace(character) || character === "<";

function addressEnd(text: string, at: number): number {
  if (text[at] !== "h" || isWordCharacter(text[at - 1])) return -1;
  const start = ADDRESS_STARTS.find((written) => text.startsWith(written, at));
  if (start === undefined) return -1;
  let end = at + start.length;
  while (end < text.length && !endsAnAddress(text[end]!)) end += 1;
  while (end > at + start.length && ADDRESS_TRAILERS.has(text[end - 1]!)) end -= 1;
  return end > at + start.length ? end : -1;
}

const isEscapeAt = (text: string, at: number) => text[at] === "\\" && ESCAPABLE.has(text[at + 1] ?? "");

function verbatimEndAt(text: string, at: number): number {
  if (text[at] === "`") return codeSpanEnd(text, at);
  return addressEnd(text, at);
}

function verbatimEndsOf(text: string): Int32Array {
  const ends = new Int32Array(text.length).fill(-1);
  let at = 0;
  while (at < text.length) {
    if (isEscapeAt(text, at)) {
      at += 2;
      continue;
    }
    const end = verbatimEndAt(text, at);
    if (end >= 0) ends.fill(end, at, end);
    at = end >= 0 ? end : at + (text[at] === "`" ? runAt(text, at) : 1);
  }
  return ends;
}

const opensAt = (text: string, at: number, size: number) => !isWordCharacter(text[at - 1]) && !isSpace(text[at + size]);

const closesAt = (text: string, at: number, size: number, run: number) =>
  run === size && !isSpace(text[at - 1]) && !isWordCharacter(text[at + size]);

function closersOf(text: string, mark: string, size: number, verbatimEnds: Int32Array): Int32Array {
  const closers = new Int32Array(text.length + 2).fill(-1);
  let run = 0;
  for (let at = text.length - 1; at >= 0; at -= 1) {
    run = text[at] === text[at + 1] ? run + 1 : 1;
    if (verbatimEnds[at]! >= 0) closers[at] = closers[verbatimEnds[at]!]!;
    else if (text[at] === "\\") closers[at] = closers[at + 2]!;
    else if (text[at] !== mark) closers[at] = closers[at + 1]!;
    else closers[at] = closesAt(text, at, size, run) ? at : closers[at + run]!;
  }
  return closers;
}

function runStartBefore(text: string, close: number, verbatimEnds: Int32Array): number {
  const mark = text[close];
  let end = close - 1;
  while (end >= 0 && text[end] !== mark) end -= 1;
  let start = end;
  while (start > 0 && text[start - 1] === mark) start -= 1;
  const readable = end >= 0 && verbatimEnds[start]! < 0 && text[start - 1] !== "\\";
  return readable ? start : -1;
}

interface Marks {
  closerOf: (from: number, mark: string, size: number) => number;
  runBefore: (close: number) => number;
}

function marksOf(text: string): Marks {
  const made = new Map<string, Int32Array>();
  const runsBefore = new Map<number, number>();
  let verbatimEnds: Int32Array | null = null;
  const ends = () => (verbatimEnds ??= verbatimEndsOf(text));
  return {
    closerOf: (from, mark, size) => {
      if (from >= text.length) return -1;
      const kind = mark.repeat(size);
      const closers = made.get(kind) ?? made.set(kind, closersOf(text, mark, size, ends())).get(kind)!;
      return closers[from]!;
    },
    runBefore: (close) => runsBefore.get(close) ?? runsBefore.set(close, runStartBefore(text, close, ends())).get(close)!,
  };
}

function stopFinder(text: string, isStop: (character: string) => boolean): (from: number) => number {
  let found = -1;
  return (from) => {
    if (found < from) {
      found = from;
      while (found < text.length && !isStop(text[found]!)) found += 1;
    }
    return found;
  };
}

interface Link {
  length: number;
  shown: string;
  address: string;
}

function linkFinder(text: string): (at: number) => Link | null {
  const shownEnd = stopFinder(text, (character) => character === "]" || character === "\n");
  const addressEnd = stopFinder(text, (character) => character === ")" || isSpace(character));
  return (at) => {
    const shownStop = shownEnd(at + 1);
    if (shownStop === at + 1 || text[shownStop] !== "]" || text[shownStop + 1] !== "(") return null;
    const addressStart = shownStop + 2;
    const addressStop = addressEnd(addressStart);
    if (addressStop === addressStart || text[addressStop] !== ")") return null;
    return { length: addressStop + 1 - at, shown: text.slice(at + 1, shownStop), address: text.slice(addressStart, addressStop) };
  };
}

const MOST_NESTED_MARKS = 8;

interface Reading {
  parts: Inline[];
  written: string;
}

const flush = (reading: Reading) => {
  if (reading.written !== "") reading.parts.push({ text: reading.written });
  reading.written = "";
};

const push = (reading: Reading, part: Inline) => {
  flush(reading);
  reading.parts.push(part);
};

type InlineText = Marks & {
  text: string;
  arriving: boolean;
  depth: number;
  linkAt: (at: number) => Link | null;
};

type InlineRead = { written: string; next: number } | { part: Inline; next: number };

function escapedAt({ text }: InlineText, at: number): InlineRead | null {
  return isEscapeAt(text, at) ? { written: text[at + 1]!, next: at + 2 } : null;
}

function codeSpanAt({ text }: InlineText, at: number): InlineRead | null {
  if (text[at] !== "`") return null;
  const size = runAt(text, at);
  const end = codeSpanEnd(text, at);
  if (end >= 0) return { part: { code: text.slice(at + size, end - size) }, next: end };
  return { written: "`".repeat(size), next: at + size };
}

function linkWrittenAt({ text, linkAt }: InlineText, at: number): InlineRead | null {
  const link = text[at] === "[" ? linkAt(at) : null;
  if (!link) return null;
  const { length, shown, address } = link;
  return { written: shown === address ? address : `${shown} (${address})`, next: at + length };
}

function addressWrittenAt({ text }: InlineText, at: number): InlineRead | null {
  const end = addressEnd(text, at);
  return end >= 0 ? { written: text.slice(at, end), next: end } : null;
}

const isEmphasisMark = (character: string | undefined) => character === "*" || character === "_";

const emphasisOf = (size: number, words: Inline[]): Inline => (size === 2 ? { bold: words } : { italic: words });

const otherSize = (size: number) => 3 - size;

function closedByThreeAt({ text, depth, closerOf, runBefore }: InlineText, at: number, size: number): InlineRead | null {
  const close = runAt(text, at) === size ? closerOf(at + size + 1, text[at]!, 3) : -1;
  const innerStart = close >= 0 ? runBefore(close) : -1;
  const innerSize = otherSize(size);
  if (innerStart < at + size || runAt(text, innerStart) !== innerSize || !opensAt(text, innerStart, innerSize)) return null;
  const before = inlineOf(text.slice(at + size, innerStart), false, depth + 1);
  const innerWords = inlineOf(text.slice(innerStart + innerSize, close), false, depth + 2);
  return { part: emphasisOf(size, [...before, emphasisOf(innerSize, innerWords)]), next: close + 3 };
}

function emphasisClosedAt(inline: InlineText, at: number, size: number): InlineRead | null {
  const { text, arriving, depth, closerOf } = inline;
  const close = closerOf(at + size + 1, text[at]!, size);
  if (close >= 0) {
    return { part: emphasisOf(size, inlineOf(text.slice(at + size, close), false, depth + 1)), next: close + size };
  }
  const closedByThree = closedByThreeAt(inline, at, size);
  if (closedByThree) return closedByThree;
  const boldStillArriving = arriving && size === 2;
  return boldStillArriving ? { part: { bold: inlineOf(text.slice(at + size), true, depth + 1) }, next: text.length } : null;
}

function boldItalicClosedAt({ text, depth, closerOf }: InlineText, at: number): InlineRead | null {
  if (runAt(text, at) < 3 || !opensAt(text, at, 3)) return null;
  const close = closerOf(at + 4, text[at]!, 3);
  return close >= 0 ? { part: { italic: [{ bold: inlineOf(text.slice(at + 3, close), false, depth + 1) }] }, next: close + 3 } : null;
}

function firstCloserAfterThree({ text, closerOf }: InlineText, at: number): { size: number; close: number } | null {
  const [one, two] = [closerOf(at + 4, text[at]!, 1), closerOf(at + 4, text[at]!, 2)];
  if (two >= 0 && (one < 0 || two < one)) return { size: 2, close: two };
  return one >= 0 ? { size: 1, close: one } : null;
}

function splitThreeAt(inline: InlineText, at: number): InlineRead | null {
  const { text, depth, closerOf, runBefore } = inline;
  const innerCloser = runAt(text, at) === 3 && opensAt(text, at, 3) ? firstCloserAfterThree(inline, at) : null;
  if (!innerCloser) return null;
  const outerSize = otherSize(innerCloser.size);
  const close = closerOf(innerCloser.close + innerCloser.size, text[at]!, outerSize);
  return close >= 0 && runBefore(close) === innerCloser.close ? { part: emphasisOf(outerSize, inlineOf(text.slice(at + outerSize, close), false, depth + 1)), next: close + outerSize } : null;
}

function emphasisAt(inline: InlineText, at: number): InlineRead | null {
  const { text, depth } = inline;
  if (!isEmphasisMark(text[at]) || depth >= MOST_NESTED_MARKS) return null;
  const run = runAt(text, at);
  const size = run >= 2 ? 2 : 1;
  const emphasis = boldItalicClosedAt(inline, at) ?? splitThreeAt(inline, at) ?? (opensAt(text, at, size) ? emphasisClosedAt(inline, at, size) : null);
  return emphasis ?? { written: text[at]!.repeat(run), next: at + run };
}

const readAt = (inline: InlineText, at: number): InlineRead =>
  escapedAt(inline, at) ?? codeSpanAt(inline, at) ?? linkWrittenAt(inline, at) ?? addressWrittenAt(inline, at) ?? emphasisAt(inline, at) ?? { written: inline.text[at]!, next: at + 1 };

function inlineOf(text: string, arriving: boolean, depth = 0): Inline[] {
  const inline: InlineText = { text, arriving, depth, ...marksOf(text), linkAt: linkFinder(text) };
  const reading: Reading = { parts: [], written: "" };
  let at = 0;
  while (at < text.length) {
    const read = readAt(inline, at);
    if ("part" in read) push(reading, read.part);
    else reading.written += read.written;
    at = read.next;
  }
  flush(reading);
  return reading.parts;
}

const BLANK = /^\s*$/;
const FENCE = /^\s*```/;
const CLOSING_FENCE = /^\s*(`{3,})\s*$/;
const HEADING_START = /^\s{0,3}#{1,6}\s+/;
const ITEM_START = /^(\s*)([-*]|\d{1,3}\.)\s+/;
const ONLY_RULE_MARKS = /^[-*\s]*$/;
const LINE_BREAK = /[\r\u2028\u2029]/;
const SEPARATOR_CELL = /^\s*:?-+:?\s*$/;

const indentOf = (spaces: string) => spaces.replaceAll("\t", "    ").length;
const isPipeLine = (line: string) => line.trimStart().startsWith("|");
const hasPipe = (line: string) => /(^|[^\\])\|/.test(line);

function headingWords(line: string): string | null {
  const start = HEADING_START.exec(line);
  if (!start) return null;
  const rest = line.slice(start[0].length).trimEnd();
  let hashesStart = rest.length;
  while (hashesStart > 0 && rest[hashesStart - 1] === "#") hashesStart -= 1;
  const closed = hashesStart > 0 && hashesStart < rest.length && isSpace(rest[hashesStart - 1]);
  const words = closed ? rest.slice(0, hashesStart).trimEnd() : rest;
  return LINE_BREAK.test(words) ? null : words;
}

interface ItemLine {
  spaces: string;
  marker: string;
  words: string;
}

function itemLine(line: string): ItemLine | null {
  const start = ITEM_START.exec(line);
  if (!start) return null;
  const words = line.slice(start[0].length);
  return ONLY_RULE_MARKS.test(words) || LINE_BREAK.test(words) ? null : { spaces: start[1]!, marker: start[2]!, words };
}

function cellsOf(line: string): string[] {
  const cells: string[] = [];
  let cell = "";
  const inner = line.trim().replace(/^\|/, "");
  for (let at = 0; at < inner.length; at += 1) {
    if (inner[at] === "\\" && inner[at + 1] === "|") {
      cell += "\\|";
      at += 1;
    } else if (inner[at] === "|") {
      cells.push(cell.trim());
      cell = "";
    } else cell += inner[at];
  }
  if (cell.trim() !== "" || !line.trim().endsWith("|")) cells.push(cell.trim());
  return cells;
}

const isSeparator = (line: string, columns: number) => {
  if (!line.includes("|")) return false;
  const cells = cellsOf(line);
  return cells.length === columns && cells.every((cell) => SEPARATOR_CELL.test(cell));
};

const mightBecomeSeparator = (line: string) => /^[\s:|-]*$/.test(line);

interface Lines {
  all: readonly string[];
  arriving: boolean;
}

type BlockFound = { block: Block | null; next: number };
type BlockRead = BlockFound | "held";

const endsArriving = (lines: Lines, end: number) => lines.arriving && end === lines.all.length;

function linesWhile(lines: Lines, from: number, goesOn: (line: string, at: number) => boolean): number {
  let end = from;
  while (end < lines.all.length && goesOn(lines.all[end]!, end)) end += 1;
  return end;
}

function tableHeaderAt(lines: Lines, at: number): "table" | "held" | "no" {
  const header = lines.all[at]!;
  if (!hasPipe(header)) return "no";
  const next = lines.all[at + 1];
  const columns = cellsOf(header).length;
  if (columns === 0) return "no";
  if (next !== undefined && isSeparator(next, columns)) return "table";
  if (!lines.arriving || !isPipeLine(header)) return "no";
  const linesAfter = lines.all.length - at - 1;
  const undecided = linesAfter === 0 || (linesAfter === 1 && mightBecomeSeparator(next!));
  return undecided ? "held" : "no";
}

const fitsThePanel = (columns: number) => columns <= WIDEST_TABLE;

function rowOf(line: string, columns: number, arriving: boolean): Inline[][] {
  const written = cellsOf(line);
  const cells = written.length > columns ? [...written.slice(0, columns - 1), written.slice(columns - 1).join(" | ")] : written;
  const shown = fitsThePanel(columns) ? columns : cells.length;
  return Array.from({ length: shown }, (_, column) => inlineOf(cells[column] ?? "", arriving));
}

const startsAnotherBlock = (line: string) => FENCE.test(line) || headingWords(line) !== null || itemLine(line) !== null;

const isUnpipedRow = (line: string) => hasPipe(line) && !startsAnotherBlock(line);

const mightBecomeUnpipedRow = (lines: Lines, at: number) =>
  at < lines.all.length && endsArriving(lines, at + 1) && !BLANK.test(lines.all[at]!) && !startsAnotherBlock(lines.all[at]!);

function tableAt(lines: Lines, at: number): BlockFound {
  const piped = isPipeLine(lines.all[at]!);
  const columns = cellsOf(lines.all[at]!).length;
  const header = rowOf(lines.all[at]!, columns, false);
  const firstRow = at + 2;
  const end = linesWhile(lines, firstRow, piped ? isPipeLine : isUnpipedRow);
  const rows = lines.all.slice(firstRow, end).map((line, row) => rowOf(line, columns, endsArriving(lines, firstRow + row + 1)));
  const next = !piped && mightBecomeUnpipedRow(lines, end) ? end + 1 : end;
  return { block: fitsThePanel(columns) ? { table: { header, rows } } : { wideTable: { header, rows } }, next };
}

const fenceSize = (line: string) => runAt(line, line.indexOf("`"));

const closesFence = (line: string, size: number) => (CLOSING_FENCE.exec(line)?.[1]?.length ?? 0) >= size;

function codeAt(lines: Lines, at: number): BlockFound {
  const size = fenceSize(lines.all[at]!);
  const end = linesWhile(lines, at + 1, (line) => !closesFence(line, size));
  return { block: { code: lines.all.slice(at + 1, end).join("\n") }, next: end + 1 };
}

const startsABlock = (lines: Lines, line: string, at: number) =>
  BLANK.test(line) || FENCE.test(line) || headingWords(line) !== null || itemLine(line) !== null || tableHeaderAt(lines, at) !== "no";

function paragraphAt(lines: Lines, at: number): BlockFound {
  const end = linesWhile(lines, at + 1, (line, each) => !startsABlock(lines, line, each));
  return { block: { paragraph: inlineOf(lines.all.slice(at, end).join("\n"), endsArriving(lines, end)) }, next: end };
}

interface WrittenItem {
  number: number | null;
  written: string[];
  children: { ordered: boolean; items: WrittenItem[] }[];
}

const numberOf = (marker: string) => (marker.endsWith(".") ? Number(marker.slice(0, -1)) : null);

const itemOf = (marker: string, words: string): WrittenItem => ({ number: numberOf(marker), written: [words], children: [] });

const ordered = (item: WrittenItem) => item.number !== null;

function addedTo(lists: { ordered: boolean; items: WrittenItem[] }[], item: WrittenItem) {
  const last = lists.at(-1);
  if (last && last.ordered === ordered(item)) last.items.push(item);
  else lists.push({ ordered: ordered(item), items: [item] });
}

const lastOf = (items: WrittenItem[]): WrittenItem => {
  const item = items.at(-1)!;
  const child = item.children.at(-1)?.items.at(-1);
  return child ?? item;
};

const leadingSpaces = (line: string) => indentOf(/^\s*/.exec(line)![0]);

function goesOnAfterBlank(following: string | undefined, isOrdered: boolean): boolean {
  if (following === undefined || BLANK.test(following)) return false;
  if (leadingSpaces(following) >= NESTED_INDENT) return true;
  const item = itemLine(following);
  return item !== null && ordered(itemOf(item.marker, "")) === isOrdered;
}

function finishedItem(item: WrittenItem, stillArriving: WrittenItem | null): ListItem {
  return {
    number: item.number,
    words: inlineOf(item.written.join("\n"), item === stillArriving),
    children: item.children.map((child) => ({ ordered: child.ordered, items: child.items.map((inner) => finishedItem(inner, stillArriving)) })),
  };
}

interface ListRead {
  top: WrittenItem[];
  isOrdered: boolean;
}

function itemTaken({ top, isOrdered }: ListRead, item: ItemLine): boolean {
  const next = itemOf(item.marker, item.words);
  if (indentOf(item.spaces) >= NESTED_INDENT) addedTo(top.at(-1)!.children, next);
  else if (ordered(next) === isOrdered) top.push(next);
  else return false;
  return true;
}

function blankTaken({ top, isOrdered }: ListRead, following: string | undefined): boolean {
  if (!goesOnAfterBlank(following, isOrdered)) return false;
  if (itemLine(following!) === null) lastOf(top).written.push("");
  return true;
}

const endsAList = (lines: Lines, line: string, at: number) => FENCE.test(line) || headingWords(line) !== null || tableHeaderAt(lines, at) !== "no";

function lineTaken(list: ListRead, lines: Lines, at: number): boolean {
  const line = lines.all[at]!;
  const item = itemLine(line);
  if (item) return itemTaken(list, item);
  if (BLANK.test(line)) return blankTaken(list, lines.all[at + 1]);
  if (endsAList(lines, line, at)) return false;
  lastOf(list.top).written.push(line.trim());
  return true;
}

function listAt(lines: Lines, at: number): BlockFound {
  const { marker, words } = itemLine(lines.all[at]!)!;
  const first = itemOf(marker, words);
  const list: ListRead = { top: [first], isOrdered: ordered(first) };
  let end = at + 1;
  while (end < lines.all.length && lineTaken(list, lines, end)) end += 1;
  const stillArriving = endsArriving(lines, end) ? lastOf(list.top) : null;
  return { block: { list: { ordered: list.isOrdered, items: list.top.map((item) => finishedItem(item, stillArriving)) } }, next: end };
}

function blockAt(lines: Lines, at: number): BlockRead {
  const line = lines.all[at]!;
  if (BLANK.test(line)) return { block: null, next: at + 1 };
  if (FENCE.test(line)) return codeAt(lines, at);
  const heading = headingWords(line);
  if (heading !== null) return { block: { heading: inlineOf(heading, endsArriving(lines, at + 1)) }, next: at + 1 };
  if (itemLine(line) !== null) return listAt(lines, at);
  const table = tableHeaderAt(lines, at);
  if (table === "held") return "held";
  return table === "table" ? tableAt(lines, at) : paragraphAt(lines, at);
}

const HELD_MARKS = new Set(["\\", "*", "_", "`"]);

function heldBack(text: string): string {
  let end = text.length;
  while (end > 0 && HELD_MARKS.has(text[end - 1]!)) end -= 1;
  return text.slice(0, end).replace(/(^|\n)[ \t]{0,3}#+$/, "$1");
}

function withoutUnfinishedFenceLine(blocks: Block[], arriving: boolean, text: string): Block[] {
  const last = blocks.at(-1);
  if (!arriving || !last || !("code" in last) || !text.endsWith("\n")) return blocks;
  return [...blocks.slice(0, -1), { code: last.code.replace(/\n$/, "") }];
}

function withoutUndecidedDivider(all: string[]): string[] {
  const [above, last] = [all.at(-2), all.at(-1)!];
  const undecided = above !== undefined && hasPipe(above) && !BLANK.test(last) && mightBecomeSeparator(last) && !isSeparator(last, cellsOf(above).length);
  return undecided ? all.slice(0, -1) : all;
}

export function formatted(text: string, arriving = false): Block[] {
  const shown = arriving ? heldBack(text) : text;
  const all = shown.split("\n");
  const lines: Lines = { all: arriving ? withoutUndecidedDivider(all) : all, arriving };
  const blocks: Block[] = [];
  let at = 0;
  while (at < lines.all.length) {
    const read = blockAt(lines, at);
    if (read === "held") break;
    if (read.block) blocks.push(read.block);
    at = read.next;
  }
  return withoutUnfinishedFenceLine(blocks, arriving, shown);
}
