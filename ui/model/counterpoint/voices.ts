import type { NoteView, TrackId } from "../../bridge";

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

const distance = (slot: Slot, pitch: number) => {
  const last = lastPitch(slot);
  return last === undefined ? 0 : Math.abs(pitch - last);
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

function cutAt(slots: readonly Slot[], tick: number): void {
  for (const slot of slots) {
    const current = slot.notes.at(-1);
    if (current && current.endTick > tick) current.endTick = tick;
  }
}

function slotsOf(notes: readonly NoteView[]): Slot[] {
  const groups = groupedByStart(notes);
  const slots: Slot[] = Array.from({ length: Math.max(0, ...groups.map((group) => group.length)) }, () => ({ notes: [] }));
  for (const group of groups) {
    const tick = group[0].startTick;
    let free = slots.flatMap((slot, at) => (holding(slot, tick) ? [] : [at]));
    if (free.length < group.length) {
      cutAt(slots, tick);
      free = slots.map((_, at) => at);
    }
    nearestSlots(slots, free, group).forEach((slot, at) => slots[slot].notes.push({ note: group[at], endTick: group[at].startTick + group[at].durationTicks }));
  }
  return slots;
}

function voicesOfTrack({ id, name, notes }: TrackNotes): Voice[] {
  const fromTheTop = slotsOf(notes).reverse();
  return fromTheTop.map((slot, at) => ({ name: fromTheTop.length === 1 ? name : `${name} (${partName(at, fromTheTop.length)})`, trackId: id, notes: slot.notes }));
}

const averagePitch = (voice: Voice) => sum(voice.notes.map((each) => each.note.pitch)) / voice.notes.length;

export const voicesOf = (tracks: readonly TrackNotes[]): Voice[] =>
  tracks
    .flatMap(voicesOfTrack)
    .filter((voice) => voice.notes.length > 0)
    .sort((a, b) => averagePitch(b) - averagePitch(a));
