import { describe, expect, it } from "vitest";
import type { NoteView, PlaceMark, ProjectView } from "../bridge";
import { emptyProject, track } from "../testing/fakeBridge";
import { placeNamed, placesListed } from "./stressPlaces";

const BEAT = emptyProject.ticksPerBeat;
const BAR = emptyProject.ticksPerBar;

const sung = (noteId: number, lyric: string, startTick: number, trackId = 1): NoteView => ({ clipId: 1, noteId, trackId, pitch: 60, startTick, durationTicks: BEAT, velocity: 100, lyric });

const withNotes = (notes: readonly NoteView[], placeStresses: readonly PlaceMark[] = []): ProjectView => ({
  ...emptyProject,
  tracks: [track(1, "Vocals"), track(2, "Lead Vocals on Top")],
  notes: [...notes],
  placeStresses,
});

const RECORD = [sung(1, "rec", BAR + BEAT), sung(2, "ord", BAR + 2 * BEAT), sung(3, "the sky", 2 * BAR), sung(4, "rec", BAR + BEAT, 2), sung(5, "ord", BAR + 2 * BEAT, 2)];

describe("place marks, listed", () => {
  it("say where each is by bar, beat and track, with its stresses", () => {
    const marked = { trackId: 1, clipId: 1, noteId: 1, language: "en", word: "record", stresses: "10" };

    expect(placesListed(withNotes(RECORD, [marked]))).toEqual([{ mark: marked, stresses: ["primary", "unstressed"], where: "bar 2 beat 2 on Vocals", sungNow: null }]);
  });

  it("say a mark is not in use when its note now sings another word", () => {
    const marked = { trackId: 1, clipId: 1, noteId: 3, language: "en", word: "record", stresses: "10" };

    expect(placesListed(withNotes(RECORD, [marked]))[0].sungNow).toBe("the sky");
  });

  it("leave out a mark whose note or track isn't there", () => {
    const gone = { trackId: 1, clipId: 1, noteId: 9, language: "en", word: "record", stresses: "10" };
    const onAnotherTrack = { trackId: 3, clipId: 1, noteId: 1, language: "en", word: "record", stresses: "10" };

    expect(placesListed(withNotes(RECORD, [gone, onAnotherTrack]))).toEqual([]);
  });
});

describe("a place Claude names", () => {
  it("is the first note of the syllable that starts the word there, on the track named", () => {
    expect(placeNamed(withNotes(RECORD), "bar 2 beat 2 on Vocals", "record")).toEqual({ request: { trackId: 1, clipId: 1, noteId: 1 } });
    expect(placeNamed(withNotes(RECORD), "bar 2 beat 2 on Lead Vocals on Top", "record")).toEqual({ request: { trackId: 2, clipId: 1, noteId: 4 } });
  });

  it.each([
    ["bar 2", "record", 'place must be "" for the whole song'],
    ["bar 2 beat 2 on Drums", "record", 'place names the track "Drums", which isn\'t there'],
    ["bar 2 beat 3 on Vocals", "record", '"record" is not sung starting at bar 2 beat 3 on Vocals'],
    ["bar 2 beat 2 on Vocals", "sky", '"sky" is not sung starting at bar 2 beat 2 on Vocals'],
    ["bar 3 beat 1 on Vocals", "the", '"the" is not sung starting at bar 3 beat 1 on Vocals'],
    ["bar 2 beat 2 on Vocals", "recorder", '"recorder" is not sung starting at bar 2 beat 2 on Vocals'],
  ])("%s for %s is refused, saying why", (text, word, why) => {
    const named = placeNamed(withNotes(RECORD), text, word);
    expect("refusal" in named && named.refusal).toContain(why);
  });
});

describe("a track name more than one track has", () => {
  it("is refused rather than guessed", () => {
    const twins = { ...withNotes(RECORD), tracks: [track(1, "Vocals"), track(2, "Vocals")] };
    const named = placeNamed(twins, "bar 2 beat 2 on Vocals", "record");
    expect("refusal" in named && named.refusal).toContain('more than one track is called');
  });
});
