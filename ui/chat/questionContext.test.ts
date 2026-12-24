import { describe, expect, it } from "vitest";

import { lensBlock, lensOf } from "../model/lenses";
import { cardOf, lyricsContext } from "../model/lyrics";
import { questionContext } from "./questionContext";
import { withContext } from "./systemPrompt";

const told = "Tempo 120 bpm.\nNothing is selected.\n\n";

describe("the context a question is sent with", () => {
  it("adds the Grid step and the bars in view, which the app knows and the core does not, after what the core told", () => {
    expect(questionContext({ told, grid: "1/16", inView: "bars 1 to 4", lyrics: [], tracksSelected: [], strip: "" })).toBe(
      "Tempo 120 bpm.\nNothing is selected.\nThe user's Grid step is 1/16. Their editor has bars 1 to 4 in view.",
    );
  });

  it("says nothing of the bars in view before the editor has said", () => {
    expect(questionContext({ told, grid: "1/8", inView: null, lyrics: [], tracksSelected: [], strip: "" })).toBe(
      "Tempo 120 bpm.\nNothing is selected.\nThe user's Grid step is 1/8.",
    );
  });
});

describe("the tracks selected in the context", () => {
  it("names them when the user has selected several", () => {
    expect(questionContext({ told, grid: "1/8", inView: null, lyrics: [], tracksSelected: ["Kick", "Snare", "Hats"], strip: "" })).toBe(
      'Tempo 120 bpm.\nNothing is selected.\nThe user\'s Grid step is 1/8. They have selected the tracks "Kick", "Snare" and "Hats".',
    );
  });

  it("says nothing more when only the track showing is selected", () => {
    expect(questionContext({ told, grid: "1/8", inView: null, lyrics: [], tracksSelected: ["Kick"], strip: "" })).toBe("Tempo 120 bpm.\nNothing is selected.\nThe user's Grid step is 1/8.");
  });
});

describe("the lyrics in the context", () => {
  const lyrics = [cardOf(1, 0, { title: "Night Line", sections: [{ name: "Chorus", lines: ["Hold on tonight"] }] })];

  it("come after the Grid step", () => {
    expect(questionContext({ told, grid: "1/8", inView: null, lyrics, tracksSelected: [], strip: "" })).toBe(
      `Tempo 120 bpm.\nNothing is selected.\nThe user's Grid step is 1/8.\n${lyricsContext(lyrics)}`,
    );
  });
});

describe("the strip in the context", () => {
  it("comes after the Grid step when the user has changed it", () => {
    const strip = "The strip shows lens; off it: chat.";
    expect(questionContext({ told, grid: "1/8", inView: null, lyrics: [], tracksSelected: [], strip })).toBe(`Tempo 120 bpm.\nNothing is selected.\nThe user's Grid step is 1/8.\n${strip}`);
  });
});

describe("a question as Claude receives it", () => {
  it("is the app's context in a project_context block, then the user's words", () => {
    expect(withContext("  Tempo 120 bpm.\n", "what is here?")).toBe(
      "<project_context>\nTempo 120 bpm.\n</project_context>\n\nwhat is here?",
    );
  });

  it("is the same with no lens picked", () => {
    expect(withContext("Tempo 120 bpm.", "what is here?", "")).toBe("<project_context>\nTempo 120 bpm.\n</project_context>\n\nwhat is here?");
  });

  it("carries a lens block after the project_context block and before the user's words", () => {
    const jazz = lensOf("jazz")!;

    expect(withContext("Tempo 120 bpm.", "what is here?", lensBlock(jazz))).toBe(
      `<project_context>\nTempo 120 bpm.\n</project_context>\n\n${lensBlock(jazz)}\n\nwhat is here?`,
    );
  });
});
