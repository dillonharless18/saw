import { says } from "../../testing/scriptedProvider";
import { KEYS, song, REVIEW_ASKED, REVIEW_HEADING, REVIEW_SAID, sceneOf } from "../sceneParts";

export const shows = "The song after asking Claude what it would change: a reply drawn with its formatting, a bulleted list, a bold heading line, a numbered list with bold openings and a nested list, `code`, a table and a code block, then musical text left as written.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [says(REVIEW_SAID)],
    opening: { type: "ask", question: REVIEW_ASKED, shows: REVIEW_HEADING },
  });
