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

export type Block = { paragraph: Inline[] } | { heading: Inline[] } | { list: List } | { code: string } | { table: Table } | { lines: Table };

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

function closerOf(text: string, from: number, mark: string, size: number): number {
  for (let at = from; at < text.length; ) {
    if (text[at] === "\\") {
      at += 2;
      continue;
    }
    if (text[at] !== mark) {
      at += 1;
      continue;
    }
    const run = runAt(text, at);
    if (run === size && !isSpace(text[at - 1]) && !isWordCharacter(text[at + size])) return at;
    at += run;
  }
  return -1;
}

const LINK = /^\[([^\]\n]+)\]\(([^)\s]+)\)/;

interface Reading {
  parts: Inline[];
  written: string;
}

const flushed = (reading: Reading) => {
  if (reading.written !== "") reading.parts.push({ text: reading.written });
  reading.written = "";
};

const pushed = (reading: Reading, part: Inline) => {
  flushed(reading);
  reading.parts.push(part);
};

const runsToTheEnd = (text: string, from: number, arriving: boolean) => arriving && !text.slice(from).includes("\n");

function inlineOf(text: string, arriving: boolean): Inline[] {
  const reading: Reading = { parts: [], written: "" };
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
        pushed(reading, { code: text.slice(at + size, close) });
        at = close + size;
      } else if (runsToTheEnd(text, at, arriving)) {
        pushed(reading, { code: text.slice(at + size) });
        at = text.length;
      } else {
        reading.written += fence;
        at += size;
      }
      continue;
    }
    const link = character === "[" ? LINK.exec(text.slice(at)) : null;
    if (link) {
      const [whole, shown, address] = link;
      reading.written += shown === address ? address : `${shown} (${address})`;
      at += whole.length;
      continue;
    }
    if (character === "*" || character === "_") {
      const run = runAt(text, at);
      const size = run >= 2 ? 2 : 1;
      if (opensAt(text, at, size)) {
        const close = closerOf(text, at + size + 1, character, size);
        const end = close >= 0 ? close : runsToTheEnd(text, at, arriving) ? text.length : -1;
        if (end >= 0) {
          const inner = inlineOf(text.slice(at + size, end), arriving && close < 0);
          pushed(reading, size === 2 ? { bold: inner } : { italic: inner });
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
  flushed(reading);
  return reading.parts;
}

const BLANK = /^\s*$/;
const FENCE = /^\s*```/;
const CLOSING_FENCE = /^\s*```\s*$/;
const HEADING = /^\s{0,3}#{1,6}\s+(.*)$/;
const ITEM = /^(\s*)([-*]|\d{1,3}\.)\s+(.*)$/;
const SEPARATOR_CELL = /^\s*:?-+:?\s*$/;

const indentOf = (spaces: string) => spaces.replaceAll("\t", "    ").length;
const isPipeLine = (line: string) => line.trimStart().startsWith("|");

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
  if (!isPipeLine(line) && !line.includes("|")) return false;
  const cells = cellsOf(line);
  return cells.length === columns && cells.every((cell) => SEPARATOR_CELL.test(cell));
};

const mightBecomeSeparator = (line: string) => /^\s*\|?[\s:|-]*$/.test(line);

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
  if (next !== undefined && isSeparator(next, columns)) return "table";
  if (!lines.arriving) return "no";
  const rest = lines.all.slice(lines.at + 1);
  const undecided = rest.length === 0 || (rest.length === 1 && mightBecomeSeparator(rest[0]!));
  return undecided ? "held" : "no";
}

const rowOf = (line: string, columns: number, arriving: boolean): Inline[][] =>
  Array.from({ length: columns }, (_, column) => inlineOf(cellsOf(line)[column] ?? "", arriving));

function tableAt(lines: Lines): Block {
  const columns = cellsOf(lines.all[lines.at]!).length;
  const header = rowOf(lines.all[lines.at]!, columns, false);
  lines.at += 2;
  const rows: Inline[][][] = [];
  while (lines.at < lines.all.length && isPipeLine(lines.all[lines.at]!)) {
    rows.push(rowOf(lines.all[lines.at]!, columns, lines.arriving && isLast(lines, lines.at)));
    lines.at += 1;
  }
  return columns <= WIDEST_TABLE ? { table: { header, rows } } : { lines: { header, rows } };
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

const startsABlock = (lines: Lines, line: string) => BLANK.test(line) || FENCE.test(line) || HEADING.test(line) || ITEM.test(line) || tableHeaderAt(lines) !== "no";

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

const itemOf = (marker: string, words: string): WrittenItem => ({ number: marker.endsWith(".") ? Number(marker.slice(0, -1)) : null, written: [words], children: [] });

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
  const item = ITEM.exec(following);
  return item !== null && ordered(itemOf(item[2]!, "")) === isOrdered;
}

function listAt(lines: Lines): Block {
  const [, , marker, words] = ITEM.exec(lines.all[lines.at]!)!;
  const top: WrittenItem[] = [itemOf(marker!, words!)];
  const isOrdered = ordered(top[0]!);
  lines.at += 1;
  while (lines.at < lines.all.length) {
    const line = lines.all[lines.at]!;
    const item = ITEM.exec(line);
    if (item) {
      const [, spaces, nextMarker, nextWords] = item;
      const next = itemOf(nextMarker!, nextWords!);
      if (indentOf(spaces!) >= NESTED_INDENT) addedTo(top.at(-1)!.children, next);
      else if (ordered(next) === isOrdered) top.push(next);
      else break;
    } else if (BLANK.test(line)) {
      const following = lines.all[lines.at + 1];
      if (!goesOnAfterBlank(following, isOrdered)) break;
      if (!ITEM.test(following!)) lastOf(top).written.push("");
    } else if (FENCE.test(line) || HEADING.test(line) || tableHeaderAt(lines) !== "no") break;
    else lastOf(top).written.push(line.trim());
    lines.at += 1;
  }
  const lastItem = lastOf(top);
  const finished = (item: WrittenItem): ListItem => ({
    number: item.number,
    words: inlineOf(item.written.join("\n"), lines.arriving && lines.at === lines.all.length && item === lastItem),
    children: item.children.map((child) => ({ ordered: child.ordered, items: child.items.map(finished) })),
  });
  return { list: { ordered: isOrdered, items: top.map(finished) } };
}

function blockAt(lines: Lines): Block | "held" | null {
  const line = lines.all[lines.at]!;
  if (BLANK.test(line)) {
    lines.at += 1;
    return null;
  }
  if (FENCE.test(line)) return codeAt(lines);
  const heading = HEADING.exec(line);
  if (heading) {
    lines.at += 1;
    return { heading: inlineOf(heading[1]!, lines.arriving && lines.at === lines.all.length) };
  }
  if (ITEM.test(line)) return listAt(lines);
  const table = tableHeaderAt(lines);
  if (table === "held") return "held";
  if (table === "table") return tableAt(lines);
  return paragraphAt(lines);
}

function heldBack(text: string): string {
  const withoutMarks = text.replace(/[\\*_`]+$/, "");
  return withoutMarks.replace(/(^|\n)[ \t]{0,3}#+$/, "$1");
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

const inlineText = (parts: readonly Inline[]): string =>
  parts.map((part) => ("text" in part ? part.text : "code" in part ? part.code : inlineText("bold" in part ? part.bold : part.italic))).join("");

const listText = (list: List): string =>
  list.items.map((item) => `${item.number === null ? "•" : `${item.number}.`} ${inlineText(item.words)}${item.children.map((child) => `\n${listText(child)}`).join("")}`).join("\n");

const rowText = (row: readonly Inline[][]) => row.map(inlineText).join(" · ");

const tableText = ({ header, rows }: Table) => [header, ...rows].map(rowText).join("\n");

const blockText = (block: Block): string => {
  if ("paragraph" in block) return inlineText(block.paragraph);
  if ("heading" in block) return inlineText(block.heading);
  if ("list" in block) return listText(block.list);
  if ("code" in block) return block.code;
  return tableText("table" in block ? block.table : block.lines);
};

export const plainText = (blocks: readonly Block[]) => blocks.map(blockText).join("\n");
