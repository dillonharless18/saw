import { describe, expect, it } from "vitest";

import type { NoteView, ProjectView } from "./bridge";
import { emptyProject, PADS, track } from "./testing/fakeBridge";
import { SOUNDS } from "./testing/fakeSounds";
import { countingReads, type CountingReads } from "./testing/countingReads";
import { low, project } from "./testing/rollFixture";
import { changedTracks, firstNotShowing, neighbourOf, showTrack, trackToShowAfter } from "./tracks";

const SYNTH = 1;
const DRUMS = 2;
const BASS = 3;
const note = (trackId: number, noteId: number): NoteView => ({
  clipId: trackId,
  noteId,
  trackId,
  pitch: 40,
  startTick: 0,
  durationTicks: 480,
  velocity: 100, lyric: "",
});
const synthNote = note(SYNTH, 1);
const drumHit = note(DRUMS, 1);
const bassNote = note(BASS, 1);
const strayNote = note(99, 1);
const soundOf = (id: string) => SOUNDS.find((sound) => sound.id === id)!;
const kit: ProjectView = {
  ...emptyProject,
  tracks: [track(SYNTH, "Synth"), track(DRUMS, "Drums", { sound: "drums" }), track(BASS, "Bass", { sound: "bass" })],
  notes: [synthNote, drumHit, bassNote, strayNote],
};

describe("showTrack on an audio track", () => {
  const VOCALS = 4;
  const withVocals: ProjectView = { ...kit, tracks: [...kit.tracks, track(VOCALS, "Vocals", { sound: "audio", clips: [] })] };

  it("shows an audio lane with no notes behind, no pads and no home rows, and only an audio track does", () => {
    const shown = showTrack(withVocals, VOCALS);

    expect(shown.audio).toBe(true);
    expect(shown.behind).toEqual([]);
    expect(shown.pads).toBeNull();
    expect(shown.home).toBeNull();
    expect([SYNTH, DRUMS, BASS].map((id) => showTrack(withVocals, id).audio)).toEqual([false, false, false]);
  });
});

describe("showTrack, at its edges", () => {
  it("falls back to the project's own track when the one wanted is gone, not to the first", () => {
    expect(showTrack({ ...kit, trackId: BASS }, 42).trackId).toBe(BASS);
  });

  it("keeps the project's track id when no track matches either", () => {
    const shown = showTrack({ ...kit, trackId: 7 }, 42);

    expect(shown.trackId).toBe(7);
    expect(shown.project.notes).toEqual([]);
    expect(shown.pads).toBeNull();
    expect(shown.home).toBeNull();
  });

  it("draws behind a track that is not there only the notes of a track that is not there either", () => {
    expect(showTrack({ ...kit, trackId: 7 }, null).behind).toEqual([strayNote]);
  });

  it("draws a kit's hits only behind a kit, pitched notes only behind pitched tracks, and a missing track's behind neither", () => {
    expect(showTrack(kit, DRUMS).behind).toEqual([]);
    expect(showTrack(kit, SYNTH).behind).toEqual([bassNote]);
    expect(showTrack(kit, BASS).behind).toEqual([synthNote]);
  });

  it("gives a kit its pads, and every track the rows of its sound", () => {
    const drums = soundOf("drums");
    const bass = soundOf("bass");

    expect(showTrack(kit, DRUMS).pads).toEqual(PADS);
    expect(showTrack(kit, DRUMS).home).toEqual({ lowPitch: drums.lowPitch, highPitch: drums.highPitch });
    expect(showTrack(kit, BASS).pads).toBeNull();
    expect(showTrack(kit, BASS).home).toEqual({ lowPitch: bass.lowPitch, highPitch: bass.highPitch });
  });

  it("gives a track whose sound is not listed no rows of its own, and draws behind it only notes of tracks so unlisted", () => {
    const odd: ProjectView = { ...kit, tracks: [...kit.tracks, track(4, "Odd", { sound: "theremin" as never })] };
    const shown = showTrack(odd, 4);

    expect(shown.home).toBeNull();
    expect(shown.pads).toBeNull();
    expect(shown.behind).toEqual([strayNote]);
  });

  it("draws nothing behind when the project shows no other tracks, even for a track not there", () => {
    expect(showTrack({ ...kit, othersShown: false, trackId: 7 }, null).behind).toEqual([]);
  });

  it("hands over the clips of the track showing, and none for a track not there", () => {
    const synthClip = { id: 5, name: "Synth", startTick: 0, lengthTicks: 3_840, endTick: 3_840, offsetTicks: 0, loopEndTick: 3_840, kind: "midi" as const, waveform: null, audioReachTick: null, fades: null, crossfade: null };
    const bassClip = { ...synthClip, id: 6 };
    const clipped: ProjectView = {
      ...kit,
      tracks: kit.tracks.map((t) => ({ ...t, clips: t.id === SYNTH ? [synthClip] : t.id === BASS ? [bassClip] : [] })),
    };

    expect(showTrack(clipped, SYNTH).clips).toEqual([synthClip]);
    expect(showTrack(clipped, BASS).clips).toEqual([bassClip]);
    expect(showTrack({ ...clipped, trackId: 7 }, null).clips).toEqual([]);
  });
});

const onTracks = (...ids: number[]): ProjectView => ({ ...project, tracks: ids.map((id) => track(id, `Track ${id}`)) });
const withNoteOn = (whole: ProjectView, trackId: number): ProjectView => ({
  ...whole,
  notes: [...whole.notes, { ...low, clipId: 9, noteId: 9, trackId }],
});

describe("a track to bring into view", () => {
  it("is the first of them unless one of them is showing", () => {
    expect(firstNotShowing([2, 3], 1)).toBe(2);
    expect(firstNotShowing([2, 3], 3)).toBeNull();
    expect(firstNotShowing([2, 3], null)).toBe(2);
    expect(firstNotShowing([], 1)).toBeNull();
  });
});

describe("the track shown after a change", () => {
  it("is another track whose notes changed, when the showing one's did not", () => {
    const was = onTracks(1, 2);
    expect(trackToShowAfter(was, withNoteOn(was, 2), 1, false)).toBe(2);
  });

  it("stays put when the showing track's notes changed", () => {
    const was = onTracks(1, 2);
    expect(trackToShowAfter(was, withNoteOn(was, 1), 1, false)).toBeNull();
  });

  it("is the one after a deleted track, or before it when the step that made it was undone", () => {
    const was = onTracks(1, 2, 3);
    expect(trackToShowAfter(was, onTracks(1, 3), 2, false)).toBe(3);
    expect(trackToShowAfter(was, onTracks(1, 3), 2, true)).toBe(1);
  });

  it("is the nearest one left on the side asked for, then the nearest on the other side", () => {
    const was = onTracks(1, 2, 3, 4, 5);
    expect(neighbourOf(was, onTracks(1, 5), 3)).toBe(5);
    expect(neighbourOf(was, onTracks(1, 5), 3, "before")).toBe(1);
    expect(neighbourOf(was, onTracks(1, 2), 3)).toBe(2);
    expect(neighbourOf(was, onTracks(4, 5), 3, "before")).toBe(4);
  });

  it("is none when no other track is left", () => {
    expect(neighbourOf(onTracks(1, 2), onTracks(), 1)).toBeNull();
    expect(neighbourOf(onTracks(1, 2), onTracks(), 2, "before")).toBeNull();
  });

  it("is a track that has appeared, before anything else", () => {
    const was = onTracks(1, 2);
    expect(trackToShowAfter(was, withNoteOn(onTracks(1, 2, 3), 2), 1, false)).toBe(3);
  });
});

describe("the tracks whose notes changed", () => {
  it("counts a track whose notes changed order, and a deleted track that held notes, and keeps the order the tracks are listed in", () => {
    const was: ProjectView = { ...onTracks(1, 2, 3), notes: [note(1, 1), note(1, 2), note(3, 1)] };
    const now: ProjectView = { ...onTracks(2, 1), notes: [note(1, 2), note(1, 1), note(2, 1)] };

    expect(changedTracks(was, now)).toEqual([2, 1, 3]);
  });

  it("leaves out a track whose notes are the same, and notes of a track in neither project", () => {
    const was: ProjectView = { ...onTracks(1, 2), notes: [note(1, 1), note(9, 1)] };
    const now: ProjectView = { ...onTracks(1, 2), notes: [note(1, 1), note(9, 2)] };

    expect(changedTracks(was, now)).toEqual([]);
  });
});

describe("a crowded project", () => {
  const MANY_TRACKS = 1_000;
  const MANY_NOTES = 20_000;
  const READS_PER_NOTE = 100;
  const crowded = (trackCount: number, noteCount: number): ProjectView => {
    const tracks = Array.from({ length: trackCount }, (_, n) => track(n + 1, `Track ${n + 1}`));
    const notes = Array.from({ length: noteCount }, (_, n) => note(trackCount - 1 - (n % 2), n + 1));
    return { ...emptyProject, tracks, notes, trackId: 1 };
  };
  const watchedIn = ({ watch }: CountingReads, project: ProjectView): ProjectView => ({
    ...project,
    tracks: watch(project.tracks.map(watch)),
    notes: watch(project.notes.map(watch)),
  });
  const readsWith = (noteCount: number, work: (was: ProjectView, now: ProjectView) => void): number => {
    const plain = crowded(MANY_TRACKS, noteCount);
    const counter = countingReads();
    const was = watchedIn(counter, plain);
    const now = watchedIn(counter, { ...plain, notes: [...plain.notes, note(MANY_TRACKS, noteCount + 1)] });
    work(was, now);
    return counter.reads();
  };
  const readsPerAddedNote = (work: (was: ProjectView, now: ProjectView) => void): number =>
    (readsWith(MANY_NOTES, work) - readsWith(MANY_NOTES / 2, work)) / (MANY_NOTES / 2);

  it("is shown, and the track to show after an edit found", () => {
    const was = crowded(MANY_TRACKS, MANY_NOTES);
    const now: ProjectView = { ...was, notes: [...was.notes, note(MANY_TRACKS, MANY_NOTES + 1)] };

    expect(showTrack(was, 1).behind).toHaveLength(MANY_NOTES);
    expect(trackToShowAfter(was, now, 1, false)).toBe(MANY_TRACKS);
  });

  it("reads each more note a fixed number of times, however many tracks there are", () => {
    expect(readsPerAddedNote((was) => showTrack(was, 1))).toBeLessThan(READS_PER_NOTE);
    expect(readsPerAddedNote((was, now) => trackToShowAfter(was, now, 1, false))).toBeLessThan(READS_PER_NOTE);
  });
});
