import type { Block, Inline, List, ListItem, Table } from "../chat/replyFormat";

function partText(part: Inline): string {
  if ("text" in part) return part.text;
  if ("code" in part) return part.code;
  return inlineText("bold" in part ? part.bold : part.italic);
}

const inlineText = (parts: readonly Inline[]): string => parts.map(partText).join("");

const marker = (item: ListItem) => (item.number === null ? "•" : `${item.number}.`);

const itemLine = (item: ListItem): string => [`${marker(item)} ${inlineText(item.words)}`, ...item.children.map(listText)].join("\n");

const listText = (list: List): string => list.items.map(itemLine).join("\n");

const rowText = (row: readonly Inline[][]) => row.map(inlineText).join(" · ");

const tableText = ({ header, rows }: Table) => [header, ...rows].map(rowText).join("\n");

const blockText = (block: Block): string => {
  if ("paragraph" in block) return inlineText(block.paragraph);
  if ("heading" in block) return inlineText(block.heading);
  if ("list" in block) return listText(block.list);
  if ("code" in block) return block.code;
  return tableText("table" in block ? block.table : block.wideTable);
};

export const plainText = (blocks: readonly Block[]) => blocks.map(blockText).join("\n");
