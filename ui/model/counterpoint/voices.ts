import type { NoteView, TrackId } from "../../bridge";
import { OCTAVE } from "../voicing/pitches";

export interface TrackNotes {
  id: TrackId;
  name: string;
  notes: readonly NoteView[];
}

export interface VoiceNote {
  note: NoteView;
  endTick: number;
}

export interface Voice {
  name: string;
  trackId: TrackId;
  notes: VoiceNote[];
}

export interface Slot {
  notes: VoiceNote[];
}

const PART_NAMES: Readonly<Record<number, readonly string[]>> = {
  2: ["upper", "lower"],
  3: ["top", "middle", "bottom"],
  4: ["soprano", "alto", "tenor", "bass"],
};

const partName = (fromTheTop: number, parts: number) => PART_NAMES[parts]?.[fromTheTop] ?? `voice ${fromTheTop + 1} from the top`;

function groupedByStart(notes: readonly NoteView[]): NoteView[][] {
  const sorted = [...notes].sort((a, b) => a.startTick - b.startTick || a.pitch - b.pitch);
  const groups = new Map<number, NoteView[]>();
  for (const note of sorted) groups.set(note.startTick, [...(groups.get(note.startTick) ?? []), note]);
  return [...groups.values()];
}

const lastPitch = (slot: Slot) => slot.notes.at(-1)?.note.pitch;

const OPENING_A_VOICE = 24;

const distance = (slot: Slot, pitch: number) => {
  const last = lastPitch(slot);
  return last === undefined ? OPENING_A_VOICE : Math.abs(pitch - last);
};

const sum = (values: readonly number[]) => values.reduce((total, value) => total + value, 0);

interface Assigned {
  cost: number;
  slotsSum: number;
  takesThisSlot: boolean;
}

const isNearerOrHigher = (one: Assigned, other: Assigned) => one.cost < other.cost || (one.cost === other.cost && one.slotsSum > other.slotsSum);

type AssignmentTable = (Assigned | null)[][];

function takeOrSkip(best: AssignmentTable, at: number, tone: number, slot: number, cost: number): Assigned {
  const rest = best[at + 1][tone + 1] as Assigned;
  const taking = { cost: cost + rest.cost, slotsSum: slot + rest.slotsSum, takesThisSlot: true };
  const skipping = best[at + 1][tone];
  return skipping && isNearerOrHigher(skipping, taking) ? { ...skipping, takesThisSlot: false } : taking;
}

function bestAssignments(slots: readonly Slot[], free: readonly number[], group: readonly NoteView[]): AssignmentTable {
  const done: Assigned = { cost: 0, slotsSum: 0, takesThisSlot: false };
  const best: AssignmentTable = Array.from({ length: free.length + 1 }, () => [...Array<null>(group.length).fill(null), done]);
  const enoughSlotsLeft = (at: number, tone: number) => free.length - at >= group.length - tone;
  for (let at = free.length - 1; at >= 0; at--)
    for (let tone = group.length - 1; tone >= 0 && enoughSlotsLeft(at, tone); tone--)
      best[at][tone] = takeOrSkip(best, at, tone, free[at], distance(slots[free[at]], group[tone].pitch));
  return best;
}

function slotsTaken(best: AssignmentTable, free: readonly number[], tones: number): number[] {
  const picked: number[] = [];
  for (let at = 0; picked.length < tones; at++) if (best[at][picked.length]?.takesThisSlot) picked.push(free[at]);
  return picked;
}

export function nearestSlots(slots: readonly Slot[], free: readonly number[], group: readonly NoteView[]): number[] {
  const best = bestAssignments(slots, free, group);
  return best[0][0] ? slotsTaken(best, free, group.length) : [];
}

const holding = (slot: Slot, tick: number) => {
  const current = slot.notes.at(-1);
  return current !== undefined && current.endTick > tick;
};

const nearestNew = (slot: Slot, group: readonly NoteView[]) => Math.min(...group.map((note) => distance(slot, note.pitch)));

function cutNearest(slots: readonly Slot[], held: readonly number[], group: readonly NoteView[], count: number, tick: number): number[] {
  const cut = [...held].sort((a, b) => nearestNew(slots[a], group) - nearestNew(slots[b], group) || a - b).slice(0, count);
  for (const slot of cut) slots[slot].notes[slots[slot].notes.length - 1].endTick = tick;
  return cut;
}

function slotsOf(notes: readonly NoteView[]): Slot[] {
  const groups = groupedByStart(notes);
  const slots: Slot[] = Array.from({ length: Math.max(0, ...groups.map((group) => group.length)) }, () => ({ notes: [] }));
  for (const group of groups) {
    const tick = group[0].startTick;
    const held = slots.flatMap((slot, at) => (holding(slot, tick) ? [at] : []));
    const open = slots.flatMap((_, at) => (held.includes(at) ? [] : [at]));
    const free = [...open, ...cutNearest(slots, held, group, Math.max(0, group.length - open.length), tick)].sort((a, b) => a - b);
    nearestSlots(slots, free, group).forEach((slot, at) => slots[slot].notes.push({ note: group[at], endTick: group[at].startTick + group[at].durationTicks }));
  }
  return slots;
}

interface Line {
  notes: VoiceNote[];
  inOctaves: boolean;
}

const doubles = (upper: readonly VoiceNote[], lower: readonly VoiceNote[]) =>
  upper.length === lower.length &&
  upper.every(({ note }, at) => note.startTick === lower[at].note.startTick && (note.pitch - lower[at].note.pitch) % OCTAVE === 0);

function linesOf(fromTheTop: readonly Slot[]): Line[] {
  const lines: Line[] = [];
  for (const { notes } of fromTheTop) {
    const above = lines.at(-1);
    if (above && doubles(above.notes, notes)) above.inOctaves = true;
    else lines.push({ notes, inOctaves: false });
  }
  return lines;
}

const lineName = (track: string, at: number, lines: readonly Line[]) => {
  const parts = [...(lines.length === 1 ? [] : [partName(at, lines.length)]), ...(lines[at].inOctaves ? ["in octaves"] : [])];
  return parts.length === 0 ? track : `${track} (${parts.join(", ")})`;
};

function voicesOfTrack({ id, name, notes }: TrackNotes): Voice[] {
  const lines = linesOf(slotsOf(notes).reverse());
  return lines.map((line, at) => ({ name: lineName(name, at, lines), trackId: id, notes: line.notes }));
}

const averagePitch = (voice: Voice) => sum(voice.notes.map((each) => each.note.pitch)) / voice.notes.length;

export const voicesOf = (tracks: readonly TrackNotes[]): Voice[] =>
  tracks
    .flatMap(voicesOfTrack)
    .filter((voice) => voice.notes.length > 0)
    .sort((a, b) => averagePitch(b) - averagePitch(a));
