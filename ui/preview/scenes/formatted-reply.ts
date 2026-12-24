import { says } from "../../testing/scriptedProvider";
import { KEYS, song, REVIEW_HEADING, sceneOf } from "../sceneParts";

const REVIEW_ASKED = "What would you change about this song?";
const REVIEW_SAID = `It sits well in A minor at this tempo.
- The **drums** keep a steady backbeat.
- The bass follows the roots of \`Am F C G\`.

## ${REVIEW_HEADING}
1. **The hook barely varies.** Bars 5 to 8 repeat bars 1 to 4 note for note.
   - Lift the last note of bar 8 to *E5*.
   - Leave a rest before the chorus.
2. **The pad masks the keys.** Pull it down 3 dB.

| Bar | Chord |
|---|---|
| 5 | Am |
| 6 | F |

\`\`\`
5.1.000 E5 1/4 v96
\`\`\`
C#, bar_3 and 5 * 3 stay as written.`;

export const shows = "The song after asking Claude what it would change: a reply drawn with its formatting, a bulleted list, a bold heading line, a numbered list with bold openings and a nested list, `code`, a table and a code block, then musical text left as written.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [says(REVIEW_SAID)],
    opening: { type: "ask", question: REVIEW_ASKED, shows: REVIEW_HEADING },
  });
