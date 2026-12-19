import { describe, expect, it } from "vitest";
import type { NoteView } from "../../bridge";
import { nearestSlots, voicesOf, type Slot, type TrackNotes } from "./voices";

const BEAT = 480;
let nextId = 1;
const note = (pitch: number, beat: number, beats = 1, trackId = 1): NoteView => ({
  clipId: 1,
  noteId: nextId++,
  trackId,
  pitch,
  startTick: beat * BEAT,
  durationTicks: beats * BEAT,
  velocity: 100,
  lyric: "",
});
const track = (name: string, notes: NoteView[], id = 1): TrackNotes => ({ id, name, notes });
const pitchesOf = (voices: ReturnType<typeof voicesOf>) => Object.fromEntries(voices.map((voice) => [voice.name, voice.notes.map((each) => each.note.pitch)]));

describe("tracks' notes as voices", () => {
  it("keep a melody as one voice named by its track, even when its notes overlap a little", () => {
    const melody = [note(60, 0, 1.1), note(62, 1, 1.1), note(64, 2)];
    expect(pitchesOf(voicesOf([track("Flute", melody)]))).toEqual({ Flute: [60, 62, 64] });
  });

  it("split a track's chords into voices from the top, each chord tone keeping its voice", () => {
    const chords = [note(48, 0), note(55, 0), note(64, 0), note(72, 0), note(53, 1), note(57, 1), note(65, 1), note(72, 1)];
    expect(pitchesOf(voicesOf([track("Choir", chords)]))).toEqual({
      "Choir (soprano)": [72, 72],
      "Choir (alto)": [64, 65],
      "Choir (tenor)": [55, 57],
      "Choir (bass)": [48, 53],
    });
  });

  it("let a moving top line take the top voice while the chord under it holds", () => {
    const notes = [note(48, 0, 4), note(55, 0, 4), note(64, 0), note(65, 1), note(67, 2)];
    expect(pitchesOf(voicesOf([track("Keys", notes)]))).toEqual({ "Keys (top)": [64, 65, 67], "Keys (middle)": [55], "Keys (bottom)": [48] });
  });

  it("order the voices of several tracks top to bottom by their average pitch", () => {
    const voices = voicesOf([track("Bass", [note(40, 0, 1, 2), note(43, 1, 1, 2)], 2), track("Lead", [note(72, 0), note(74, 1)])]);
    expect(voices.map((voice) => voice.name)).toEqual(["Lead", "Bass"]);
  });

  it("name parts upper and lower for two, and by place from the top past four", () => {
    expect(voicesOf([track("Pad", [note(60, 0), note(67, 0)])]).map((voice) => voice.name)).toEqual(["Pad (upper)", "Pad (lower)"]);
    const five = [60, 64, 67, 70, 74].map((pitch) => note(pitch, 0));
    expect(voicesOf([track("Pad", five)]).map((voice) => voice.name)).toEqual([1, 2, 3, 4, 5].map((at) => `Pad (voice ${at} from the top)`));
  });

  it("keep a melody in its voice when it plays one two-note chord", () => {
    const notes = [60, 62, 64, 65, 67].map((pitch, beat) => note(pitch, beat));
    const voices = voicesOf([track("Lead", [...notes, note(60, 5), note(67, 5)])]);
    expect(pitchesOf(voices)).toEqual({ "Lead (upper)": [60, 62, 64, 65, 67, 67], "Lead (lower)": [60] });
  });

  it("cut only the held notes nearest the new ones, so a pedalled accompaniment leaves the held melody alone", () => {
    const melody = note(72, 0, 4);
    const broken = [48, 55, 52, 55].map((pitch, beat) => note(pitch, beat, 4));
    const voices = voicesOf([track("Piano", [melody, broken[0], broken[1], broken[2], broken[3]])]);
    expect(pitchesOf(voices)["Piano (upper)"]).toEqual([72]);
  });

  it("hear a line doubled in octaves as one voice", () => {
    const doubled = [60, 62, 64].flatMap((pitch, beat) => [note(pitch, beat), note(pitch + 12, beat)]);
    expect(pitchesOf(voicesOf([track("Piano", doubled)]))).toEqual({ "Piano (in octaves)": [72, 74, 76] });
    const overBass = [...doubled, note(48, 0, 3)];
    expect(voicesOf([track("Piano", overBass)]).map((voice) => voice.name)).toEqual(["Piano (upper, in octaves)", "Piano (lower)"]);
  });

  it("cut held notes when a new chord needs every voice", () => {
    const [low, high] = [note(48, 0, 4), note(64, 0, 4)];
    const voices = voicesOf([track("Keys", [low, high, note(50, 1), note(65, 1)])]);
    expect(voices.map((voice) => voice.notes.map((each) => each.endTick))).toEqual([
      [BEAT, 2 * BEAT],
      [BEAT, 2 * BEAT],
    ]);
  });

  it("assign a chord of 40 notes and then one of 20 within a second", () => {
    const chord = (size: number, beat: number) => Array.from({ length: size }, (_, at) => note(20 + 2 * at, beat));
    const started = performance.now();
    const voices = voicesOf([track("Cluster", [...chord(40, 0), ...chord(20, 1)])]);
    expect(performance.now() - started).toBeLessThan(1000);
    expect(voices).toHaveLength(40);
  });
});

function* everyChoice(from: readonly number[], count: number): Generator<number[]> {
  if (count === 0) {
    yield [];
    return;
  }
  for (let at = 0; at <= from.length - count; at++) for (const rest of everyChoice(from.slice(at + 1), count - 1)) yield [from[at], ...rest];
}

const total = (values: readonly number[]) => values.reduce((sum, value) => sum + value, 0);

function nearestByTryingEveryChoice(slots: readonly Slot[], free: readonly number[], group: readonly NoteView[]): number[] {
  const away = (slot: Slot, pitch: number) => {
    const last = slot.notes.at(-1)?.note.pitch;
    return last === undefined ? 24 : Math.abs(pitch - last);
  };
  let best: { picked: number[]; cost: number } | null = null;
  for (const picked of everyChoice(free, group.length)) {
    const cost = total(picked.map((slot, at) => away(slots[slot], group[at].pitch)));
    if (!best || cost < best.cost || (cost === best.cost && total(picked) > total(best.picked))) best = { picked, cost };
  }
  return best?.picked ?? [];
}

describe("the slots a chord's notes take", () => {
  it("are those trying every choice would pick: the nearest, then the highest", () => {
    let seed = 14;
    const random = (below: number) => {
      seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
      return seed % below;
    };
    for (let tried = 0; tried < 2_000; tried++) {
      const slots: Slot[] = Array.from({ length: 1 + random(8) }, () => (random(4) === 0 ? { notes: [] } : { notes: [{ note: note(60 + random(4), 0), endTick: 0 }] }));
      const free = slots.map((_, at) => at).filter(() => random(3) !== 0);
      const group = Array.from({ length: random(free.length + 1) }, () => note(60 + random(4), 1)).sort((a, b) => a.pitch - b.pitch);
      expect(nearestSlots(slots, free, group)).toEqual(nearestByTryingEveryChoice(slots, free, group));
    }
  });
});
