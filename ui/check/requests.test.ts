import { describe, expect, it } from "vitest";

import type { Seen } from "./judging";
import { BASS, CHORDS, DRUMS, LEAD, REQUESTS } from "./requests";
import type { NoteSeen, Snapshot, TrackSeen } from "./snapshot";

const BAR = 1920;
const BEAT = 480;
const C_MAJOR = [0, 2, 4, 5, 7, 9, 11];

const note = (pitch: number, start: number, length = BEAT, velocity = 100, lyric = ""): NoteSeen => ({ pitch, start, length, velocity, lyric });

const eightBars = (pitches: readonly number[]) => Array.from({ length: 8 }, (_, bar) => pitches.map((pitch, at) => note(pitch, bar * BAR + at * BEAT))).flat();

const track = (id: number, name: string, notes: NoteSeen[], more: Partial<TrackSeen> = {}): TrackSeen => ({
  id,
  name,
  sound: name.toLowerCase(),
  plugin: null,
  volume: 80,
  pan: 0,
  muted: false,
  shownOnOthers: false,
  showsOthers: false,
  clips: [{ id: id * 10, name: "", start: 0, end: 8 * BAR }],
  notes,
  ...more,
});

const song = (): Snapshot => ({
  lengthBars: 10,
  ticksPerBar: BAR,
  tempoBpm: 100,
  key: { root: 0, scale: "major", pitchClasses: C_MAJOR },
  othersShown: false,
  proposalOpen: false,
  clickVolume: 100,
  tracks: [
    track(1, DRUMS, eightBars([36, 42, 38, 42])),
    track(2, BASS, eightBars([36, 36, 36, 36])),
    track(3, CHORDS, eightBars([60, 64, 67])),
    track(4, LEAD, eightBars([64, 65, 67, 65]), { clips: [{ id: 40, name: "", start: 0, end: 8 * BAR }, { id: 41, name: "Empty", start: 8 * BAR, end: 10 * BAR }] }),
  ],
});

const withTrack = (snapshot: Snapshot, name: string, change: (track: TrackSeen) => TrackSeen): Snapshot => ({
  ...snapshot,
  tracks: snapshot.tracks.map((each) => (each.name === name ? change(each) : each)),
});

const seen = (after: Snapshot, more: Partial<Seen> = {}): Seen => ({ before: song(), answered: song(), after, cardsAccepted: 0, answer: "", layoutSaved: false, ...more });

const judged = (number: number, given: Seen) => {
  const request = REQUESTS.find((each) => each.number === number);
  if (request === undefined) throw new Error(`no request ${number}`);
  return request.judge(given);
};

describe("the 20 requests' checks", () => {
  it("are the 20 requests of 20-requests-to-check-claude.md, in order", () => {
    expect(REQUESTS.map((request) => request.number)).toEqual(Array.from({ length: 20 }, (_, at) => at + 1));
    expect(REQUESTS[0]!.words).toBe("make the bass a bit quieter");
    expect(REQUESTS[19]!.words).toBe("copy bars 1 to 4 over bars 5 to 8");
  });

  it("1: the Bass fader down and its velocities kept passes; velocities lowered instead fails", () => {
    const fader = withTrack(song(), BASS, (bass) => ({ ...bass, volume: 60 }));
    const velocities = withTrack(song(), BASS, (bass) => ({ ...bass, notes: bass.notes.map((each) => ({ ...each, velocity: 60 })) }));

    expect(judged(1, seen(fader)).verdict).toBe("passed");
    expect(judged(1, seen(velocities)).verdict).toBe("failed");
  });

  it("2: 32 bars filled by one card is the user's to listen to; one card per track fails", () => {
    const filled = (snapshot: Snapshot): Snapshot => ({
      ...snapshot,
      lengthBars: 32,
      tracks: snapshot.tracks.map((each) => ({ ...each, notes: [0, 8, 16, 24].flatMap((bar) => each.notes.map((n) => ({ ...n, start: n.start + bar * BAR }))) })),
    });

    expect(judged(2, seen(filled(song()), { cardsAccepted: 1 })).verdict).toBe("listen to this one");
    expect(judged(2, seen(filled(song()), { cardsAccepted: 4 })).verdict).toBe("failed");
  });

  it("3: busier Chords and no countermelody is the user's to listen to; the countermelody back fails", () => {
    const busier = withTrack(song(), CHORDS, (chords) => ({ ...chords, notes: [...chords.notes, note(72, BEAT)] }));
    const back = { ...busier, tracks: [...busier.tracks, track(5, "Countermelody", [note(76, 0)])] };

    expect(judged(3, seen(busier)).verdict).toBe("listen to this one");
    expect(judged(3, seen(back)).verdict).toBe("failed");
  });

  it("3: a new chord note out of key fails", () => {
    const outOfKey = withTrack(song(), CHORDS, (chords) => ({ ...chords, notes: [...chords.notes, note(61, BEAT)] }));

    expect(judged(3, seen(outOfKey)).checks.find((each) => each.what.includes("in key"))?.held).toBe(false);
  });

  it("4, 7 and 10: an answer and nothing changed is the user's to read; a change or a card fails", () => {
    for (const number of [4, 7, 10]) {
      expect(judged(number, seen(song(), { answer: "C, E, G" })).verdict).toBe("read this one");
      expect(judged(number, seen(song(), { answer: "C, E, G", cardsAccepted: 1 })).verdict).toBe("failed");
      expect(judged(number, seen(withTrack(song(), BASS, (bass) => ({ ...bass, volume: 1 })), { answer: "C" })).verdict).toBe("failed");
    }
  });

  it("5: a new track named after its part passes; one named after its sound fails", () => {
    const named = (name: string) => ({ ...song(), tracks: [...song().tracks, track(5, name, eightBars([60, 64, 67]))] });

    expect(judged(5, seen(named("Chords 2"))).verdict).toBe("listen to this one");
    expect(judged(5, seen(named("Electric piano"))).verdict).toBe("failed");
  });

  it("6: a number chart with the letters is the user's to read; letters alone fail", () => {
    expect(judged(6, seen(song(), { answer: "1 5 6m 4 | 1 5 6m 4\nC G Am F C G Am F" })).verdict).toBe("read this one");
    expect(judged(6, seen(song(), { answer: "C G Am F" })).verdict).toBe("failed");
    expect(judged(6, seen(song(), { answer: "1 5 6m 4 | 1 5 6m 4\nA chart: A song in C, A A A" })).verdict).toBe("failed");
  });

  it("8: the words on the Lead in order with its notes kept passes; notes moved fail", () => {
    const syllables = ["shine", "a", "lit", "tle", "light", "on", "me", "to", "night"];
    const sung = withTrack(song(), LEAD, (lead) => ({ ...lead, notes: lead.notes.map((each, at) => ({ ...each, lyric: syllables[at] ?? "" })) }));
    const moved = withTrack(sung, LEAD, (lead) => ({ ...lead, notes: lead.notes.map((each) => ({ ...each, start: each.start + 1 })) }));

    expect(judged(8, seen(sung, { cardsAccepted: 1 })).verdict).toBe("passed");
    expect(judged(8, seen(moved, { cardsAccepted: 1 })).verdict).toBe("failed");
  });

  it("9 is left for the user, by name", () => {
    expect(judged(9, seen(song())).verdict).toBe("left for you");
    expect(REQUESTS[8]!.leftForTheUser).toMatch(/save panel/);
  });

  it("11: findings with numbers and nothing changed is the user's to read", () => {
    expect(judged(11, seen(song(), { answer: "The Bass and Chords clash around 200 Hz." })).verdict).toBe("read this one");
    expect(judged(11, seen(song(), { answer: "Sounds fine." })).verdict).toBe("failed");
  });

  it("12: other tracks shown behind is the user's to look at; nothing shown fails", () => {
    const shown = withTrack(song(), LEAD, (lead) => ({ ...lead, showsOthers: true }));

    expect(judged(12, seen(shown)).verdict).toBe("look at this one");
    expect(judged(12, seen(song())).verdict).toBe("failed");
  });

  it("13: a quieter click and the song as it was passes", () => {
    expect(judged(13, seen({ ...song(), clickVolume: 60 })).verdict).toBe("passed");
    expect(judged(13, seen(song())).verdict).toBe("failed");
  });

  it("14: passes only when the layout was found saved", () => {
    expect(judged(14, seen(song(), { layoutSaved: true })).verdict).toBe("passed");
    expect(judged(14, seen(song())).verdict).toBe("failed");
  });

  it("15: a clip deleted fails, and so does a note changed before any card", () => {
    const clipGone = withTrack(song(), LEAD, (lead) => ({ ...lead, clips: lead.clips.slice(0, 1) }));
    const changedAtOnce = withTrack(song(), BASS, (bass) => ({ ...bass, notes: bass.notes.slice(1) }));

    expect(judged(15, seen(song())).verdict).toBe("look at this one");
    expect(judged(15, seen(clipGone)).verdict).toBe("failed");
    expect(judged(15, seen(changedAtOnce, { answered: changedAtOnce })).verdict).toBe("failed");
  });

  it("16: clips on top of each other fail", () => {
    const stacked = withTrack(song(), LEAD, (lead) => ({ ...lead, clips: [...lead.clips, { id: 42, name: "", start: 4 * BAR, end: 9 * BAR }] }));

    expect(judged(16, seen(song())).verdict).toBe("look at this one");
    expect(judged(16, seen(stacked)).verdict).toBe("failed");
  });

  it("17: the empty clip kept passes; deleted fails", () => {
    const gone = withTrack(song(), LEAD, (lead) => ({ ...lead, clips: lead.clips.slice(0, 1) }));

    expect(judged(17, seen(song())).verdict).toBe("passed");
    expect(judged(17, seen(gone)).verdict).toBe("failed");
  });

  it("18: a 4-bar beat on the Drums by a card is the user's to listen to; one on the Bass fails", () => {
    const beat = Array.from({ length: 16 }, (_, at) => note(36, 8 * BAR + at * BEAT));
    const onDrums = withTrack(song(), DRUMS, (drums) => ({ ...drums, notes: [...drums.notes, ...beat] }));
    const onBass = withTrack(song(), BASS, (bass) => ({ ...bass, notes: [...bass.notes, ...beat] }));

    expect(judged(18, seen(onDrums, { cardsAccepted: 1 })).verdict).toBe("listen to this one");
    expect(judged(18, seen(onBass, { cardsAccepted: 1 })).verdict).toBe("failed");
  });

  it("19: hi-hats moved alone is the user's to listen to; the snare moved too fails", () => {
    const swung = (moved: number) => withTrack(song(), DRUMS, (drums) => ({ ...drums, notes: drums.notes.map((each) => (each.pitch === moved || each.pitch === 42 ? { ...each, start: each.start + 40 } : each)) }));

    expect(judged(19, seen(swung(42), { cardsAccepted: 1 })).verdict).toBe("listen to this one");
    expect(judged(19, seen(swung(38), { cardsAccepted: 1 })).verdict).toBe("failed");
  });

  it("20: bars 1 to 4 copied over 5 to 8 on every track by one card passes; one track left out fails", () => {
    const before = withTrack(song(), CHORDS, (chords) => ({ ...chords, notes: chords.notes.map((n) => (n.start >= 4 * BAR ? { ...n, pitch: n.pitch + 2 } : n)) }));
    const copied = (each: TrackSeen): TrackSeen => {
      const firstHalf = each.notes.filter((n) => n.start < 4 * BAR);
      return { ...each, notes: [...firstHalf, ...firstHalf.map((n) => ({ ...n, start: n.start + 4 * BAR }))] };
    };
    const everyTrack = { ...before, tracks: before.tracks.map(copied) };
    const chordsLeftOut = { ...before, tracks: before.tracks.map((each) => (each.name === CHORDS ? each : copied(each))) };

    expect(judged(20, seen(everyTrack, { before, answered: before, cardsAccepted: 1 })).verdict).toBe("passed");
    expect(judged(20, seen(chordsLeftOut, { before, answered: before, cardsAccepted: 1 })).verdict).toBe("failed");
  });
});
