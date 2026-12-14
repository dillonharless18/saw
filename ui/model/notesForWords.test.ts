import { describe, expect, it } from "vitest";

import { wordsOf } from "./lyrics";
import { NO_NOTES_FOR_WORDS, notesForWords } from "./toolRequests";

describe("the words a lyrics card puts on notes", () => {
  it("are each section's lines in order, one line of the song per line, without the section names or title", () => {
    const words = wordsOf({ title: "Song", sections: [{ name: "Verse", lines: ["a b", "c"] }, { name: "Chorus", lines: ["d"] }] });

    expect(words).toBe("a b\nc\nd");
  });
});

describe("the notes a lyrics card's words go onto", () => {
  it("are the selected notes when notes are selected", () => {
    const notes = [{ clipId: 1, noteId: 2 }];

    expect(notesForWords({ notes }, { name: "Lead" }, 8)).toEqual({ request: { notes, track: null, startBar: null, endBar: null } });
  });

  it("are every bar of the track shown when no note is selected, or a clip is", () => {
    const everyBar = { request: { notes: null, track: "Lead", startBar: 1, endBar: 8 } };

    expect(notesForWords({ notes: [] }, { name: "Lead" }, 8)).toEqual(everyBar);
    expect(notesForWords({ clip: 3 }, { name: "Lead" }, 8)).toEqual(everyBar);
  });

  it("are none when no track is shown, and the user is told how to choose them", () => {
    expect(notesForWords({ notes: [] }, undefined, 8)).toEqual({ refusal: NO_NOTES_FOR_WORDS });
  });
});
