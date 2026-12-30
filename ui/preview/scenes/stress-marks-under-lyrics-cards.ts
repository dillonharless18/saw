import type { ToolCall } from "../../model/provider";
import { asks } from "../../testing/scriptedProvider";
import { scene as stressMarks } from "./stress-marks";

const lyricsCard = (id: string, title: string, line: string): ToolCall => ({
  id,
  name: "propose_lyrics",
  input: { title, sections: [{ name: "Verse", lines: [line] }], written_by: "claude" },
});

export const shows =
  "The `stress-marks` scene with two lyrics cards Claude wrote, Night Line and Day Line, listed under Lyrics above Your stress marks: the cards' full-width buttons and the stress mark entries side by side.";

export const scene = (name: string) => {
  const marked = stressMarks(name);
  return { ...marked, scripts: [asks(lyricsCard("preview-night", "Night Line", "Late train home")), asks(lyricsCard("preview-day", "Day Line", "Morning bus")), ...marked.scripts] };
};
