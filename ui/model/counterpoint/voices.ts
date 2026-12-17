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

interface Slot {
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

function* choices(from: readonly number[], count: number): Generator<number[]> {
  if (count === 0) {
    yield [];
    return;
  }
  for (let at = 0; at <= from.length - count; at++) for (const rest of choices(from.slice(at + 1), count - 1)) yield [from[at], ...rest];
}

const lastPitch = (slot: Slot) => slot.notes.at(-1)?.note.pitch;

const OPENING_A_VOICE = 24;

const distance = (slot: Slot, pitch: number) => {
  const last = lastPitch(slot);
  return last === undefined ? OPENING_A_VOICE : Math.abs(pitch - last);
};

const sum = (values: readonly number[]) => values.reduce((total, value) => total + value, 0);

function nearestSlots(slots: readonly Slot[], free: readonly number[], group: readonly NoteView[]): number[] {
  let best: { picked: number[]; cost: number } | null = null;
  for (const picked of choices(free, group.length)) {
    const cost = sum(picked.map((slot, at) => distance(slots[slot], group[at].pitch)));
    if (!best || cost < best.cost || (cost === best.cost && sum(picked) > sum(best.picked))) best = { picked, cost };
  }
  return best?.picked ?? [];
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
