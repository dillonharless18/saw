import type { ToolCall } from "../../model/provider";
import { asks, says } from "../../testing/scriptedProvider";
import { HOOK_TRACK, SUNG_HOOK, song, sceneOf } from "../sceneParts";

const SAID = "Three other ways to sing that line; SAW checked each against the hook's notes.";

const usersCard: ToolCall = {
  id: "preview-own",
  name: "propose_lyrics",
  input: { title: "Cold Night", sections: [{ name: "Hook", lines: ["Hold on to me now", "the night is cold", "and we are far home"] }], written_by: "user" },
};

const offered: ToolCall = {
  id: "preview-offer",
  name: "offer_lines",
  input: { card: 1, section: 1, line: 2, lines: ["the dark is deep", "a night so cold", "the evening's cold"], language: "en" },
};

export const shows =
  "A lyrics card of the user's own words (Cold Night) with Claude's offer of three other lines for the Hook's line 2, \"the night is cold\", sung on Vox Hook: each line with SAW's stress check of it on those notes and a Use This Line button.";

export const scene = (name: string) =>
  sceneOf(name, song(HOOK_TRACK, { notes: SUNG_HOOK }), {
    scripts: [asks(usersCard), asks(offered), says(SAID)],
    opening: { type: "ask", question: "other ways to sing the night is cold?", shows: SAID },
  });
