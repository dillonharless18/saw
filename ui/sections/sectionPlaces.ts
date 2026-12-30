import type { SectionKind, SectionView, Tick } from "../bridge";
import { overlap, sameTickRange, tickSpan, type TickRange, type TimeAxis } from "../pianoRoll/geometry";
import { barOf, barsText } from "../pianoRoll/noteText";

export const NEW_SECTION_BARS = 8;

export interface SectionBlock {
  id: number;
  name: string;
  kind: SectionKind;
  left: number;
  width: number;
  firstBar: number;
  lastBar: number;
}

const songOf = (lengthTicks: Tick): TickRange => ({ startTick: 0, endTick: lengthTicks });

export function sectionBlocks(sections: readonly SectionView[], axis: TimeAxis, lengthTicks: Tick, ticksPerBar: number): SectionBlock[] {
  return sections.flatMap((section) => {
    const inSong = overlap(section, songOf(lengthTicks));
    const shown = inSong && overlap(inSong, axis);
    if (!shown) return [];
    const { x: left, width } = tickSpan(shown, axis);
    return [{ ...section, left, width, firstBar: barOf(section.startTick, { ticksPerBar }), lastBar: barOf(section.endTick - 1, { ticksPerBar }) }];
  });
}

export const loopRange = (section: TickRange, lengthTicks: Tick): TickRange | null => overlap(section, songOf(lengthTicks));

export interface Cycle {
  cycleOn: boolean;
  cycleRange: TickRange;
  lengthTicks: Tick;
}

export function isLooped(section: TickRange, { cycleOn, cycleRange, lengthTicks }: Cycle): boolean {
  const range = loopRange(section, lengthTicks);
  return cycleOn && range !== null && sameTickRange(range, cycleRange);
}

export const sectionName = (block: Pick<SectionBlock, "name" | "firstBar" | "lastBar">, looped: boolean) =>
  `${block.name}, ${barsText(block.firstBar, block.lastBar)}${looped ? ", looped" : ""}`;

const SHORT_KINDS: Record<SectionKind, string | null> = {
  intro: "In",
  verse: "V",
  preChorus: "P",
  chorus: "C",
  bridge: "Br",
  break: "Bk",
  tag: "Tg",
  outro: "Ou",
  other: null,
};

export function shortName(name: string, kind: SectionKind): string {
  const number = /\d+$/u.exec(name)?.[0] ?? "";
  return `${SHORT_KINDS[kind] ?? name.slice(0, 2)}${number}`;
}

const ROOM_PER_LETTER = 6.6;
const ROOM_AROUND_A_NAME = 14;
const ROOM_FOR_THE_LOOP = 23;

export const WIDE_ENOUGH_FOR_LOOP = 64;

export const showsItsLoop = (pixelsWide: number, looped: boolean) => looped || pixelsWide >= WIDE_ENOUGH_FOR_LOOP;

export function nameShown({ name, kind }: Pick<SectionBlock, "name" | "kind">, pixelsWide: number, loopShown: boolean): string {
  const room = pixelsWide - ROOM_AROUND_A_NAME - (loopShown ? ROOM_FOR_THE_LOOP : 0);
  return name.length * ROOM_PER_LETTER <= room ? name : shortName(name, kind);
}

export interface NameOffered {
  name: string;
  kind: SectionKind;
}

const OFFERED: readonly (readonly [string, SectionKind, boolean])[] = [
  ["Intro", "intro", false],
  ["Verse", "verse", true],
  ["Pre-chorus", "preChorus", false],
  ["Chorus", "chorus", true],
  ["Bridge", "bridge", false],
  ["Break", "break", false],
  ["Outro", "outro", false],
];

function freeName(word: string, from: number, taken: ReadonlySet<string>): string {
  let number = from;
  while (taken.has(`${word} ${number}`.toLowerCase())) number += 1;
  return `${word} ${number}`;
}

export function namesOffered(sections: readonly SectionView[]): NameOffered[] {
  const taken = new Set(sections.map((section) => section.name.toLowerCase()));
  return OFFERED.map(([word, kind, alwaysNumbered]) => {
    const already = sections.filter((section) => section.kind === kind).length;
    const name = alwaysNumbered || already > 0 ? freeName(word, already + 1, taken) : word;
    return { name, kind };
  });
}

const inSongOrder = (sections: readonly SectionView[]) => [...sections].sort((one, other) => one.startTick - other.startTick);

function gapBefore(sections: readonly SectionView[], tick: Tick): TickRange | null {
  const ordered = inSongOrder(sections);
  const next = ordered.find((section) => section.startTick > tick);
  if (!next || ordered.some((section) => section.startTick <= tick && tick < section.endTick)) return null;
  const before = ordered.filter((section) => section.endTick <= tick).at(-1);
  return { startTick: before?.endTick ?? 0, endTick: next.startTick };
}

export function rangeAtTheEnd(sections: readonly SectionView[], lengthTicks: Tick, ticksPerBar: number): TickRange | null {
  const startTick = Math.max(0, ...sections.map((section) => section.endTick));
  if (startTick >= lengthTicks) return null;
  return { startTick, endTick: Math.min(startTick + NEW_SECTION_BARS * ticksPerBar, lengthTicks) };
}

export function newSectionRange(sections: readonly SectionView[], lengthTicks: Tick, ticksPerBar: number, pointed: Tick | null): TickRange | null {
  if (pointed !== null && sections.some((section) => section.startTick <= pointed && pointed < section.endTick)) return null;
  return (pointed === null ? null : gapBefore(sections, pointed)) ?? rangeAtTheEnd(sections, lengthTicks, ticksPerBar);
}

export const NO_ROOM_AT_THE_END = "The song ends where the last section does: make the song longer, or point at a gap between two sections.";

export type Edge = "start" | "end";

interface Bounds {
  sections: readonly SectionView[];
  lengthTicks: Tick;
}

function neighbours(sections: readonly SectionView[], id: number) {
  const ordered = inSongOrder(sections);
  const place = ordered.findIndex((section) => section.id === id);
  return { section: ordered[place], before: ordered[place - 1], after: ordered[place + 1] };
}

const clamp = (value: number, least: number, most: number) => Math.min(Math.max(value, least), most);

function edgeKept(section: SectionView, edge: Edge, tick: Tick, unit: number, { sections, lengthTicks }: Bounds): TickRange {
  const { before, after } = neighbours(sections, section.id);
  const shortest = Math.min(unit, section.endTick - section.startTick);
  if (edge === "end") {
    const most = after?.startTick ?? Math.max(lengthTicks, section.endTick);
    return { startTick: section.startTick, endTick: clamp(tick, section.startTick + shortest, most) };
  }
  return { startTick: clamp(tick, before?.endTick ?? 0, section.endTick - shortest), endTick: section.endTick };
}

export function draggedRange(section: SectionView, edge: Edge, tick: Tick, unit: number, bounds: Bounds): TickRange {
  return edgeKept(section, edge, Math.round(tick / unit) * unit, unit, bounds);
}

export function steppedRange(section: SectionView, edge: Edge, way: 1 | -1, ticksPerBar: number, bounds: Bounds): TickRange {
  const at = edge === "end" ? section.endTick : section.startTick;
  const barLine = way > 0 ? Math.floor(at / ticksPerBar) * ticksPerBar + ticksPerBar : Math.ceil(at / ticksPerBar) * ticksPerBar - ticksPerBar;
  return edgeKept(section, edge, barLine, ticksPerBar, bounds);
}

export const rangeChanged = (section: TickRange, range: TickRange) => !sameTickRange(section, range);

export const sectionBars = (range: TickRange, ticksPerBar: number) => barsText(barOf(range.startTick, { ticksPerBar }), barOf(range.endTick - 1, { ticksPerBar }));
