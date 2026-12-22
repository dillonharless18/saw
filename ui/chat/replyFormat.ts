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

const opensAt = (text: string, at: number, size: number) => !isWordCharacter(text[at - 1]) && !isSpace(text[at + size]);

function closersOf(text: string, mark: string, size: number): Int32Array {
  const closers = new Int32Array(text.length + 2).fill(-1);
  let run = 0;
  for (let at = text.length - 1; at >= 0; at -= 1) {
    run = text[at] === text[at + 1] ? run + 1 : 1;
    if (text[at] === "\\") closers[at] = closers[at + 2]!;
    else if (text[at] !== mark) closers[at] = closers[at + 1]!;
    else closers[at] = run === size && !isSpace(text[at - 1]) && !isWordCharacter(text[at + size]) ? at : closers[at + run]!;
  }
  return closers;
}

function closerFinder(text: string): (from: number, mark: string, size: number) => number {
  const made = new Map<string, Int32Array>();
  return (from, mark, size) => {
    if (from >= text.length) return -1;
    const kind = mark.repeat(size);
    const closers = made.get(kind) ?? made.set(kind, closersOf(text, mark, size)).get(kind)!;
    return closers[from]!;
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

function inlineOf(text: string, arriving: boolean, depth = 0): Inline[] {
  const reading: Reading = { parts: [], written: "" };
  const closerOf = closerFinder(text);
  const linkAt = linkFinder(text);
  let at = 0;
  while (at < text.length) {
    const character = text[at]!;
    if (character === "\\" && ESCAPABLE.has(text[at + 1] ?? "")) {
      reading.written += text[at + 1];
      at += 2;
      continue;
    }
    if (character === "`") {
      const size = runAt(text, at);
      const fence = character.repeat(size);
      const close = text.indexOf(fence, at + size);
      if (close >= 0 && runAt(text, close) === size) {
        push(reading, { code: text.slice(at + size, close) });
        at = close + size;
      } else {
        reading.written += fence;
        at += size;
      }
      continue;
    }
    const link = character === "[" ? linkAt(at) : null;
    if (link) {
      const { length, shown, address } = link;
      reading.written += shown === address ? address : `${shown} (${address})`;
      at += length;
      continue;
    }
    if ((character === "*" || character === "_") && depth < MOST_NESTED_MARKS) {
      const run = runAt(text, at);
      const size = run >= 2 ? 2 : 1;
      if (opensAt(text, at, size)) {
        const close = closerOf(at + size + 1, character, size);
        const toTheEnd = close < 0 && arriving && size === 2;
        if (close >= 0 || toTheEnd) {
          const inner = inlineOf(text.slice(at + size, toTheEnd ? text.length : close), toTheEnd, depth + 1);
          push(reading, size === 2 ? { bold: inner } : { italic: inner });
          at = close >= 0 ? close + size : text.length;
          continue;
        }
      }
      reading.written += character.repeat(run);
      at += run;
      continue;
    }
    reading.written += character;
    at += 1;
  }
  flush(reading);
  return reading.parts;
}

const BLANK = /^\s*$/;
const FENCE = /^\s*```/;
const CLOSING_FENCE = /^\s*```\s*$/;
const HEADING_START = /^\s{0,3}#{1,6}\s+/;
const ITEM_START = /^(\s*)([-*]|\d{1,3}\.)\s+/;
const ONLY_RULE_MARKS = /^[-*\s]*$/;
const LINE_BREAK = /[\r\u2028\u2029]/;
const SEPARATOR_CELL = /^\s*:?-+:?\s*$/;

const indentOf = (spaces: string) => spaces.replaceAll("\t", "    ").length;
const isPipeLine = (line: string) => line.trimStart().startsWith("|");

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
  at: number;
  arriving: boolean;
}

const isLast = (lines: Lines, at: number) => at === lines.all.length - 1;

function tableHeaderAt(lines: Lines): "table" | "held" | "no" {
  const header = lines.all[lines.at]!;
  if (!isPipeLine(header)) return "no";
  const next = lines.all[lines.at + 1];
  const columns = cellsOf(header).length;
  if (columns === 0) return "no";
  if (next !== undefined && isSeparator(next, columns)) return "table";
  if (!lines.arriving) return "no";
  const linesAfter = lines.all.length - lines.at - 1;
  const undecided = linesAfter === 0 || (linesAfter === 1 && mightBecomeSeparator(next!));
  return undecided ? "held" : "no";
}

function rowOf(line: string, columns: number, arriving: boolean): Inline[][] {
  const written = cellsOf(line);
  const cells = written.length > columns ? [...written.slice(0, columns - 1), written.slice(columns - 1).join(" | ")] : written;
  return Array.from({ length: columns }, (_, column) => inlineOf(cells[column] ?? "", arriving));
}

function tableAt(lines: Lines): Block {
  const columns = cellsOf(lines.all[lines.at]!).length;
  const header = rowOf(lines.all[lines.at]!, columns, false);
  lines.at += 2;
  const rows: Inline[][][] = [];
  while (lines.at < lines.all.length && isPipeLine(lines.all[lines.at]!)) {
    rows.push(rowOf(lines.all[lines.at]!, columns, lines.arriving && isLast(lines, lines.at)));
    lines.at += 1;
  }
  return columns <= WIDEST_TABLE ? { table: { header, rows } } : { wideTable: { header, rows } };
}

function codeAt(lines: Lines): Block {
  lines.at += 1;
  const code: string[] = [];
  while (lines.at < lines.all.length && !CLOSING_FENCE.test(lines.all[lines.at]!)) {
    code.push(lines.all[lines.at]!);
    lines.at += 1;
  }
  lines.at += 1;
  return { code: code.join("\n") };
}

const startsABlock = (lines: Lines, line: string) =>
  BLANK.test(line) || FENCE.test(line) || headingWords(line) !== null || itemLine(line) !== null || tableHeaderAt(lines) !== "no";

function paragraphAt(lines: Lines): Block {
  const written = [lines.all[lines.at]!];
  lines.at += 1;
  while (lines.at < lines.all.length && !startsABlock(lines, lines.all[lines.at]!)) {
    written.push(lines.all[lines.at]!);
    lines.at += 1;
  }
  return { paragraph: inlineOf(written.join("\n"), lines.arriving && lines.at === lines.all.length) };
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

function listAt(lines: Lines): Block {
  const { marker, words } = itemLine(lines.all[lines.at]!)!;
  const top: WrittenItem[] = [itemOf(marker, words)];
  const isOrdered = ordered(top[0]!);
  lines.at += 1;
  while (lines.at < lines.all.length) {
    const line = lines.all[lines.at]!;
    const item = itemLine(line);
    if (item) {
      const next = itemOf(item.marker, item.words);
      if (indentOf(item.spaces) >= NESTED_INDENT) addedTo(top.at(-1)!.children, next);
      else if (ordered(next) === isOrdered) top.push(next);
      else break;
    } else if (BLANK.test(line)) {
      const following = lines.all[lines.at + 1];
      if (!goesOnAfterBlank(following, isOrdered)) break;
      if (itemLine(following!) === null) lastOf(top).written.push("");
    } else if (FENCE.test(line) || headingWords(line) !== null || tableHeaderAt(lines) !== "no") break;
    else lastOf(top).written.push(line.trim());
    lines.at += 1;
  }
  const stillArriving = lines.arriving && lines.at === lines.all.length ? lastOf(top) : null;
  return { list: { ordered: isOrdered, items: top.map((item) => finishedItem(item, stillArriving)) } };
}

function blockAt(lines: Lines): Block | "held" | null {
  const line = lines.all[lines.at]!;
  if (BLANK.test(line)) {
    lines.at += 1;
    return null;
  }
  if (FENCE.test(line)) return codeAt(lines);
  const heading = headingWords(line);
  if (heading !== null) {
    lines.at += 1;
    return { heading: inlineOf(heading, lines.arriving && lines.at === lines.all.length) };
  }
  if (itemLine(line) !== null) return listAt(lines);
  const table = tableHeaderAt(lines);
  if (table === "held") return "held";
  if (table === "table") return tableAt(lines);
  return paragraphAt(lines);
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

export function formatted(text: string, arriving = false): Block[] {
  const shown = arriving ? heldBack(text) : text;
  const lines: Lines = { all: shown.split("\n"), at: 0, arriving };
  const blocks: Block[] = [];
  while (lines.at < lines.all.length) {
    const block = blockAt(lines);
    if (block === "held") break;
    if (block) blocks.push(block);
  }
  return withoutUnfinishedFenceLine(blocks, arriving, shown);
}
