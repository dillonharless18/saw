export interface Quote {
  text: string;
  reply: string;
}

export type MessagePart = { quote: Quote } | { written: string };

export const NOTHING_QUOTED: readonly MessagePart[] = [];

const OPENING_WORDS = 8;

const writtenPart = (box: string): MessagePart[] => {
  const written = box.trim();
  return written ? [{ written }] : [];
};

export const withQuote = (parts: readonly MessagePart[], box: string, quote: Quote): MessagePart[] => [...parts, ...writtenPart(box), { quote }];

export const withoutPart = (parts: readonly MessagePart[], place: number): MessagePart[] => parts.filter((_, at) => at !== place);

export const sentParts = (parts: readonly MessagePart[], box: string): MessagePart[] => [...parts, ...writtenPart(box)];

const hasQuotes = (parts: readonly MessagePart[]) => parts.some((part) => "quote" in part);

export function openingOf(reply: string): string {
  const words = reply.trim().split(/\s+/);
  const opening = words.slice(0, OPENING_WORDS).join(" ");
  return words.length > OPENING_WORDS ? `${opening}…` : opening;
}

const quoteForModel = ({ text, reply }: Quote) => `<quote from="your earlier reply that begins: ${openingOf(reply).replaceAll('"', "'")}">${text.replaceAll("</quote>", "<\\/quote>")}</quote>`;

const quotedLines = (text: string) =>
  text
    .split("\n")
    .map((line) => `> ${line}`)
    .join("\n");

const partText = (part: MessagePart, quoted: (quote: Quote) => string) => ("quote" in part ? quoted(part.quote) : part.written);

export const forModel = (parts: readonly MessagePart[]) => parts.map((part) => partText(part, quoteForModel)).join("\n\n");

export const shownText = (parts: readonly MessagePart[]) => parts.map((part) => partText(part, (quote) => quotedLines(quote.text))).join("\n\n");

export const hasSomethingToSend = (parts: readonly MessagePart[], box: string) => sentParts(parts, box).length > 0;

export const partsShown = (parts: readonly MessagePart[]): readonly MessagePart[] | undefined => (hasQuotes(parts) ? parts : undefined);
