import type { NoteView, TrackView } from "../../bridge";
import { clipOverBars, track } from "../../testing/fakeBridge";
import { BAR, BEAT, KEYS, MIXED_TRACKS, song, sceneOf } from "../sceneParts";

const COPIES = 6;
const BARS = 64;
const SIXTEENTH = BEAT / 4;
const SIXTEENTHS = (BARS * BAR) / SIXTEENTH;
const CHORD = [57, 60, 64];

const copiedId = (id: number, take: number) => id + 1000 * take;

const THIRTY_TRACKS: TrackView[] = Array.from({ length: COPIES }, (_, take) =>
  MIXED_TRACKS.map((each) => {
    const named = take === 0 ? each : { ...each, id: copiedId(each.id, take), name: `${each.name} ${take + 1}` };
    return track(named.id, named.name, { sound: each.sound, clips: [clipOverBars(named.id, named.name, 1, BARS, BAR)] });
  }),
).flat();

const velocityAt = (step: number, voice: number) => 30 + ((step * 7 + voice * 23) % 97);

const DENSE_KEYS: NoteView[] = Array.from({ length: SIXTEENTHS }, (_, step) =>
  CHORD.map((pitch, voice) => ({
    clipId: KEYS,
    noteId: 1 + step * CHORD.length + voice,
    trackId: KEYS,
    pitch: pitch + (step % 5),
    startTick: step * SIXTEENTH,
    durationTicks: SIXTEENTH,
    velocity: velocityAt(step, voice),
    lyric: "",
  })),
).flat();

export const shows = `Thirty tracks over ${BARS} bars, with ${DENSE_KEYS.length} notes on Keys, three to every sixteenth at varied velocities: for timing a sweep in the velocity lane on a large track.`;

export const scene = (name: string) => sceneOf(name, song(KEYS, { tracks: THIRTY_TRACKS, notes: DENSE_KEYS, lengthBars: BARS, lengthTicks: BARS * BAR, cycleRange: { startTick: 0, endTick: BARS * BAR } }));
