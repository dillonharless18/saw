import { describe, expect, it } from "vitest";

import type { TaughtHitView, TaughtSoundView, TaughtView } from "../bridge";
import { recordingAdded, recordingsOf, removeQuestion, soundsOnlyIn, TAUGHT_BEFORE_RECORDINGS } from "./recordings";

const at = (phrase: number | null, ...seconds: number[]): TaughtHitView[] => seconds.map((each) => ({ phrase, seconds: phrase === null ? null : each }));
const sound = (id: number, pad: string, colour: number, hits: TaughtHitView[], name: string | null = null): TaughtSoundView => ({ id, pad, colour, name, hits });
const view = (...sounds: TaughtSoundView[]): TaughtView => ({ sounds, pads: ["kick", "snare", "closed hat", "open hat"], refused: null });

describe("the recordings taught", () => {
  it("are listed oldest first, named by order, the hits taught before recordings were kept apart one group ahead of them", () => {
    const sounds = [sound(0, "kick", 0, [...at(3, 0.1, 0.5), ...at(null, 0, 0), ...at(1, 0.2)]), sound(1, "snare", 1, at(3, 0.3))];

    const recordings = recordingsOf(sounds);

    expect(recordings.map((each) => [each.key, each.name, each.hits.length])).toEqual([
      [null, TAUGHT_BEFORE_RECORDINGS, 2],
      [1, "Recording 1", 1],
      [3, "Recording 2", 3],
    ]);
  });

  it("each place their own hits on a line of their own, in time, keeping which hit of its sound each is", () => {
    const sounds = [sound(0, "kick", 0, [...at(0, 5.0), ...at(1, 2.0, 2.5)]), sound(1, "snare", 1, at(1, 2.25))];

    const [, second] = recordingsOf(sounds);

    expect(second.hits.map((each) => [each.sound.id, each.hit])).toEqual([
      [0, 1],
      [1, 0],
      [0, 2],
    ]);
    expect(second.hits[0].seconds).toBeLessThan(0.5);
    expect(second.hits[2].seconds - second.hits[0].seconds).toBeCloseTo(0.5);
    expect(second.length).toBeGreaterThan(second.hits[2].seconds);
  });

  it("know which sounds would be left with no hits if one were removed", () => {
    const sounds = [sound(0, "kick", 0, [...at(0, 0.1), ...at(1, 0.1)]), sound(1, "snare", 1, at(1, 0.2)), sound(2, "open hat", 2, at(null, 0))];

    expect(soundsOnlyIn(sounds, 1).map((each) => each.id)).toEqual([1]);
    expect(soundsOnlyIn(sounds, null).map((each) => each.id)).toEqual([2]);
    expect(soundsOnlyIn(sounds, 0)).toEqual([]);
  });
});

describe("the question before a recording is removed", () => {
  it("says what goes and that the other recordings stay", () => {
    const sounds = [sound(0, "kick", 0, [...at(0, 0.1), ...at(1, 0.1, 0.2)])];

    expect(removeQuestion(sounds, recordingsOf(sounds)[1])).toBe("Remove Recording 2? SAW forgets its 2 hits and their clips. Your other recordings stay as they are.");
  });

  it("names each sound that goes with it", () => {
    const sounds = [sound(0, "kick", 0, [...at(0, 0.1), ...at(1, 0.1)]), sound(1, "snare", 1, at(1, 0.2)), sound(2, "open hat", 4, at(1, 0.3), "pencil tap")];

    expect(removeQuestion(sounds, recordingsOf(sounds)[1])).toBe(
      "Remove Recording 2? SAW forgets its 3 hits and their clips. Your other recordings stay as they are. Snare · orange and pencil tap have no other hits, so they go too.",
    );
    expect(removeQuestion(sounds.slice(0, 2), recordingsOf(sounds.slice(0, 2))[1])).toMatch(/ Snare · orange has no other hits, so it goes too\.$/);
  });

  it("calls the hits with no recording, taught from a take or before recordings were kept apart, by what they are", () => {
    const sounds = [sound(0, "kick", 0, [...at(null, 0), ...at(0, 0.1)])];

    expect(removeQuestion(sounds, recordingsOf(sounds)[0])).toMatch(/^Remove the hits taught from a take, or before SAW kept recordings apart\? SAW forgets its 1 hit /);
  });
});

describe("the line after Stop", () => {
  const before = view(sound(0, "kick", 0, at(0, 0.1, 0.4)), sound(1, "closed hat", 1, at(0, 0.2)));

  it("says how many hits joined which sounds, which sound is new, and that nothing taught before changed", () => {
    const after = view(sound(0, "kick", 0, [...at(0, 0.1, 0.4), ...at(1, 0.1, 0.3, 0.5)]), sound(1, "closed hat", 1, [...at(0, 0.2), ...at(1, 0.2, 0.4)]), sound(2, "open hat", 2, at(1, 0.6, 0.7)));

    expect(recordingAdded(before, after)).toBe("Added 7 hits: 3 to Kick · blue, 2 to Closed hat · orange, and 2 as a new sound, Open hat · green. Nothing you taught before changed.");
  });

  it("names a recording that all went to one drum's sound in one breath", () => {
    const joined = view(sound(0, "kick", 0, [...at(0, 0.1, 0.4), ...at(1, 0.1, 0.3)]), before.sounds[1]);
    const anew = view(...before.sounds, sound(2, "high tom", 2, at(1, 0.1), "pencil tap"));

    expect(recordingAdded(before, joined)).toBe("Added 2 hits to Kick · blue. Nothing you taught before changed.");
    expect(recordingAdded(before, anew)).toBe("Added 1 hit as a new sound, pencil tap. Nothing you taught before changed.");
  });

  it("joins two parts with and alone", () => {
    const after = view(sound(0, "kick", 0, [...at(0, 0.1, 0.4), ...at(1, 0.1)]), sound(1, "closed hat", 1, [...at(0, 0.2), ...at(1, 0.2)]));

    expect(recordingAdded(before, after)).toBe("Added 2 hits: 1 to Kick · blue and 1 to Closed hat · orange. Nothing you taught before changed.");
  });

  it("says nothing when no new recording was taught", () => {
    expect(recordingAdded(before, before)).toBeNull();
    expect(recordingAdded(view(), view())).toBeNull();
  });

  it("counts every sound as new when nothing was taught before", () => {
    expect(recordingAdded(null, before)).toBe("Added 3 hits: 2 as a new sound, Kick · blue and 1 as a new sound, Closed hat · orange. Nothing you taught before changed.");
  });
});
