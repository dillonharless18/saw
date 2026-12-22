import { describe, expect, it } from "vitest";

import { emptyProject } from "../testing/fakeBridge";
import { lensChangesRequest, lensChangesWorded, MOST_CHANGES_LISTED } from "./lensChanges";
import { lensPreview } from "./lensPreview";
import { lensBlock, lensOf } from "./lenses";

describe("what Claude says a lens would change", () => {
  it("keeps only the answer's list, as a list, at most six lines, under a heading that says nothing changed", () => {
    const answer = ["Sure:", ...Array.from({ length: 8 }, (_, at) => `${at + 1}. change ${at + 1}`), "That's all."].join("\n");

    expect(lensChangesWorded("Metal", answer).split("\n")).toEqual([
      "What Metal would change, as Claude reads your song (nothing has changed):",
      ...Array.from({ length: MOST_CHANGES_LISTED }, (_, at) => `- change ${at + 1}`),
    ]);
  });

  it("shows an answer with no list as it came", () => {
    expect(lensChangesWorded("Jazz", "  Swing the 8ths on Keys. ")).toBe("What Jazz would change, as Claude reads your song (nothing has changed):\nSwing the 8ths on Keys.");
  });

  it("is asked with the song's context, the lens's block and SAW's preview, and no tools", () => {
    const metal = lensOf("metal")!;
    const request = lensChangesRequest("Tempo: 72 bpm\n", metal, lensPreview({ ...emptyProject, tempoBpm: 72 }, "metal"));

    expect(request.tools).toEqual([]);
    expect(request.messages).toHaveLength(1);
    const [message] = request.messages;
    expect(message.role === "user" && message.text).toBe(
      `<project_context>\nTempo: 72 bpm\n</project_context>\n\n${lensBlock(metal)}\n\nWhat the app worked out from the song under this lens:\n` +
        "- No notes to check voice leading on yet.\n- Galant schemata: not offered.\n" +
        "- Your song is at 72 bpm; this groove runs at 160 bpm or more: picking it leaves your tempo as it is, and Claude may suggest another.\n\n" +
        "What would you change in this song under this lens?",
    );
  });
});
